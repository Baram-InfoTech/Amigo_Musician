//! Decode source media once on import. Playback needs no codec or external tool.
use crate::project::{PcmFormat, Sample};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    process::{Command, Stdio},
    sync::Arc,
};
#[path = "sample_import/codecs.rs"]
mod codecs;
#[path = "sample_import/pcm.rs"]
mod pcm;
#[cfg(feature = "legacy-system-codecs")]
#[path = "sample_import/system.rs"]
mod system;

pub fn dialog(dialog: rfd::FileDialog) -> rfd::FileDialog {
    dialog
        .add_filter("오디오", &crate::file_types::extensions(&["sample"]))
        .add_filter("모든 파일", &["*"])
}
pub fn read(path: &Path) -> Result<Sample> {
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        ensure!(
            !["aac", "adts", "ac3", "eac3", "ec3"]
                .iter()
                .any(|x| ext.eq_ignore_ascii_case(x)),
            "AAC, AC-3, E-AC-3 음원은 지원하지 않습니다. WAV 또는 FLAC으로 변환해 주세요."
        );
    }
    match decode(path) {
        Ok(sample) => Ok(sample),
        // 인식한 파일의 CRC·길이 오류를 외부 디코더의 관대한 복구로 숨기지 않는다.
        Err(first) if !first.is::<codecs::Unsupported>() => Err(first),
        Err(first) => {
            #[cfg(feature = "legacy-system-codecs")]
            if let Ok(sample) = system::decode(path) {
                return Ok(sample);
            }
            ffmpeg(path).with_context(|| format!("음원 디코딩 실패 ({first})"))
        }
    }
}

pub(crate) fn decode(path: &Path) -> Result<Sample> {
    if let Some(sample) = pcm::decode(path)? {
        return Ok(sample);
    }
    let mut file = File::open(path)?;
    let mut header = [0; 4];
    file.read_exact(&mut header)?;
    file.rewind()?;
    if &header == b"OggS" {
        // Ogg 컨테이너에는 Opus나 FLAC도 들어갈 수 있다.
        return ogg(path, file).context(codecs::Unsupported);
    }
    ensure!(
        &header == b"fLaC"
            || header.starts_with(b"ID3")
            || header[0] == 255 && header[1] & 0xe6 == 0xe2,
        codecs::Unsupported
    );
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let progress = amm_runtime::progress::unmeasured();
    let audio = codecs::decode(&bytes, |done, total| {
        if progress {
            amm_runtime::progress::report(done as u64, total as u64)
        }
    })?;
    let mut sample = build_sample(path, audio.rate, audio.channels, audio.pcm)?;
    if let Some(bits) = audio.depth {
        sample.source.push_str(&format!(" · {bits} bit"))
    }
    Ok(sample)
}

pub fn vorbis(bytes: Vec<u8>) -> Result<Sample> {
    ogg(Path::new("sample.ogg"), std::io::Cursor::new(bytes))
}

fn ogg<R: Read>(path: &Path, reader: R) -> Result<Sample> {
    let mut decoder = vorbis_rs::VorbisDecoder::<R>::new(reader)?;
    let channels = u16::from(decoder.channels().get());
    ensure!((1..=32).contains(&channels), "지원하지 않는 Vorbis 채널 수");
    let rate = decoder.sampling_frequency().get();
    let mut pcm = Vec::new();
    while let Some(block) = decoder.decode_audio_block()? {
        let data = block.samples();
        ensure!(data.len() == channels as usize, "Vorbis 채널 변경");
        pcm.try_reserve(data[0].len() * data.len())?;
        for i in 0..data[0].len() {
            pcm.extend(data.iter().map(|ch| ch[i]));
        }
    }
    build_sample(path, rate, channels, pcm)
}

fn build_sample(path: &Path, rate: u32, channels: u16, pcm: Vec<f32>) -> Result<Sample> {
    ensure!(
        pcm.len() >= usize::from(channels) * 4 && pcm.iter().all(|v| v.is_finite()),
        "잘못된 오디오 샘플"
    );
    Ok(Sample {
        rate,
        channels,
        format: PcmFormat::F32,
        pcm: Arc::new(crate::project::Pcm::from_values(pcm)),
        source: path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase(),
    })
}
// 파일명만으로 코덱을 판별할 수 없다. 컨테이너 안의 트랙도 허용 목록을 통과해야 한다.
// 외부 도구가 업데이트되어도 새 디코더가 자동으로 활성화되지 않도록 한다.
const EXTERNAL_DECODERS: &str = concat!(
    "opus,libopus,vorbis,libvorbis,flac,alac,wavpack,ape,mpc7,mpc8,tta,tak,speex,libspeex,",
    "mp1,mp1float,mp2,mp2float,mp3,mp3float,mp3adu,mp3adufloat,mp3on4,mp3on4float,",
    "dsd_lsbf,dsd_msbf,dsd_lsbf_planar,dsd_msbf_planar,dst,",
    "pcm_alaw,pcm_mulaw,pcm_u8,pcm_s8,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,",
    "pcm_f32le,pcm_f32be,pcm_f64le,pcm_f64be,pcm_s64le,pcm_s64be,adpcm_ima_wav,adpcm_ima_qt,adpcm_ms",
);

fn ffmpeg(path: &Path) -> Result<Sample> {
    // AU carries rate and channel count even when its 32-bit data size is unknown.
    let mut temp = tempfile::Builder::new().suffix(".au").tempfile()?;
    #[cfg(feature = "legacy-system-codecs")]
    let extended = format!(
        "{EXTERNAL_DECODERS},wmav1,wmav2,wmapro,wmalossless,wmavoice,amrnb,amrwb,libopencore_amrnb,libopencore_amrwb,dca"
    );
    #[cfg(feature = "legacy-system-codecs")]
    let allowed = extended.as_str();
    #[cfg(not(feature = "legacy-system-codecs"))]
    let allowed = EXTERNAL_DECODERS;
    let status = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-y",
            "-protocol_whitelist",
            "file,pipe",
            "-codec_whitelist",
            allowed,
            "-i",
        ])
        .arg(path)
        .args(["-map", "0:a:0", "-vn", "-c:a", "pcm_f32be"])
        .arg(temp.path())
        .stdin(Stdio::null())
        .status()
        .context("이 형식은 FFmpeg 디코더가 필요합니다")?;
    ensure!(
        status.success(),
        "허용되지 않은 코덱이거나 손상된 음원입니다. AAC, AC-3, E-AC-3는 지원하지 않습니다"
    );
    let file = temp.as_file_mut();
    let mut header = [0; 24];
    file.read_exact(&mut header)?;
    let field = |i: usize| u32::from_be_bytes(header[i..i + 4].try_into().unwrap());
    let offset = u64::from(field(4));
    let rate = field(16);
    let channels = u16::try_from(field(20))?;
    ensure!(
        &header[..4] == b".snd"
            && field(12) == 6
            && offset >= 24
            && rate > 0
            && (1..=32).contains(&channels),
        "잘못된 AU 헤더"
    );
    let bytes = file
        .metadata()?
        .len()
        .checked_sub(offset)
        .context("잘못된 AU 길이")?;
    ensure!(bytes % (4 * u64::from(channels)) == 0, "잘못된 PCM 프레임");
    file.seek(SeekFrom::Start(offset))?;
    let mut pcm = Vec::new();
    pcm.try_reserve_exact(usize::try_from(bytes / 4)?)?;
    let mut remaining = bytes;
    let mut block = [0; 32768];
    while remaining > 0 {
        let len = remaining.min(block.len() as u64) as usize;
        file.read_exact(&mut block[..len])?;
        pcm.extend(
            block[..len]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|v| f32::from_be_bytes(*v)),
        );
        remaining -= len as u64;
    }
    build_sample(path, rate, channels, pcm)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_stereo_precision_and_mixed_quality_on_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stereo.wav");
        let mut w = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: 96000,
                bits_per_sample: 24,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for _ in 0..64 {
            w.write_sample(123456i32).unwrap();
            w.write_sample(-123456i32).unwrap();
        }
        w.finalize().unwrap();
        let sample = read(&path).unwrap();
        assert_eq!(
            (sample.rate, sample.channels, sample.frames()),
            (96000, 2, 64)
        );
        assert!((sample.pcm[0] - 123456. / 8388608.).abs() < 1e-7);
        assert_eq!(sample.pcm[0], -sample.pcm[1]);
        let mut p = crate::project::Project::studio();
        let id = p.add_sample(
            "Stereo",
            sample.clone(),
            60,
            crate::project::Family::Strings,
        );
        let path = dir.path().join("mixed.amm");
        p.save(&path).unwrap();
        let saved = crate::project::Project::open(&path).unwrap();
        assert_eq!(saved.samples[0].channels, 1);
        assert_eq!(saved.voice(id, 60).2.pcm, sample.pcm);
    }
}

#[cfg(test)]
mod codec_tests {
    use super::*;
    #[test]
    #[ignore = "requires FFmpeg encoder binaries"]
    fn rejects_excluded_codecs_even_inside_containers_and_with_wrong_extension() {
        let dir = tempfile::tempdir().unwrap();
        for (name, codec) in [
            ("raw.aac", "aac"),
            ("audio.m4a", "aac"),
            ("movie.mp4", "aac"),
            ("raw.ac3", "ac3"),
            ("movie.mkv", "ac3"),
            ("plus.mka", "eac3"),
        ] {
            let path = dir.path().join(name);
            let status = Command::new("ffmpeg")
                .args([
                    "-nostdin",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=duration=0.1:sample_rate=48000",
                    "-c:a",
                    codec,
                ])
                .arg(&path)
                .status()
                .unwrap();
            assert!(status.success(), "{name}");
            assert!(read(&path).is_err(), "{name}");
            let disguised = dir.path().join("other.wav");
            std::fs::copy(&path, &disguised).unwrap();
            assert!(read(&disguised).is_err(), "{name} as wav");
        }
    }

    #[test]
    #[ignore = "requires FFmpeg encoder binaries"]
    fn decodes_lossless_lossy_variable_bitrates_and_external_opus() {
        let dir = tempfile::tempdir().unwrap();
        for (ext, codec) in [
            ("wav", "pcm_s24le"),
            ("flac", "flac"),
            ("aiff", "pcm_s16be"),
            ("mp3", "libmp3lame"),
            ("ogg", "libvorbis"),
            ("m4a", "alac"),
            ("opus", "libopus"),
        ] {
            let path = dir.path().join(format!("tone.{ext}"));
            let mut cmd = Command::new("ffmpeg");
            cmd.args([
                "-nostdin",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=0.25:sample_rate=48000",
                "-ac",
                "2",
                "-c:a",
                codec,
            ]);
            if ext == "mp3" {
                cmd.args(["-q:a", "3"]);
            }
            assert!(cmd.arg(&path).status().unwrap().success(), "{ext}");
            let s = match ext {
                "m4a" | "opus" => read(&path),
                _ => decode(&path),
            }
            .unwrap();
            assert_eq!(s.channels, 2, "{ext}");
            assert!(
                s.frames() >= 8000 && s.pcm.iter().any(|v| v.abs() > 0.02),
                "{ext}"
            );
        }
    }
}
