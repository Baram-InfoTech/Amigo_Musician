//! WAV/AIFF의 정수 및 실수 PCM 판독기. 원본 전체를 한 번 더 메모리에 올리지 않는다.
use super::{Sample, build_sample};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

struct Format {
    channels: u16,
    rate: u32,
    bits: u16,
    float: bool,
    little: bool,
    unsigned: bool,
}

fn wave(fmt: &[u8]) -> Result<Option<Format>> {
    ensure!(fmt.len() >= 16, "짧은 WAVE fmt");
    let field = |i| u16::from_le_bytes([fmt[i], fmt[i + 1]]);
    let channels = field(2);
    let rate = u32::from_le_bytes(fmt[4..8].try_into()?);
    let bits = field(14);
    let mut tag = field(0);
    if tag == 0xfffe {
        ensure!(fmt.len() >= 40 && field(16) >= 22, "잘린 확장 WAV 헤더");
        if fmt[26..40] != [0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113] {
            return Ok(None);
        }
        tag = field(24);
        ensure!(field(18) <= bits, "WAV 유효 비트 오류");
    }
    if !matches!(tag, 1 | 3) {
        return Ok(None);
    }
    ensure!(
        u32::from(field(12)) * 8 == u32::from(bits) * u32::from(channels),
        "WAV 블록 크기 오류"
    );
    Ok(Some(Format {
        channels,
        rate,
        bits,
        float: tag == 3,
        little: true,
        unsigned: bits == 8,
    }))
}

fn aiff(fmt: &[u8], compressed: bool) -> Result<Option<Format>> {
    ensure!(fmt.len() >= 18, "짧은 AIFF COMM");
    let channels = u16::from_be_bytes(fmt[..2].try_into()?);
    let bits = u16::from_be_bytes(fmt[6..8].try_into()?);
    // AIFF의 80비트 확장 실수는 가수에 정수 비트를 명시한다.
    let exponent = u16::from_be_bytes(fmt[8..10].try_into()?);
    let mantissa = u64::from_be_bytes(fmt[10..18].try_into()?);
    let hz = mantissa as f64 * 2f64.powi(i32::from(exponent) - 16383 - 63);
    ensure!(
        (1.0..=u32::MAX as f64).contains(&hz) && hz.fract() == 0.0,
        "AIFF 주파수 오류"
    );
    let (little, float) = if compressed {
        match fmt.get(18..22).context("AIFC 압축 형식 누락")? {
            b"NONE" | b"twos" => (false, false),
            b"sowt" => (true, false),
            b"fl32" | b"FL32" if bits == 32 => (false, true),
            b"fl64" | b"FL64" if bits == 64 => (false, true),
            _ => return Ok(None),
        }
    } else {
        (false, false)
    };
    Ok(Some(Format {
        channels,
        rate: hz as u32,
        bits,
        float,
        little,
        unsigned: false,
    }))
}

impl Format {
    fn value(&self, b: &[u8]) -> f32 {
        if self.unsigned {
            return (b[0] as f32 - 128.) / 128.;
        }
        // 부호 비트를 최상위 자리에 맞춰 24비트 등도 같은 배율로 변환한다.
        let mut word = [0; 8];
        if self.little {
            word[8 - b.len()..].copy_from_slice(b);
        } else {
            for (dst, src) in word.iter_mut().rev().zip(b) {
                *dst = *src;
            }
        }
        let raw = u64::from_le_bytes(word);
        if !self.float {
            (raw as i64) as f32 / 9223372036854775808.0
        } else if self.bits == 32 {
            f32::from_bits((raw >> 32) as u32)
        } else {
            f64::from_bits(raw) as f32
        }
    }
    fn read(&self, path: &Path, mut file: File, size: u64) -> Result<Sample> {
        ensure!(
            (1..=32).contains(&self.channels) && self.rate > 0,
            "채널 수 또는 주파수 오류"
        );
        ensure!(
            matches!(
                (self.float, self.bits),
                (false, 8 | 16 | 24 | 32) | (true, 32 | 64)
            ),
            "미지원 PCM 정밀도"
        );
        let width = usize::from(self.bits / 8);
        let size = usize::try_from(size)?;
        ensure!(
            size.is_multiple_of(width * self.channels as usize),
            "불완전한 PCM 프레임"
        );
        let mut samples = Vec::new();
        samples.try_reserve_exact(size / width)?;
        let mut buffer = [0; 4096 * 8];
        let measured = amm_runtime::progress::unmeasured();
        while samples.len() < size / width {
            let n = (size / width - samples.len()).min(4096) * width;
            file.read_exact(&mut buffer[..n])?;
            samples.extend(buffer[..n].chunks_exact(width).map(|v| self.value(v)));
            if measured {
                amm_runtime::progress::report(samples.len() as u64, (size / width) as u64);
            }
        }
        let mut sample = build_sample(path, self.rate, self.channels, samples)?;
        sample.source.push_str(&format!(" · {} bit", self.bits));
        Ok(sample)
    }
}

// 모르는 컨테이너/코덱은 다음 디코더에 넘긴다. 메타데이터와 패딩은 청크 길이로 건너뛴다.
pub(super) fn decode(path: &Path) -> Result<Option<Sample>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    if length < 12 {
        return Ok(None);
    }
    let mut head = [0; 12];
    file.read_exact(&mut head)?;
    let wav = match (&head[..4], &head[8..]) {
        (b"RIFF", b"WAVE") => true,
        (b"FORM", b"AIFF" | b"AIFC") => false,
        _ => return Ok(None),
    };
    let number = |v: [u8; 4]| {
        u64::from(if wav {
            u32::from_le_bytes(v)
        } else {
            u32::from_be_bytes(v)
        })
    };
    let end = number(head[4..8].try_into()?) + 8;
    ensure!(end <= length, "잘린 PCM 파일");
    let mut pos = 12;
    let mut format = None;
    let mut data = None;
    let mut frames = None;
    while pos + 8 <= end {
        file.seek(SeekFrom::Start(pos))?;
        let mut chunk = [0; 8];
        file.read_exact(&mut chunk)?;
        let size = number(chunk[4..8].try_into()?);
        pos += 8;
        ensure!(pos + size <= end, "잘린 PCM 청크");
        match (wav, &chunk[..4]) {
            (true, b"fmt ") | (false, b"COMM") => {
                let mut buf = [0; 40];
                let fmt = &mut buf[..size.min(40) as usize];
                file.read_exact(fmt)?;
                format = if wav {
                    wave(fmt)?
                } else {
                    frames = Some(number(fmt.get(2..6).context("잘린 COMM")?.try_into()?));
                    aiff(fmt, &head[8..] == b"AIFC")?
                };
                if format.is_none() {
                    return Ok(None);
                }
            }
            (true, b"data") => data = Some((pos, size)),
            (false, b"SSND") => {
                ensure!(size >= 8, "잘린 SSND");
                let mut offset = [0; 4];
                file.read_exact(&mut offset)?;
                let skip = 8 + number(offset);
                ensure!(skip <= size, "AIFF 시작 위치 오류");
                data = Some((pos + skip, size - skip));
            }
            _ => (),
        }
        if let (Some(fmt), Some((start, size))) = (&format, data) {
            let bytes = if let Some(n) = frames {
                let used = n * u64::from(fmt.channels) * u64::from(fmt.bits / 8);
                ensure!(used <= size, "잘린 AIFF PCM");
                used
            } else {
                size
            };
            file.seek(SeekFrom::Start(start))?;
            return fmt.read(path, file, bytes).map(Some);
        }
        pos += size + (size & 1);
    }
    anyhow::bail!("PCM 형식 또는 데이터 없음")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read_bytes(data: &[u8]) -> Result<Sample> {
        let file = tempfile::NamedTempFile::new()?;
        std::fs::write(file.path(), data)?;
        decode(file.path())?.context("PCM 판독 실패")
    }
    #[test]
    fn signed_big_endian_and_offset() -> Result<()> {
        let bytes=b"FORM\0\0\0:AIFFCOMM\0\0\0\x12\0\x01\0\0\0\x04\0\x10\x40\x0e\xac\x44\0\0\0\0\0\0SSND\0\0\0\x14\0\0\0\x04\0\0\0\0skip\x80\0\xc0\0\0\0\x40\0";
        let sample = read_bytes(bytes)?;
        assert_eq!((sample.channels, sample.rate), (1, 44100));
        assert!(sample.pcm.iter().copied().eq([-1., -0.5, 0., 0.5]));
        assert!(read_bytes(&bytes[..bytes.len() - 1]).is_err());
        Ok(())
    }
    #[test]
    fn wave_with_odd_metadata_and_unsigned_pcm() -> Result<()> {
        let bytes=b"RIFF\0\0\0\0WAVEJUNK\x01\0\0\0x\0fmt \x10\0\0\0\x01\0\x01\0\x80\xbb\0\0\x80\xbb\0\0\x01\0\x08\0data\x04\0\0\0\0\x40\x80\xc0";
        let mut data = bytes.to_vec();
        data[4..8].copy_from_slice(&((bytes.len() - 8) as u32).to_le_bytes());
        let sample = read_bytes(&data)?;
        assert_eq!(sample.rate, 48000);
        assert!(sample.pcm.iter().copied().eq([-1., -0.5, 0., 0.5]));
        data[16..20].fill(255);
        assert!(read_bytes(&data).is_err());
        Ok(())
    }
}
