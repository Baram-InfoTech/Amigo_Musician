//! 압축 음원은 파일의 프레임과 그 안의 비트 구간을 별도로 제한한다.
//! 특히 MP3의 마지막 허프먼 코드가 다음 채널로 넘어가지 않도록 한다.
use anyhow::{Result, ensure};
#[path = "codecs/flac.rs"]
mod flac;
#[path = "codecs/mp3.rs"]
mod mp3;

#[derive(Debug)]
pub struct Unsupported;
impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("외부 디코더 필요")
    }
}
impl std::error::Error for Unsupported {}

pub struct Audio {
    pub rate: u32,
    pub channels: u16,
    pub depth: Option<u8>,
    pub pcm: Vec<f32>,
}

pub fn decode(mut data: &[u8], report: impl Fn(usize, usize)) -> Result<Audio> {
    while data.starts_with(b"ID3") {
        ensure!(
            data.len() >= 10 && data[6..10].iter().all(|b| *b < 128),
            "잘못된 ID3 헤더"
        );
        let n = data[6..10]
            .iter()
            .fold(0usize, |a, &b| (a << 7) + usize::from(b));
        let end = 10
            + n
            + if data[3] == 4 && data[5] & 16 != 0 {
                10
            } else {
                0
            };
        ensure!(end <= data.len(), "잘린 ID3 태그");
        data = &data[end..];
    }
    if data.starts_with(b"fLaC") {
        flac::decode(data, report)
    } else if data.len() >= 2 && data[0] == 255 && data[1] & 0xe6 == 0xe2 {
        mp3::decode(data, report)
    } else {
        Err(Unsupported.into())
    }
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    end: usize,
}
impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            end: data.len() * 8,
        }
    }
    #[inline]
    fn top(&self) -> u64 {
        let tail = &self.data[self.pos / 8..];
        let word = if let Some(bytes) = tail.first_chunk::<8>() {
            u64::from_be_bytes(*bytes)
        } else {
            let mut tmp = [0; 8];
            tmp[..tail.len()].copy_from_slice(tail);
            u64::from_be_bytes(tmp)
        };
        word << (self.pos % 8)
    }
    #[inline]
    fn take(&mut self, n: usize) -> Result<u64> {
        debug_assert!(n <= 56);
        ensure!(n <= self.end - self.pos, "잘린 오디오 비트열");
        if n == 0 {
            return Ok(0);
        }
        let value = self.top() >> (64 - n);
        self.pos += n;
        Ok(value)
    }
    #[inline]
    fn read(&mut self, n: usize) -> Result<usize> {
        Ok(self.take(n)? as usize)
    }
    #[inline]
    fn signed(&mut self, n: usize) -> Result<i64> {
        if n == 0 {
            return Ok(0);
        }
        Ok(((self.take(n)? << (64 - n)) as i64) >> (64 - n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_truncated_frames_fail_cleanly() {
        for data in [
            b"ID3".as_slice(),
            b"ID3\x04\0\0\x80\0\0\0",
            b"ID3\x03\0\0\x7f\x7f\x7f\x7f",
            b"fLaC",
            b"\xff\xfb\x90\x64",
        ] {
            let err = decode(data, |_, _| {}).err().unwrap();
            assert!(!err.is::<Unsupported>());
        }
        let mut frame = vec![0; 384];
        frame[..4].copy_from_slice(&[255, 251, 148, 100]);
        let audio = decode(&frame, |_, _| {}).unwrap();
        assert_eq!(audio.pcm, vec![0.; 2304]);
        frame[4] = 0x80;
        assert!(decode(&frame, |_, _| {}).is_err());
        frame[1] = 250;
        assert!(
            decode(&frame, |_, _| {})
                .err()
                .unwrap()
                .to_string()
                .contains("CRC")
        );
    }

    #[test]
    fn bit_reader_never_consumes_following_granule() {
        for start in 0..8 {
            let mut bits = Bits {
                data: &[255; 8],
                pos: start,
                end: start + 33,
            };
            assert_eq!(bits.signed(33).unwrap(), -1);
            assert!(bits.read(1).is_err());
        }
    }
}

// 개발 환경의 독립 디코더를 이용한 회귀 시험. 앱의 외부 대체 경로를 거치지 않는다.
#[cfg(test)]
#[test]
#[ignore = "FFmpeg와 libmp3lame이 설치된 개발 환경"]
fn compare_pcm_with_ffmpeg() -> Result<()> {
    use std::process::Command;
    let dir = tempfile::tempdir()?;
    for hz in [8000, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000] {
        for (ext, channels) in [("mp3", 1), ("mp3", 2), ("flac", 2)] {
            let path = dir.path().join(format!("{hz}-{channels}.{ext}"));
            let mut create = Command::new("ffmpeg");
            create.args(["-v","error","-nostdin","-f","lavfi","-i",
                "aevalsrc=0.3*sin(2*PI*431*t)+0.25*lt(mod(t\\,0.13)\\,0.001)|0.4*sin(2*PI*911*t):s=48000:d=0.65",
                "-ar",&hz.to_string(),"-ac",&channels.to_string()]);
            if ext == "mp3" {
                create.args(["-c:a", "libmp3lame", "-q:a", "2"]);
            } else {
                create.args([
                    "-c:a",
                    "flac",
                    "-sample_fmt",
                    "s32",
                    "-compression_level",
                    "8",
                ]);
            }
            ensure!(create.arg(&path).status()?.success(), "시험 음원 생성 실패");
            let audio = decode(&std::fs::read(&path)?, |_, _| {})?;
            let reference = Command::new("ffmpeg")
                .args(["-v", "error", "-nostdin", "-i"])
                .arg(&path)
                .args(["-f", "f32le", "-"])
                .output()?;
            ensure!(reference.status.success(), "참조 디코딩 실패");
            assert_eq!((audio.rate, audio.channels), (hz, channels));
            assert_eq!(audio.pcm.len() * 4, reference.stdout.len(), "{path:?}");
            let (mut power, mut error, mut peak) = (0f64, 0f64, 0f64);
            for (&sample, &bytes) in audio.pcm.iter().zip(reference.stdout.as_chunks::<4>().0) {
                let value = f32::from_le_bytes(bytes).clamp(-1., 1.);
                let d = f64::from(sample) - f64::from(value);
                power += f64::from(value).powi(2);
                error += d * d;
                peak = peak.max(d.abs());
            }
            assert!(power > 0.);
            if ext == "flac" {
                assert_eq!(error, 0., "{path:?}")
            } else {
                let snr = 10. * (power / error).log10();
                assert!(
                    peak < 1e-5 && snr > 100.,
                    "{path:?} SNR {snr} dB, peak {peak}"
                );
            }
        }
    }
    Ok(())
}
