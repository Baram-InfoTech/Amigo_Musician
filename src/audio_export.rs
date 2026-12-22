//! 실시간 재생과 동일한 엔진으로 렌더한다. 음원은 Arc로 공유하고 출력은 블록 단위로 쓴다.
use crate::project::{Action, Project};
use amm_runtime::{Player, spatial::Layout};
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

pub(crate) mod flac;
pub use flac::Compression;
mod mp3;
pub const MP3_RATES: [u16; 6] = mp3::RATES;
mod wave;
pub(crate) use wave::Wave;

pub const RATE: u32 = 48_000;

#[derive(Clone, Copy, PartialEq)]
pub enum Format {
    Wav,
    Flac,
    Mp3,
    Ogg,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::Ogg => "ogg",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Output {
    pub rate: u32,
    pub bits: u16,
    pub layout: Layout,
    pub mp3_kbps: u16,
    pub compression: Compression,
}
impl Default for Output {
    fn default() -> Self {
        Self {
            rate: RATE,
            bits: 32,
            layout: Layout::Stereo,
            mp3_kbps: 320,
            compression: Compression::default(),
        }
    }
}

/// 악기의 루프, 엔벌로프, 채널 효과를 거치지 않은 편집 파형을 별도 파일로 내보낸다.
pub fn sample_mp3(
    sample: &crate::project::Sample,
    range: std::ops::Range<usize>,
    kbps: u16,
    path: &Path,
) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("mp3")),
        "파일 이름 끝에 .mp3 확장자를 붙여 주세요"
    );
    let frames = sample.stereo_frames(range, RATE)?;
    let total = frames.len() as u64;
    let mut file = NamedTempFile::new_in(path.parent().context("저장 폴더 없음")?)?;
    let mut encoder = mp3::Encoder::with_rate(file.as_file_mut(), kbps)?;
    let mut block = Vec::with_capacity(8192);
    for (i, frame) in frames.enumerate() {
        block.extend_from_slice(&frame);
        if block.len() == 8192 {
            encoder.push(&block)?;
            block.clear();
            amm_runtime::progress::report(i as u64, total);
        }
    }
    encoder.push(&block)?;
    encoder.finish()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    amm_runtime::progress::report(total, total);
    Ok(())
}

fn quantize(value: f32, bits: u16) -> i32 {
    let scale = f64::from(1u32 << (bits - 1));
    (f64::from(value) * scale).round().clamp(-scale, scale - 1.) as i32
}

const INTEGER_BATCH: usize = 262_144;

// 정수화는 보통 CPU가 빠르다. 대형 작업에만 측정 비용을 쓰고 비교 결과는 프로세스에서 재사용한다.
fn auto_integer(bits: u16, batches: u64) -> bool {
    use std::{
        sync::OnceLock,
        time::{Duration, Instant},
    };
    type Timing = Option<(Duration, Duration)>;
    static PCM16: OnceLock<Timing> = OnceLock::new();
    static PCM24: OnceLock<Timing> = OnceLock::new();
    let cache = match bits {
        16 => &PCM16,
        24 => &PCM24,
        _ => return false,
    };
    if batches < 32 || (batches < 512 && !crate::compute::enabled()) {
        return false;
    }
    let start = Instant::now();
    let Some(&(cpu, gpu)) = cache
        .get_or_init(|| {
            let mut pcm: Vec<_> = (0..INTEGER_BATCH)
                .map(|i| (i as f32 - 131072.) / 120000.)
                .collect();
            let half = 1. / (1u32 << bits) as f32;
            pcm[..6].copy_from_slice(&[half, -half, half.next_down(), -half.next_down(), -1., 1.]);
            let mut cpu = [Duration::ZERO; 4];
            let mut gpu = cpu;
            let mut values = Vec::<i32>::with_capacity(pcm.len());
            let mut reference = Vec::<i32>::with_capacity(pcm.len());
            // 첫 호출의 장치 준비는 아래 초기 비용에만 포함한다.
            for slot in 0..4 {
                let now = Instant::now();
                reference.clear();
                reference.extend(pcm.iter().map(|&v| quantize(v, bits)));
                cpu[slot] = now.elapsed();
                let now = Instant::now();
                values.clear();
                values.extend(
                    crate::compute::integer_pcm(&pcm, bits)?
                        .into_iter()
                        .map(|v| v as i32),
                );
                gpu[slot] = now.elapsed();
                if values != reference {
                    return None;
                }
            }
            cpu[1..].sort_unstable();
            gpu[1..].sort_unstable();
            Some((cpu[2], gpu[2]))
        })
        .as_ref()
    else {
        return false;
    };
    let setup = start.elapsed();
    let use_gpu = crate::audio_gpu::profitable(cpu, gpu, setup, batches);
    if cfg!(test) || std::env::var_os("AMIGO_PROFILE").is_some() {
        eprintln!(
            "Amigo PCM{bits} auto batches={batches} cpu={cpu:?} gpu={gpu:?} setup={setup:?} use_gpu={use_gpu}"
        );
    }
    use_gpu
}

// GPU 작업은 여러 렌더 블록을 묶어 제출한다. 인코더에는 원래 순서의 정수 PCM만 전달한다.
fn integer_blocks(
    bits: u16,
    samples: u64,
    render: &mut impl FnMut(&mut dyn FnMut(&[f32]) -> Result<()>) -> Result<()>,
    write: &mut dyn FnMut(&[i32]) -> Result<()>,
) -> Result<()> {
    let gpu = std::env::var("AMIGO_COMPUTE").as_deref() != Ok("cpu")
        && match std::env::var("AMIGO_GPU_AUDIO")
            .unwrap_or_default()
            .as_str()
        {
            "" | "auto" => auto_integer(bits, samples / INTEGER_BATCH as u64),
            "quantize" | "all" => true,
            _ => false,
        };
    let mut pending = Vec::new();
    let mut ints = Vec::new();
    let mut flush = |pcm: &[f32]| {
        ints.clear();
        if gpu
            && pcm.len() >= 65536
            && let Some(values) = crate::compute::integer_pcm(pcm, bits)
        {
            ints.extend(values.into_iter().map(|v| v as i32));
        } else {
            ints.extend(pcm.iter().map(|&v| quantize(v, bits)));
        }
        write(&ints)
    };
    render(&mut |block| {
        if !gpu {
            return flush(block);
        }
        pending.extend_from_slice(block);
        if pending.len() >= INTEGER_BATCH {
            flush(&pending)?;
            pending.clear();
        }
        Ok(())
    })?;
    if !pending.is_empty() {
        flush(&pending)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub struct Export {
    pub output: Output,
    pub format: Format,
    pub range: Option<[f64; 2]>,
    pub stems: bool,
    pub volume: u8,
}

pub fn file_label(name: &str) -> String {
    name.chars()
        .take(48)
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

fn render_blocks(
    player: &mut Player,
    channels: usize,
    start: u64,
    end: u64,
    stop_at_end: bool,
    stem: (usize, usize),
    emit: &mut dyn FnMut(&[f32]) -> Result<()>,
) -> Result<()> {
    let (index, count) = stem;
    let total = end
        .checked_mul(count as u64)
        .context("전체 스템 길이 초과")?;
    debug_assert_eq!(player.output_layout().channels(), channels);
    let cache = (std::env::var("AMIGO_EXPORT_CACHE").as_deref() != Ok("off"))
        .then(amm_runtime::checkpoint::Cache::shared);
    player.render_export(cache, start, end, stop_at_end, |next, pcm| {
        amm_runtime::progress::report(index as u64 * end + next, total);
        if !pcm.is_empty() {
            emit(pcm)?;
        }
        Ok(())
    })?;
    Ok(())
}

/// 스템과 같은 시간축에서 처리한다. 미리 울리던 음과 효과를 포함하며 원래 트랙은 보존한다.
pub fn sample_range(
    project: Project,
    track: usize,
    range: [f64; 2],
) -> Result<crate::project::Sample> {
    sample_at_rate(RATE, project, track, range)
}

pub fn sample_at_rate(
    rate: u32,
    mut project: Project,
    track: usize,
    range: [f64; 2],
) -> Result<crate::project::Sample> {
    use crate::project::{Pcm, PcmFormat, Sample};
    project
        .controls
        .retain(|c| !matches!(c.action, Action::Jump { .. }));
    project
        .song_info
        .initial_controls
        .retain(|a| !matches!(a, Action::Jump { .. }));
    let mut player = Player::from_stem(project, track, rate)?;
    let [a, b] = range.map(|beat| (player.score_seconds(beat) * f64::from(rate)).round() as u64);
    ensure!(b.saturating_sub(a) >= 4, "선택한 구간이 너무 짧습니다.");
    let count = usize::try_from(b - a)?
        .checked_mul(2)
        .context("구간이 너무 깁니다")?;
    let mut pcm = Vec::new();
    pcm.try_reserve_exact(count)
        .context("음원 메모리가 부족합니다")?;
    player.play();
    render_blocks(&mut player, 2, a, b, false, (0, 1), &mut |block| {
        pcm.extend_from_slice(block);
        Ok(())
    })?;
    Ok(Sample {
        rate,
        channels: 2,
        format: PcmFormat::F32,
        source: format!("트랙 {} · {}–{} 박", track + 1, range[0], range[1]),
        pcm: std::sync::Arc::new(Pcm::from_values(pcm)),
    })
}

impl Export {
    pub fn write(&self, mut project: Project, destination: &Path) -> Result<PathBuf> {
        project.validate()?;
        let Output {
            rate, bits, layout, ..
        } = self.output;
        ensure!(
            matches!(rate, 44100 | 48000 | 88200 | 96000 | 176400 | 192000)
                && matches!(bits, 16 | 24 | 32),
            "잘못된 출력 품질"
        );
        ensure!(
            self.format != Format::Flac || bits != 32,
            "FLAC은 16·24비트 정수만 지원합니다"
        );
        ensure!(
            self.format != Format::Mp3 || MP3_RATES.contains(&self.output.mp3_kbps),
            "지원하지 않는 MP3 비트레이트"
        );
        if matches!(self.format, Format::Mp3 | Format::Ogg) {
            ensure!(
                rate == RATE && layout == Layout::Stereo,
                "MP3·OGG는 48 kHz 스테레오만 지원합니다"
            );
        }
        if let Some([start, end]) = self.range {
            ensure!(
                start >= 0. && start < end && end <= project.playback_end(),
                "내보낼 박 범위를 확인하세요"
            );
            // 선택 구간은 악보상 한 번만 지나가며 범위 밖으로 점프하지 않는다.
            project
                .controls
                .retain(|c| !matches!(c.action, Action::Jump { .. }));
            project
                .song_info
                .initial_controls
                .retain(|a| !matches!(a, Action::Jump { .. }));
        }
        if !self.stems {
            let player = Player::from_project(project, rate, layout)?;
            self.write_track(player, destination, (0, 1))?;
            return Ok(destination.to_owned());
        }

        // 충돌 없는 새 폴더에 전부 완성된 경우에만 결과를 보관한다.
        let folder = tempfile::Builder::new()
            .prefix("Amigo-stems-")
            .tempdir_in(destination)?;
        for (i, track) in project.tracks.iter().enumerate() {
            let file = format!(
                "{:02}-{}.{}",
                i + 1,
                file_label(&track.name),
                self.format.ext()
            );
            let player = Player::stem_with_layout(project.clone(), i, rate, layout)?;
            self.write_track(
                player,
                &folder.path().join(&file),
                (i, project.tracks.len()),
            )
            .with_context(|| file)?;
        }
        Ok(folder.keep())
    }

    fn write_track(&self, mut player: Player, path: &Path, stem: (usize, usize)) -> Result<()> {
        let Output {
            rate, bits, layout, ..
        } = self.output;
        let channels = layout.channels();
        let mut file = NamedTempFile::new_in(path.parent().context("저장 폴더 없음")?)?;
        let (start, end) = match self.range {
            Some(range) => {
                let [a, b] =
                    range.map(|beat| (player.score_seconds(beat) * f64::from(rate)).round() as u64);
                ensure!(b > a, "구간이 한 프레임보다 짧습니다");
                (a, b)
            }
            None => (
                0,
                ((player.duration_seconds() + 2.) * f64::from(rate)).ceil() as u64,
            ),
        };
        ensure!(
            end > start && end < u64::MAX,
            "재생 길이를 계산할 수 없습니다"
        );
        if !self.stems {
            player.volume(self.volume);
            crate::audio_gpu::configure(&mut player, crate::audio_gpu::Mode::Offline(end - start));
        }
        player.play();
        let mut render = |emit: &mut dyn FnMut(&[f32]) -> Result<()>| -> Result<()> {
            render_blocks(
                &mut player,
                channels,
                start,
                end,
                self.range.is_none() && !self.stems,
                stem,
                emit,
            )
        };
        let sample_count = (end - start).saturating_mul(channels as u64);
        match self.format {
            Format::Flac => {
                ensure!(end - start < 1u64 << 36, "FLAC 프레임 한도 초과");
                flac::write(
                    file.as_file_mut(),
                    channels,
                    rate,
                    bits,
                    self.output.compression,
                    |write| integer_blocks(bits, sample_count, &mut render, write),
                )?;
            }
            Format::Wav => {
                ensure!(
                    end - start < (u32::MAX as u64 - 128) / (channels as u64 * u64::from(bits / 8)),
                    "WAV 4 GiB 한도를 초과합니다. 구간을 나눠 주세요"
                );
                let mut wav = Wave::new(file.as_file_mut(), self.output)?;
                if bits == 32 {
                    render(&mut |block| wav.floats(block))?;
                } else {
                    integer_blocks(bits, sample_count, &mut render, &mut |block| {
                        wav.integers(block)
                    })?;
                }
                wav.finish()?;
            }
            Format::Mp3 => {
                let mut encoder =
                    mp3::Encoder::with_rate(file.as_file_mut(), self.output.mp3_kbps)?;
                render(&mut |block| Ok(encoder.push(block)?))?;
                encoder.finish()?;
            }
            Format::Ogg => {
                use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};
                let mut encoder = VorbisEncoderBuilder::new(
                    RATE.try_into()?,
                    2u8.try_into()?,
                    file.as_file_mut(),
                )?
                .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
                    target_quality: 0.6,
                })
                .build()?;
                let mut channels = [Vec::with_capacity(4096), Vec::with_capacity(4096)];
                render(&mut |block| {
                    for (i, channel) in channels.iter_mut().enumerate() {
                        channel.clear();
                        channel.extend(block.iter().skip(i).step_by(2).copied());
                    }
                    encoder.encode_audio_block(&channels)?;
                    Ok(())
                })?;
                encoder.finish()?;
            }
        }
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}

// 기본 빌드의 교차 검증에서는 외부 프로그램이 내장 디코더 오류를 가리지 않도록 한다.
#[cfg(test)]
use crate::sample_import::decode as decode_export;

#[cfg(test)]
mod tests {
    use super::*;
    use amm_runtime::{
        fx::{Chain, Equalizer},
        project::Control,
    };

    #[test]
    fn single_sample_mp3_keeps_range_duration_and_isolates_its_edges() -> Result<()> {
        use crate::project::Sample;
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("sample.MP3");
        let mut values = vec![30000; 4900];
        for (i, v) in values[200..4610].iter_mut().enumerate() {
            *v = ((std::f32::consts::TAU * 440. * i as f32 / 44100.).sin() * 12000.) as i16;
        }
        let sample = Sample::from_i16(44100, values);
        let expected: Vec<_> = sample.stereo_frames(200..4610, RATE)?.flatten().collect();
        for kbps in MP3_RATES {
            sample_mp3(&sample, 200..4610, kbps, &file)?;
            let decoded = decode_export(&file)?;
            assert_eq!(
                (decoded.rate, decoded.channels, decoded.frames()),
                (48000, 2, 4800)
            );
            let power: f64 = expected.iter().map(|&v| f64::from(v).powi(2)).sum();
            let error: f64 = expected
                .iter()
                .zip(decoded.pcm.iter())
                .map(|(a, b)| f64::from(a - b).powi(2))
                .sum();
            assert!(
                power > 1. && error < 0.001 * power,
                "{kbps} kbps: {error}/{power}"
            );
        }
        let silence = Sample::from_i16(22050, vec![30000, 0, 0, 0, 0, 30000]);
        sample_mp3(&silence, 1..5, 320, &file)?;
        let tiny = decode_export(&file)?;
        assert_eq!(tiny.frames(), 9);
        assert!(tiny.pcm.iter().all(|&x| x.abs() < 1e-6));
        let before = std::fs::read(&file)?;
        for r in [1..1, 0..7] {
            assert!(sample_mp3(&silence, r, 320, &file).is_err());
        }
        assert!(sample_mp3(&silence, 0..6, 99, &file).is_err());
        assert_eq!(before, std::fs::read(&file)?);
        assert!(sample_mp3(&silence, 0..6, 320, &dir.path().join("song.amm")).is_err());
        Ok(())
    }

    #[test]
    fn builtin_encoders_write_decodable_stereo_and_stems() -> Result<()> {
        check_encoders(&[Format::Ogg, Format::Flac, Format::Mp3])
    }

    fn check_encoders(formats: &[Format]) -> Result<()> {
        use crate::project::{Family, Note};
        let mut p = Project::empty();
        p.bpm = 120.;
        let wave = (0..48000)
            .map(|i| ((i as f32 * std::f32::consts::TAU / 100.).sin() * 14000.) as i16)
            .collect();
        let id = p.add("tone", RATE, wave, 60, Family::Keys);
        p.track("tone", id);
        p.tracks[0].notes.push(Note {
            at: 0.,
            key: 60,
            len: 1.,
            strength: 1.,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
        let dir = tempfile::tempdir()?;
        for &format in formats {
            for stems in [false, true] {
                let job = Export {
                    format,
                    output: Output {
                        bits: 24,
                        ..Default::default()
                    },
                    range: Some([0., 1.]),
                    stems,
                    volume: 100,
                };
                let file = if stems {
                    job.write(p.clone(), dir.path())?
                        .join(format!("01-tone.{}", format.ext()))
                } else {
                    job.write(
                        p.clone(),
                        &dir.path().join(format!("test.{}", format.ext())),
                    )?
                };
                let decoded = decode_export(&file)?;
                if format == Format::Mp3 {
                    assert_eq!(decoded.frames(), 24000);
                }
                assert_eq!((decoded.rate, decoded.channels), (RATE, 2));
                assert!(decoded.frames().abs_diff(24000) < 2304);
                assert!(decoded.pcm.iter().any(|&x| x.abs() > 0.02));
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "배포용 곡과 AMIGO_MP3_TEST_DIR 필요"]
    fn mp3_reference_clips() -> Result<()> {
        let out = PathBuf::from(std::env::var("AMIGO_MP3_TEST_DIR")?);
        std::fs::create_dir(&out)?;
        for (name, song, seconds) in [
            ("swan", "studio-classics/swan-lake-scene.amm", 32),
            ("sugar", "studio-classics/sugar-plum-fairy.amm", 5),
            ("fifth", "studio-classics/beethoven-fifth-i.amm", 24),
            ("piano", "studio-classics/mozart-alla-turca.amm", 3),
            ("city", "bayshore-2200.amm", 32),
            ("tracker", "switchyard-at-dawn.amm", 8),
            ("chopin", "chopin-op11/chopin-op11-complete.amm", 33),
            // 비트 배분을 조정할 때 사용하지 않은 세 곡도 동일한 조건에서 확인한다.
            ("jingle", "public-carols/jingle-bells-banjo-steel.amm", 9),
            ("parallax", "parallax-postcard.amm", 12),
            ("noel", "public-carols/the-first-noel.amm", 4),
        ] {
            let p = Project::open(&Path::new("samples/modules").join(song))?;
            let mut player = Player::from_project(p, RATE, Layout::Stereo)?;
            let mut pcm = Vec::new();
            player.play();
            let start = seconds * RATE as u64;
            player.render_export(None, start, start + RATE as u64 * 15, false, |_, v| {
                pcm.extend_from_slice(v);
                Ok(())
            })?;
            assert_eq!(pcm.len(), RATE as usize * 30);
            assert!(pcm.iter().any(|s| s.abs() > 0.01));
            std::fs::write(
                out.join(format!("{name}.f32le")),
                pcm.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>(),
            )?;
            let mut encoder =
                mp3::Encoder::new(std::fs::File::create(out.join(format!("{name}.mp3")))?)?;
            for block in pcm.chunks(8192) {
                encoder.push(block)?;
            }
            encoder.finish()?;
            let decoded = decode_export(&out.join(format!("{name}.mp3")))?;
            assert_eq!(decoded.frames(), 720000);
            let signal: f64 = pcm.iter().map(|v| f64::from(*v).powi(2)).sum();
            let error: f64 = pcm
                .iter()
                .zip(decoded.pcm.iter())
                .map(|(x, y)| f64::from(x - y).powi(2))
                .sum();
            let snr = 10. * (signal / error).log10();
            eprintln!("MP3 test clip {name} · Symphonia {snr:.2} dB");
            assert!(snr > 30.);
        }
        Ok(())
    }

    #[test]
    fn exports_keep_more_than_128_voices() -> Result<()> {
        use crate::project::{Family, Note};
        let mut song = Project::empty();
        song.bpm = 120.;
        let wave = (0..RATE)
            .map(|i| ((i as f32 * std::f32::consts::TAU / 100.).sin() * 8000.) as i16)
            .collect();
        let id = song.add("tone", RATE, wave, 60, Family::Keys);
        song.track("tone", id);
        // 완전히 같은 256음을 같은 출력의 단음과 비교한다. 절반을 생략하면
        // 디코딩한 신호의 RMS도 절반에 가까워져 손실 압축에서도 구분된다.
        let note = Note {
            at: 0.,
            key: 60,
            len: 1.,
            strength: 1.,
            patch: None,
            pitch_curve: None,
            articulation: None,
        };
        let dir = tempfile::tempdir()?;
        for format in [Format::Wav, Format::Flac, Format::Mp3, Format::Ogg] {
            let mut reference = 0.;
            for n in [1, 256] {
                song.patches[id].gain = 1. / n as f32;
                song.tracks[0].notes = vec![note.clone(); n];
                let job = Export {
                    format,
                    output: Output {
                        bits: 24,
                        ..Default::default()
                    },
                    range: Some([0., 0.25]),
                    stems: false,
                    volume: 100,
                };
                let path = dir.path().join(format!("{n}.{}", format.ext()));
                job.write(song.clone(), &path)?;
                let decoded = crate::sample_import::read(&path)?;
                let power = decoded
                    .pcm
                    .iter()
                    .map(|x| f64::from(*x).powi(2))
                    .sum::<f64>();
                assert!(power > 0.1);
                if n == 1 {
                    reference = power;
                } else {
                    assert!((power / reference - 1.).abs() < 0.03, "{}", format.ext());
                }
            }
        }
        Ok(())
    }
    #[test]
    fn wave_range_stems_and_history() -> Result<()> {
        use crate::project::{Family, Note, PlayMode};
        let mut p = Project::empty();
        p.bpm = 120.;
        let id = p.add("tone", RATE, vec![4000; 128], 60, Family::Keys);
        p.patches[id].mode = PlayMode::Loop;
        p.patches[id].points = [0, 0, 128, 128];
        for _ in 0..2 {
            let i = p.track("a/b", id);
            p.tracks[i].notes.push(Note {
                at: 0.,
                key: 60,
                len: 2.,
                strength: 1.,
                patch: None,
                pitch_curve: None,
                articulation: None,
            });
        }
        p.tracks[0].solo = true;
        p.tracks[1].mute = true;
        p.controls.push(Control {
            beat: 1.,
            action: Action::Tempo(60.),
        });
        let mut history = crate::edit_history::History::new(&p);
        p.tracks[0].effects.delay = true;
        p.song_info.master_effects.compressor = true;
        p.song_info.console.master = vec![amm_runtime::fx::Insert::Width(1.)];
        history.mark("이펙트 체인 변경", None);
        history.finish(&p);
        let before = history.restore(0)?;
        assert!(before.song_info.console.empty());
        assert!(!before.tracks[0].effects.delay && !before.song_info.master_effects.compressor);
        let restored = history.restore(1)?;
        assert_eq!(restored.tracks, p.tracks);
        assert_eq!(restored.song_info, p.song_info);

        let dir = tempfile::tempdir()?;
        let file = dir.path().join("console.amm");
        p.save(&file)?;
        assert_eq!(Project::open(&file)?.song_info.console, p.song_info.console);
        let read = |file: PathBuf| -> Result<Vec<f32>> {
            Ok(hound::WavReader::open(file)?
                .into_samples::<f32>()
                .collect::<Result<_, _>>()?)
        };
        let mut job = Export {
            format: Format::Wav,
            output: Default::default(),
            range: None,
            stems: false,
            volume: 100,
        };
        for (layout, rate, bits, mask) in [
            (Layout::Mono, 44100, 16, 0),
            (Layout::Quad, 88200, 24, 0x33),
            (Layout::Surround51, 96000, 24, 0x3f),
            (Layout::Surround71, 192000, 32, 0x63f),
        ] {
            let export = Export {
                range: Some([0., 0.1]),
                output: Output {
                    rate,
                    bits,
                    layout,
                    ..Default::default()
                },
                ..job
            };
            let file = export.write(p.clone(), &dir.path().join("channels.wav"))?;
            let wav = hound::WavReader::open(&file)?;
            assert_eq!(wav.spec().channels as usize, layout.channels());
            assert_eq!(wav.spec().bits_per_sample, bits);
            assert_eq!(wav.spec().sample_rate, rate);
            assert_eq!(wav.duration(), rate / 20);
            if mask != 0 {
                let bytes = std::fs::read(file)?;
                assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), mask);
            }
            if bits != 32 {
                let file = Export {
                    format: Format::Flac,
                    ..export
                }
                .write(p.clone(), &dir.path().join("channels.flac"))?;
                let decoded = crate::sample_import::read(&file)?;
                assert_eq!(decoded.channels as usize, layout.channels());
                assert_eq!(decoded.frames(), wav.duration() as usize);
                let scale = (1u32 << (bits - 1)) as f32;
                for (a, b) in decoded.pcm.iter().zip(wav.into_samples::<i32>()) {
                    assert_eq!(*a, b? as f32 / scale);
                }
            }
        }
        let full = read(job.write(p.clone(), &dir.path().join("full.wav"))?)?;
        job.range = Some([0.5, 1.5]);
        let clip = read(job.write(p.clone(), &dir.path().join("clip.wav"))?)?;
        assert_eq!(clip.len(), 72000);
        assert!(clip[0] > 0.);
        assert!(clip == full[24000..96000]);
        job.volume = 0;
        job.range = Some([0., 0.5]);
        let muted = read(job.write(p.clone(), &dir.path().join("muted.wav"))?)?;
        assert!(muted.iter().all(|&s| s == 0.));
        job.range = Some([0.5, 1.5]);
        job.stems = true;
        let folder = job.write(p.clone(), dir.path())?;
        for name in ["01-a_b.wav", "02-a_b.wav"] {
            let stem = read(folder.join(name))?;
            assert_eq!(stem.len(), clip.len());
            if name.starts_with("01-") {
                let sample = sample_range(p.clone(), 0, [0.5, 1.5])?;
                assert_eq!(sample.pcm.as_slice(), stem.as_slice());
            }
            assert!(stem[0] > 0.);
        }
        job.range = Some([2., 1.]);
        assert!(job.write(p, dir.path()).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "백조의 호수 샘플 필요 · AMIGO_FX_OUTPUT에 비교용 음원 작성"]
    fn swan_lake_export() -> Result<()> {
        let out = PathBuf::from(std::env::var("AMIGO_FX_OUTPUT")?);
        std::fs::create_dir_all(&out)?;
        let mut p = Project::open(Path::new("samples/modules/swan-lake-scene.amm"))?;
        let range = [72., 96.];
        let mut job = Export {
            format: Format::Wav,
            output: Default::default(),
            range: Some(range),
            stems: false,
            volume: 100,
        };
        job.write(p.clone(), &out.join("original.wav"))?;
        let eq = Equalizer {
            enabled: true,
            db: [-1.5, 2., 1.],
        };
        p.controls.push(Control {
            beat: 76.,
            action: Action::Equalizer {
                easing: amm_runtime::spatial::Easing::EaseOut,
                tracks: vec![2, 3, 4, 5],
                eq,
            },
        });
        for track in &mut p.tracks[20..22] {
            track.effects = Chain {
                eq: Equalizer {
                    enabled: true,
                    db: [0., -1.5, -2.],
                },
                compressor: true,
                threshold_db: -34.,
                ratio: 2.,
                delay: true,
                delay_ms: 85.,
                feedback: 0.14,
                wet: 0.08,
                ..Default::default()
            };
        }
        // 이전 값에서 목표 박에 도달하는 동안 두 바이올린의 압축과 지연을 함께 바꾼다.
        for (beat, curve, ratio, ms) in [
            (72., amm_runtime::spatial::Easing::Jump, 2., 85.),
            (88., amm_runtime::spatial::Easing::EaseInOut, 3., 110.),
        ] {
            let mut effect = p.tracks[20].effects;
            effect.ratio = ratio;
            effect.delay_ms = ms;
            p.controls.push(Control {
                beat,
                action: Action::Compressor {
                    tracks: vec![20, 21],
                    compressor: effect.compression(),
                    easing: curve,
                },
            });
            p.controls.push(Control {
                beat,
                action: Action::Delay {
                    tracks: vec![20, 21],
                    delay: effect.echo(),
                    easing: curve,
                },
            });
        }
        p.song_info.master_effects = Chain {
            eq: Equalizer {
                enabled: true,
                db: [1., -0.5, 0.5],
            },
            compressor: true,
            threshold_db: -20.,
            ratio: 2.,
            makeup_db: 1.,
            ..Default::default()
        };
        let file = out.join("mix.amm");
        p.save(&file)?;
        let restored = Project::open(&file)?;
        assert_eq!(p.tracks, restored.tracks);
        assert_eq!(p.song_info, restored.song_info);
        assert_eq!(p.controls, restored.controls);
        std::thread::scope(|scope| -> Result<()> {
            let jobs = [
                (Format::Wav, "mix.wav", Some(range)),
                (Format::Mp3, "mix.mp3", Some(range)),
                (Format::Ogg, "mix.ogg", Some(range)),
                (Format::Wav, "full.wav", None),
            ];
            let handles = jobs.map(|(format, name, range)| {
                let path = out.join(name);
                let song = restored.clone();
                scope.spawn(move || {
                    Export {
                        format,
                        range,
                        ..job
                    }
                    .write(song, &path)
                })
            });
            for handle in handles {
                handle.join().unwrap()?;
            }
            Ok(())
        })?;
        let mut player = Player::from_project(restored.clone(), RATE, Layout::Stereo)?;
        let [start, end] =
            range.map(|b| (player.score_seconds(b) * f64::from(RATE)).round() as u64);
        println!("range frames {start}..{end}");
        let mut expected = hound::WavReader::open(out.join("mix.wav"))?;
        assert_eq!(expected.duration() as u64, end - start);
        let mut clip = expected.samples::<f32>();
        let mut full = hound::WavReader::open(out.join("full.wav"))?;
        let mut samples = full.samples::<f32>();
        let mut buffer = [0f32; 256 * 2];
        player.play();
        let mut frame = 0;
        let mut error = 0f32;
        while player.playing() {
            player.render_for_playlist(&mut buffer);
            for stereo in buffer.as_chunks::<2>().0 {
                for &sample in stereo {
                    let output = samples.next().context("WAV 조기 종료")??;
                    if (start..end).contains(&frame) {
                        assert_eq!(clip.next().unwrap()?, output);
                    }
                    error = error.max((output - sample).abs());
                }
                frame += 1;
            }
        }
        println!("max player/WAV error {error}");
        ensure!(error < 0.0001, "플레이어와 WAV 렌더 차이");
        job.range = Some(range);
        job.stems = true;
        let folder = job.write(restored, &out)?;
        let entries = std::fs::read_dir(folder)?.collect::<std::io::Result<Vec<_>>>()?;
        assert_eq!(entries.len(), p.tracks.len());
        for entry in entries {
            assert_eq!(
                hound::WavReader::open(entry.path())?.duration() as u64,
                end - start
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod acceleration_tests {
    use super::*;
    use amm_runtime::checkpoint::Cache;
    use std::time::Instant;

    #[test]
    #[ignore = "배포용 AMM 두 곡 필요"]
    fn export_comparison() -> Result<()> {
        for path in [
            "chopin-op11/chopin-op11-complete.amm",
            "studio-classics/beethoven-fifth-i.amm",
        ] {
            let p = Project::open(&Path::new("samples/modules").join(path))?;
            let dir = tempfile::tempdir()?;
            let fresh = || Cache::new(Some(dir.path().to_owned()), 64 << 20);
            let cache = fresh();
            let mut reference = None;
            for (name, c) in [
                ("base", None),
                ("cold", Some(cache.clone())),
                ("memory", Some(cache.clone())),
                ("disk", Some(fresh())),
            ] {
                let mut engine = Player::from_project(p.clone(), RATE, Layout::Stereo)?;
                let mut pcm = Vec::new();
                let start = RATE as u64 * 33 + 157;
                let now = Instant::now();
                let restored =
                    engine.render_export(c, start, start + RATE as u64 * 3, false, |_, v| {
                        pcm.extend_from_slice(v);
                        Ok(())
                    })?;
                eprintln!(
                    "export {path} {name} elapsed_ms={:.3} restored={restored}",
                    now.elapsed().as_secs_f64() * 1000.
                );
                if matches!(name, "memory" | "disk") {
                    assert!(restored > 0);
                }
                assert_eq!(pcm.len(), RATE as usize * 6);
                assert!(pcm.iter().any(|v| v.abs() > 1e-4));
                let reference = reference.get_or_insert_with(|| pcm.clone());
                assert!(
                    pcm.iter()
                        .zip(reference.iter())
                        .all(|(a, b)| a.to_bits() == b.to_bits())
                );
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "실제 GPU 필요"]
    fn integer_comparison() {
        for bits in [16, 24] {
            assert!(!auto_integer(bits, 1));
            auto_integer(bits, 512);
        }
        let mut x: Vec<_> = (0..262144)
            .map(|i| (i as f32 * 0.0031).sin() * 1.1)
            .collect();
        for bits in [16, 24] {
            let lsb = 1. / (1u32 << (bits - 1)) as f32;
            x[..8].copy_from_slice(&[
                0.,
                -1.,
                1.,
                0.5 * lsb,
                -0.5 * lsb,
                0.5f32.next_down() * lsb,
                -0.5f32.next_down() * lsb,
                1. - lsb,
            ]);
            let mut times = [vec![], vec![]];
            for i in 0..10 {
                let t = Instant::now();
                let a: Vec<_> = x.iter().map(|&v| quantize(v, bits)).collect();
                let cpu = t.elapsed();
                let t = Instant::now();
                let b: Vec<_> = crate::compute::integer_pcm(&x, bits)
                    .unwrap()
                    .into_iter()
                    .map(|v| v as i32)
                    .collect();
                let gpu = t.elapsed();
                if i > 0 {
                    times[0].push(cpu);
                    times[1].push(gpu);
                }
                assert!(a == b);
            }
            for v in &mut times {
                v.sort();
            }
            eprintln!("integer {bits} cpu={:?} gpu={:?}", times[0][4], times[1][4]);
        }
    }
}
