//! RFC 9639. 예측과 채널 복원은 정수로 끝내고 STREAMINFO의 MD5도
//! 원래 정수의 리틀 엔디언 바이트로 확인한 다음 믹서용 f32로 변환한다.
use super::{Audio, Bits, Result, ensure};
use md5::{Digest, Md5};

const fn crc_table() -> [u16; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut v = (i as u16) << 8;
        let mut b = 0;
        while b < 8 {
            v = (v << 1) ^ if v & 0x8000 != 0 { 0x8005 } else { 0 };
            b += 1
        }
        table[i] = v;
        i += 1
    }
    table
}
const CRC: [u16; 256] = crc_table();
// 4바이트마다 누산기의 의존 관계를 한 번만 거치도록 한다.
const CRC4: [[u16; 256]; 4] = {
    let mut table = [CRC; 4];
    let mut n = 1;
    while n < 4 {
        let mut i = 0;
        while i < 256 {
            let v = table[n - 1][i];
            table[n][i] = (v << 8) ^ CRC[(v >> 8) as usize];
            i += 1;
        }
        n += 1;
    }
    table
};
fn crc16(data: &[u8]) -> u16 {
    let (groups, tail) = data.as_chunks::<4>();
    let mut crc = 0u16;
    for &[a, b, c, d] in groups {
        crc = CRC4[3][((crc >> 8) as u8 ^ a) as usize]
            ^ CRC4[2][(crc as u8 ^ b) as usize]
            ^ CRC4[1][c as usize]
            ^ CRC4[0][d as usize];
    }
    tail.iter()
        .fold(crc, |v, &x| (v << 8) ^ CRC[((v >> 8) as u8 ^ x) as usize])
}
fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |mut v, &x| {
        v ^= x;
        for _ in 0..8 {
            v = (v << 1) ^ if v & 128 != 0 { 7 } else { 0 }
        }
        v
    })
}

impl Bits<'_> {
    fn unary(&mut self) -> Result<u64> {
        let start = self.pos;
        loop {
            let zeros = (self.top().leading_zeros() as usize).min(56);
            ensure!(zeros < self.end - self.pos, "잘린 FLAC 단항 코드");
            self.pos += zeros;
            if zeros < 56 {
                self.pos += 1;
                return Ok((self.pos - start - 1) as u64);
            }
        }
    }
}

// 분할별 Rice 계수. 첫 분할의 앞부분은 예측 초기값으로 이미 채워져 있다.
fn residual(bits: &mut Bits, buf: &mut [i64], order: usize) -> Result<()> {
    let method = bits.read(2)?;
    ensure!(method <= 1, "FLAC 잔차 형식 오류");
    let parts = 1 << bits.read(4)?;
    let size = buf.len() / parts;
    ensure!(
        size > order && size * parts == buf.len(),
        "FLAC 분할 크기 오류"
    );
    for (i, part) in buf.chunks_exact_mut(size).enumerate() {
        let samples = if i == 0 { &mut part[order..] } else { part };
        let k = bits.read(4 + method)?;
        if k == (16 << method) - 1 {
            let width = bits.read(5)?;
            for v in samples {
                *v = bits.signed(width)?
            }
        } else {
            for v in samples {
                // 보통 한 번 읽은 비트 안에 몫과 나머지가 모두 있다.
                let word = bits.top();
                let zeros = word.leading_zeros() as usize;
                let n = zeros + 1 + k;
                if n <= 56 && n <= bits.end - bits.pos {
                    bits.pos += n;
                    let code = ((zeros as u64) << k) | ((word >> (64 - n)) & ((1 << k) - 1));
                    *v = ((code >> 1) as i64) ^ -((code & 1) as i64);
                    continue;
                }
                let q = bits.unary()?;
                ensure!(q <= (u32::MAX >> k) as u64, "FLAC 잔차 범위 오류");
                let code = (q << k) | bits.take(k)?;
                *v = ((code >> 1) as i64) ^ -((code & 1) as i64);
            }
        }
    }
    Ok(())
}

fn subframe(bits: &mut Bits, buf: &mut [i64], depth: usize) -> Result<()> {
    ensure!(bits.read(1)? == 0, "FLAC 서브프레임 시작 오류");
    let kind = bits.read(6)?;
    let wasted = if bits.read(1)? != 0 {
        bits.unary()? + 1
    } else {
        0
    };
    ensure!(wasted < depth as u64, "FLAC 유효 비트 수 오류");
    let width = depth - wasted as usize;
    match kind {
        0 => buf.fill(bits.signed(width)?),
        1 => {
            for v in buf.iter_mut() {
                *v = bits.signed(width)?
            }
        }
        8..=12 | 32..=63 => {
            let order = if kind < 32 { kind - 8 } else { kind - 31 };
            ensure!(order < buf.len(), "FLAC 예측 차수 오류");
            for v in &mut buf[..order] {
                *v = bits.signed(width)?
            }
            let mut coeff = [0i64; 32];
            let shift = if kind < 32 {
                coeff[..order].copy_from_slice(
                    [&[][..], &[1], &[-1, 2], &[1, -3, 3], &[-1, 4, -6, 4]][order],
                );
                0
            } else {
                let precision = bits.read(4)? + 1;
                let shift = bits.signed(5)?;
                ensure!(precision <= 15 && shift >= 0, "FLAC LPC 정밀도 오류");
                for c in coeff[..order].iter_mut().rev() {
                    *c = bits.signed(precision)?
                }
                shift
            };
            residual(bits, buf, order)?;
            // 각 단계에서 복원 범위를 제한하면 33비트 차분 × 15비트 계수 × 32항도 i64 안에 들어간다.
            let limit = 1i64 << (width - 1);
            #[inline]
            fn restore(buf: &mut [i64], coeff: &[i64], shift: i64, limit: i64) -> Result<()> {
                let order = coeff.len();
                for i in order..buf.len() {
                    let mut pred = 0;
                    for (x, c) in buf[i - order..i].iter().zip(coeff) {
                        pred += x * c
                    }
                    buf[i] += pred >> shift;
                    ensure!((-limit..limit).contains(&buf[i]), "FLAC 예측값 범위 오류");
                }
                Ok(())
            }
            // 자주 쓰는 차수는 컴파일러가 고정 길이 내적으로 최적화할 수 있게 한다.
            match order {
                1 => restore(buf, &coeff[..1], shift, limit)?,
                2 => restore(buf, &coeff[..2], shift, limit)?,
                3 => restore(buf, &coeff[..3], shift, limit)?,
                4 => restore(buf, &coeff[..4], shift, limit)?,
                8 => restore(buf, &coeff[..8], shift, limit)?,
                12 => restore(buf, &coeff[..12], shift, limit)?,
                _ => restore(buf, &coeff[..order], shift, limit)?,
            }
        }
        _ => anyhow::bail!("예약된 FLAC 서브프레임"),
    }
    if wasted > 0 {
        for v in buf {
            *v <<= wasted
        }
    }
    Ok(())
}

pub(super) fn decode(data: &[u8], report: impl Fn(usize, usize)) -> Result<Audio> {
    ensure!(
        data.len() >= 42 && data[4] & 127 == 0 && data[5..8] == [0, 0, 34],
        "잘못된 FLAC STREAMINFO"
    );
    let mut info = Bits::new(&data[18..26]);
    let rate = info.read(20)? as u32;
    let channels = info.read(3)? + 1;
    let depth = info.read(5)? + 1;
    let total = info.take(36)?;
    ensure!(rate > 0 && depth >= 4, "잘못된 FLAC 표본 정보");
    let mut offset = 4;
    loop {
        ensure!(offset + 4 <= data.len(), "잘린 FLAC 메타데이터");
        let h = &data[offset..offset + 4];
        offset += 4 + u32::from_be_bytes([0, h[1], h[2], h[3]]) as usize;
        ensure!(offset <= data.len(), "잘린 FLAC 메타데이터 본문");
        if h[0] & 128 != 0 {
            break;
        }
    }
    let mut pcm = Vec::new();
    let mut buf = vec![Vec::new(); channels];
    let mut md5 = Md5::new();
    let verify = data[26..42] != [0; 16];
    let mut raw = Vec::<u8>::new();
    let mut interleaved = Vec::<i32>::new();
    let limit = 1i64 << (depth - 1);
    let scale = 1.0 / limit as f32;
    let mut frame = 0u64;
    while offset < data.len() {
        let bytes = &data[offset..];
        let mut b = Bits::new(bytes);
        ensure!(b.read(15)? == 0x7ffc, "FLAC 프레임 시작 오류");
        let variable = b.read(1)? != 0;
        let block = b.read(4)?;
        let sr = b.read(4)?;
        let mode = b.read(4)?;
        let width = [depth, 8, 12, 0, 16, 20, 24, 32][b.read(3)?];
        ensure!(
            b.read(1)? == 0
                && width == depth
                && (mode + 1 == channels || (8..=10).contains(&mode) && channels == 2),
            "FLAC 채널 또는 비트 수 변경"
        );
        let first = b.read(8)? as u8;
        let n = first.leading_ones();
        ensure!(n != 1 && n <= 7, "FLAC 프레임 번호 오류");
        let mut number = (first & (127 >> n)) as u64;
        for _ in 1..n {
            ensure!(b.read(2)? == 2, "FLAC 번호 연속 바이트 오류");
            number = number * 64 + b.take(6)?
        }
        ensure!(
            number
                == if variable {
                    (pcm.len() / channels) as u64
                } else {
                    frame
                },
            "FLAC 프레임 누락"
        );
        let count = match block {
            0 => anyhow::bail!("예약된 FLAC 블록"),
            1 => 192,
            2..=5 => 576 << (block - 2),
            6 => b.read(8)? + 1,
            7 => b.read(16)? + 1,
            _ => 256 << (block - 8),
        };
        let hz = match sr {
            0 => rate,
            12 => b.read(8)? as u32 * 1000,
            13 => b.read(16)? as u32,
            14 => b.read(16)? as u32 * 10,
            15 => 0,
            _ => [
                0, 88200, 176400, 192000, 8000, 16000, 22050, 24000, 32000, 44100, 48000, 96000,
            ][sr],
        };
        ensure!(
            hz == rate && count <= 65535 && crc8(&bytes[..b.pos / 8]) == b.read(8)? as u8,
            "FLAC 헤더 또는 CRC 오류"
        );
        for (i, ch) in buf.iter_mut().enumerate() {
            ch.resize(count, 0);
            let side = matches!((mode, i), (8 | 10, 1) | (9, 0));
            subframe(&mut b, ch, depth + usize::from(side))?;
        }
        let pad = (8 - b.pos % 8) % 8;
        ensure!(
            b.read(pad)? == 0 && crc16(&bytes[..b.pos / 8]) == b.read(16)? as u16,
            "FLAC 블록 CRC 오류"
        );
        offset += b.pos / 8;
        frame += 1;
        pcm.try_reserve(count * channels)?;
        interleaved.clear();
        interleaved.reserve(count * channels);
        if let [left, right] = buf.as_mut_slice() {
            for (a, b) in left.iter_mut().zip(right) {
                match mode {
                    8 => *b = *a - *b,
                    9 => *a += *b,
                    10 => {
                        let side = *b;
                        *b = *a - (side >> 1);
                        *a = *b + side
                    }
                    _ => {}
                }
                ensure!(
                    (-limit..limit).contains(a) && (-limit..limit).contains(b),
                    "FLAC 스테레오 복원 오류"
                );
                interleaved.extend_from_slice(&[*a as i32, *b as i32]);
            }
        } else {
            for i in 0..count {
                for ch in &buf {
                    interleaved.push(ch[i] as i32)
                }
            }
        }
        if verify {
            raw.clear();
            raw.reserve(interleaved.len() * depth.div_ceil(8));
            match depth.div_ceil(8) {
                1 => raw.extend(interleaved.iter().map(|&x| x as u8)),
                2 => {
                    for &x in &interleaved {
                        raw.extend_from_slice(&(x as i16).to_le_bytes())
                    }
                }
                3 => {
                    for x in &interleaved {
                        raw.extend_from_slice(&x.to_le_bytes()[..3])
                    }
                }
                _ => {
                    for x in &interleaved {
                        raw.extend_from_slice(&x.to_le_bytes())
                    }
                }
            }
            md5.update(&raw);
        }
        pcm.extend(interleaved.iter().map(|&x| x as f32 * scale));
        report(offset, data.len());
    }
    ensure!(
        frame > 0 && (total == 0 || total == (pcm.len() / channels) as u64),
        "FLAC 길이 불일치"
    );
    ensure!(
        !verify || md5.finalize()[..] == data[26..42],
        "FLAC PCM MD5 불일치"
    );
    Ok(Audio {
        rate,
        channels: channels as u16,
        depth: Some(depth as u8),
        pcm,
    })
}
