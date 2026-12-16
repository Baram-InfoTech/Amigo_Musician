//! 외부 프로그램은 설치된 경우에만 사용한다. 파일명과 사용자가 입력한 텍스트를
//! GStreamer 명령에 삽입하지 않고, 선택한 파일의 열린 핸들만 전달한다.
use super::{Sample, pcm};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{Read, Seek},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn pipeline(header: &[u8]) -> Option<(&'static str, &'static str)> {
    if header.starts_with(b"#!AMR\n") {
        return Some(("sox", "amr-nb"));
    }
    if header.starts_with(b"#!AMR-WB\n") {
        return Some(("sox", "amr-wb"));
    }
    if matches!(
        header.get(..4),
        Some(b"\x7f\xfe\x80\x01" | b"\xfe\x7f\x01\x80" | b"\x1f\xff\xe8\x00" | b"\xff\x1f\x00\xe8")
    ) {
        return Some(("dcaparse", "dtsdec"));
    }
    // ASF의 오디오 스트림 속성에서 WAVEFORMATEX 코덱 번호를 확인한다.
    // 다른 트랙을 자동으로 선택하지 않는다. 모르는 조합은 기존 디코더에 맡긴다.
    const AUDIO: &[u8] = b"\x40\x9e\x69\xf8\x4d\x5b\xcf\x11\xa8\xfd\x00\x80\x5f\x5c\x44\x2b";
    if !header.starts_with(b"\x30\x26\xb2\x75\x8e\x66\xcf\x11\xa6\xd9\x00\xaa\x00\x62\xce\x6c") {
        return None;
    }
    let tag = header.windows(AUDIO.len()).position(|v| v == AUDIO)? + 54;
    let decoder = match u16::from_le_bytes(header.get(tag..tag + 2)?.try_into().ok()?) {
        0x160 => "avdec_wmav1",
        0x161 => "avdec_wmav2",
        0x162 => "avdec_wmapro",
        0x163 => "avdec_wmalossless",
        0xa => "avdec_wmavoice",
        _ => return None,
    };
    Some(("asfdemux", decoder))
}

pub(super) fn decode(path: &Path) -> Result<Sample> {
    let mut input = File::open(path)?;
    let mut header = Vec::new();
    (&mut input).take(65536).read_to_end(&mut header)?;
    let (parser, decoder) = pipeline(&header).context("시스템 디코더 대상 아님")?;
    input.rewind()?;
    let dir = tempfile::tempdir()?;
    // SoX는 AMR 전용 형식을 강제한다. GStreamer에는 자동 검색 대신
    // 파서와 디코더를 직접 지정해 허용하지 않은 코덱의 자동 로드를 막는다.
    let mut command = if parser == "sox" {
        let mut cmd = Command::new("sox");
        cmd.env_remove("SOX_OPTS").args([
            "-t",
            decoder,
            "-",
            "-t",
            "wav",
            "-e",
            "floating-point",
            "-b",
            "32",
            "audio.wav",
        ]);
        cmd
    } else {
        let mut cmd = Command::new("gst-launch-1.0");
        cmd.args([
            "-q",
            "fdsrc",
            "fd=0",
            "!",
            parser,
            "!",
            decoder,
            "!",
            "audioconvert",
            "!",
            "audio/x-raw,format=F32LE",
            "!",
            "wavenc",
            "!",
            "filesink",
            "location=audio.wav",
        ]);
        cmd
    };
    let mut child = command
        .stdin(Stdio::from(input))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .current_dir(dir.path())
        .spawn()
        .context("시스템 디코더 실행 실패")?;
    let now = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "{decoder} 디코딩 실패");
            break;
        }
        if now.elapsed() > Duration::from_secs(90) {
            let _ = child.kill();
            child.wait()?;
            anyhow::bail!("시스템 디코더 시간 초과");
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let mut sample = pcm::decode(&dir.path().join("audio.wav"))?.context("시스템 PCM 없음")?;
    sample.source = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_uppercase();
    Ok(sample)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_codecs_are_never_autoplugged() {
        for bytes in [b"#!AMR".as_slice(), b"RIFF", b"\x0b\x77", b"\xff\xf1", b""] {
            assert_eq!(pipeline(bytes), None);
        }
        assert_eq!(pipeline(b"#!AMR\n"), Some(("sox", "amr-nb")));
    }
    #[test]
    #[ignore = "AMIGO_CODEC_FIXTURES에 x.amr, x.awb, x.dts, x.wma와 SoX, GStreamer 필요"]
    fn system_codecs() -> Result<()> {
        let dir = std::env::var("AMIGO_CODEC_FIXTURES")?;
        for (file, hz, channels) in [
            ("x.amr", 8000, 1),
            ("x.awb", 16000, 1),
            ("x.dts", 48000, 2),
            ("x.wma", 48000, 2),
        ] {
            let sample = decode(&Path::new(&dir).join(file)).with_context(|| file)?;
            assert_eq!((sample.rate, sample.channels), (hz, channels));
            assert!(sample.frames() > hz as usize / 2 && sample.pcm.iter().any(|x| x.abs() > 0.01));
        }
        Ok(())
    }
}
