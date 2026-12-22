//! RFC 9639 고정 블록 FLAC 출력. 렌더 조각과 압축 블록 경계는 서로 독립적이다.
use anyhow::{Result, ensure};
use md5::{Digest, Md5};
use std::io::{Seek, Write};

const BLOCK: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Compression {
    Fast,
    #[default]
    Balanced,
    Dense,
}

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    left: u32,
}
impl Bits {
    fn put(&mut self, mut n: u32, v: u32) {
        while n > 0 {
            if self.left == 0 {
                self.bytes.push(0);
                self.left = 8;
            }
            let take = n.min(self.left);
            n -= take;
            self.left -= take;
            *self.bytes.last_mut().unwrap() |= (((v >> n) & ((1 << take) - 1)) << self.left) as u8;
        }
    }
    fn rice(&mut self, k: u32, v: u32) {
        let mut zeros = v >> k;
        if zeros > self.left {
            zeros -= self.left;
            self.left = 0;
            self.bytes
                .resize(self.bytes.len() + (zeros / 8) as usize, 0);
            zeros %= 8;
        }
        self.put(zeros, 0);
        self.put(1, 1);
        self.put(k, v);
    }
}

// 헤더 CRC-8과 프레임 CRC-16은 모두 최상위 비트부터 계산한다.
fn crc(data: &[u8], width: u32, poly: u32) -> u32 {
    let mut v = 0;
    for &x in data {
        v ^= u32::from(x) << (width - 8);
        for _ in 0..8 {
            v = (v << 1) ^ if (v >> (width - 1)) & 1 != 0 { poly } else { 0 };
        }
    }
    v & ((1 << width) - 1)
}

struct Plan {
    cost: usize,
    order: Option<usize>,
    partitions: Vec<u32>,
}
impl Plan {
    fn choose(x: &[i32], bits: u32, level: Compression) -> Self {
        let mut best = Self {
            cost: x.len() * bits as usize,
            order: None,
            partitions: Vec::new(),
        };
        if x.iter().all(|&v| v == x[0]) {
            best.cost = bits as usize;
            return best;
        }
        let (max_order, max_split) = match level {
            Compression::Fast => (1, 0),
            Compression::Balanced => (4, 0),
            Compression::Dense => (4, 4),
        };
        // n차 차분이 곧 고정 예측기 n차의 잔차다. 원본은 최대 25비트라 4차도 i32에 들어간다.
        let mut diff = x.to_vec();
        let mut folded = Vec::with_capacity(x.len());
        for order in 0..=max_order.min(x.len() - 1) {
            if order != 0 {
                for i in (order..x.len()).rev() {
                    diff[i] -= diff[i - 1];
                }
            }
            folded.clear();
            folded.extend(diff.iter().map(|&v| ((v << 1) ^ (v >> 31)) as u32));
            for split in 0..=max_split {
                let count = 1 << split;
                let len = x.len() / count;
                if len <= order || len * count != x.len() {
                    break;
                }
                let mut cost = order * bits as usize + 6;
                let mut params = Vec::with_capacity(count);
                for (i, part) in folded.chunks_exact(len).enumerate() {
                    let r = if i == 0 { &part[order..] } else { part };
                    let sum = r.iter().map(|&v| u64::from(v)).sum::<u64>();
                    let guess = (sum / r.len() as u64).checked_ilog2().unwrap_or(0).min(14);
                    let start = guess.saturating_sub(1);
                    let end = (guess + 1).min(14);
                    let (size, k) = (start..=end)
                        .map(|k| {
                            let unary = r.iter().map(|&v| u64::from(v >> k)).sum::<u64>();
                            (unary + (r.len() as u64) * (1 + u64::from(k)), k)
                        })
                        .min()
                        .unwrap();
                    cost = cost.saturating_add(4 + size.min(u32::MAX as u64 - 4) as usize);
                    if cost >= best.cost {
                        break;
                    }
                    params.push(k);
                }
                if cost < best.cost {
                    best = Self {
                        cost,
                        order: Some(order),
                        partitions: params,
                    };
                }
            }
        }
        best
    }

    fn emit(self, mut x: Vec<i32>, bits: u32, out: &mut Bits) {
        let Some(order) = self.order else {
            if self.cost == bits as usize {
                out.put(8, 0);
                out.put(bits, x[0] as u32);
            } else {
                out.put(8, 2);
                for v in x {
                    out.put(bits, v as u32);
                }
            }
            return;
        };
        out.put(8, 16 + 2 * order as u32);
        for &v in &x[..order] {
            out.put(bits, v as u32);
        }
        for d in 1..=order {
            for i in (d..x.len()).rev() {
                x[i] -= x[i - 1];
            }
        }
        out.put(6, self.partitions.len().ilog2());
        let len = x.len() / self.partitions.len();
        for (i, k) in self.partitions.into_iter().enumerate() {
            out.put(4, k);
            for &v in &x[(i * len).max(order)..(i + 1) * len] {
                out.rice(k, ((v << 1) ^ (v >> 31)) as u32);
            }
        }
    }
}

fn frame(pcm: &[i32], ch: usize, bits: u32, level: Compression, index: u32) -> Vec<u8> {
    let n = pcm.len() / ch;
    let mut planes: Vec<_> = (0..ch)
        .map(|c| pcm.iter().skip(c).step_by(ch).copied().collect::<Vec<_>>())
        .collect();
    let mut plans: Vec<_> = planes
        .iter()
        .map(|x| Plan::choose(x, bits, level))
        .collect();
    let mut assignment = ch as u8 - 1;
    if ch == 2 && level != Compression::Fast {
        // 좌우 두 채널의 차는 1비트 더 필요하다. 이득이 있을 때만 바꾼다.
        let side: Vec<_> = pcm.as_chunks::<2>().0.iter().map(|p| p[0] - p[1]).collect();
        let side_plan = Plan::choose(&side, bits + 1, level);
        let mid: Vec<_> = pcm
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| (p[0] + p[1]) >> 1)
            .collect();
        let mid_plan = Plan::choose(&mid, bits, level);
        let (cost, mode) = [(plans[0].cost, 8), (plans[1].cost, 9), (mid_plan.cost, 10)]
            .into_iter()
            .min()
            .unwrap();
        if cost + side_plan.cost < plans[0].cost + plans[1].cost {
            assignment = mode;
            if mode == 10 {
                planes[0] = mid;
                plans[0] = mid_plan;
            }
            let i = usize::from(mode != 9);
            planes[i] = side;
            plans[i] = side_plan;
        }
    }
    // 블록 길이는 16비트 필드, 정밀도와 레이트는 STREAMINFO를 사용한다.
    let mut out = Bits {
        bytes: vec![0xff, 0xf8, 0x70, assignment << 4],
        left: 0,
    };
    if index < 128 {
        out.bytes.push(index as u8);
    } else {
        let len = (32 - index.leading_zeros() - 6).div_ceil(5);
        out.bytes
            .push((0xffu8 << (7 - len)) | (index >> (6 * len)) as u8);
        for i in (0..len).rev() {
            out.bytes.push(0x80 | ((index >> (6 * i)) & 63) as u8);
        }
    }
    out.bytes.extend_from_slice(&((n - 1) as u16).to_be_bytes());
    out.bytes.push(crc(&out.bytes, 8, 7) as u8);
    for (i, (plan, x)) in plans.into_iter().zip(planes).enumerate() {
        let side = matches!((assignment, i), (8 | 10, 1) | (9, 0));
        plan.emit(x, bits + u32::from(side), &mut out);
    }
    let checksum = crc(&out.bytes, 16, 0x8005) as u16;
    out.bytes.extend_from_slice(&checksum.to_be_bytes());
    out.bytes
}

pub(crate) fn write<W: Write + Seek>(
    file: &mut W,
    channels: usize,
    rate: u32,
    bits: u16,
    level: Compression,
    render: impl FnOnce(&mut dyn FnMut(&[i32]) -> Result<()>) -> Result<()>,
) -> Result<()> {
    ensure!(
        (1..=8).contains(&channels) && matches!(bits, 16 | 24) && (1..=1048575).contains(&rate),
        "잘못된 FLAC 설정"
    );
    file.write_all(&[0; 42])?;
    let capacity = BLOCK * channels;
    let mut pending = Vec::with_capacity(capacity);
    let mut total = 0u64;
    let mut index = 0;
    let mut digest = Md5::new();
    let mut bytes = Vec::with_capacity(capacity * 3);
    let mut flush = |block: &[i32]| -> Result<()> {
        total += (block.len() / channels) as u64;
        ensure!(total < 1 << 36, "FLAC 길이 초과");
        bytes.clear();
        for &x in block {
            bytes.extend_from_slice(&x.to_le_bytes()[..(bits / 8) as usize]);
        }
        digest.update(&bytes);
        file.write_all(&frame(block, channels, bits.into(), level, index))?;
        index += 1;
        Ok(())
    };
    render(&mut |mut samples| {
        ensure!(
            samples.len().is_multiple_of(channels),
            "불완전한 FLAC 프레임"
        );
        while !samples.is_empty() {
            let take = (capacity - pending.len()).min(samples.len());
            pending.extend_from_slice(&samples[..take]);
            samples = &samples[take..];
            if pending.len() == capacity {
                flush(&pending)?;
                pending.clear();
            }
        }
        Ok(())
    })?;
    if !pending.is_empty() {
        flush(&pending)?;
    }
    ensure!(total > 0, "빈 FLAC");
    let info = (u64::from(rate) << 44)
        | (((channels - 1) as u64) << 41)
        | (u64::from(bits - 1) << 36)
        | total;
    file.rewind()?;
    file.write_all(b"fLaC\x80\0\0\x22")?;
    file.write_all(&(BLOCK as u16).to_be_bytes().repeat(2))?;
    file.write_all(&[0; 6])?;
    file.write_all(&info.to_be_bytes())?;
    file.write_all(&digest.finalize())?;
    file.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_integrity_errors_never_fall_back() -> Result<()> {
        let mut file = tempfile::Builder::new().suffix(".flac").tempfile()?;
        write(
            file.as_file_mut(),
            1,
            48000,
            16,
            Compression::Fast,
            |send| send(&[3; 128]),
        )?;
        let original = std::fs::read(file.path())?;
        for (index, reason) in [(26, "MD5"), (original.len() - 1, "CRC")] {
            let mut broken = original.clone();
            broken[index] ^= 1;
            std::fs::write(file.path(), broken)?;
            let error = crate::sample_import::read(file.path()).err().unwrap();
            assert!(error.to_string().contains(reason), "{error}");
        }
        Ok(())
    }

    #[test]
    fn lossless_at_every_level_and_partial_last_block() -> Result<()> {
        for bits in [16, 24] {
            let scale = 1 << (bits - 1);
            for channels in [1, 2, 8] {
                let pcm: Vec<i32> = (0..(BLOCK * 2 + 1) * channels)
                    .map(|i| {
                        if i < BLOCK * channels {
                            0
                        } else {
                            ((i as u32).wrapping_mul(16807) as i32 & (scale * 2 - 1)) - scale
                        }
                    })
                    .collect();
                for level in [Compression::Fast, Compression::Balanced, Compression::Dense] {
                    let mut output = tempfile::Builder::new().suffix(".flac").tempfile()?;
                    write(output.as_file_mut(), channels, 48000, bits, level, |send| {
                        for slice in pcm.chunks(313 * channels) {
                            send(slice)?;
                        }
                        Ok(())
                    })?;
                    let sample = crate::sample_import::decode(output.path())?;
                    assert!(
                        sample
                            .pcm
                            .iter()
                            .copied()
                            .eq(pcm.iter().map(|v| *v as f32 / scale as f32))
                    );
                }
            }
        }
        Ok(())
    }
}
