//! ISO/IEC 11172-3 및 13818-3 Layer III. 비트 저장소, 스케일 인자,
//! 필터 이력은 파일 하나의 수명 안에서만 이어진다.
use super::{Audio, Bits, Result, ensure};
use anyhow::Context;
use std::sync::LazyLock;
#[path = "synthesis.rs"]
mod synthesis;
use crate::mp3_tables as tables;

struct Header {
    rate: u32,
    channels: usize,
    size: usize,
    side: usize,
    main: usize,
    lsf: bool,
    ms: bool,
    intensity: bool,
}
impl Header {
    fn parse(data: &[u8]) -> Result<Self> {
        let &[a, b, c, d] = data.first_chunk().context("잘린 MP3 헤더")?;
        let version = (b >> 3) & 3;
        ensure!(
            a == 255 && b & 0xe6 == 0xe2 && version != 1,
            "MPEG Layer III 헤더 오류"
        );
        let lsf = version != 3;
        let rate =
            [44100u32, 48000, 32000, 0][(c >> 2 & 3) as usize] >> [2, 0, 1, 0][version as usize];
        let kbps = if lsf {
            [
                0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
            ]
        } else {
            [
                0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
            ]
        }[(c >> 4) as usize];
        if c >> 4 == 0 {
            return Err(super::Unsupported.into());
        }
        ensure!(
            kbps != 0 && rate != 0,
            "지원하지 않는 MP3 비트레이트 또는 주파수"
        );
        let size =
            kbps * if lsf { 72000 } else { 144000 } / rate as usize + usize::from(c >> 1 & 1);
        let side = if b & 1 == 0 { 6 } else { 4 };
        let channels = if d >> 6 == 3 { 1 } else { 2 };
        let main = side + [[17, 32], [9, 17]][lsf as usize][channels - 1];
        ensure!(size >= main && size <= data.len(), "잘린 MP3 프레임");
        if side == 6 {
            // Layer III의 보호 범위는 헤더 뒤 16비트와 side information이다.
            let mut crc = 0xffffu16;
            for &x in data[2..4].iter().chain(&data[6..main]) {
                crc ^= u16::from(x) << 8;
                for _ in 0..8 {
                    crc = (crc << 1) ^ if crc & 0x8000 != 0 { 0x8005 } else { 0 }
                }
            }
            ensure!(
                crc == u16::from_be_bytes([data[4], data[5]]),
                "MP3 제어 정보 CRC 오류"
            );
        }
        Ok(Self {
            rate,
            channels,
            size,
            side,
            main,
            lsf,
            ms: d & 0xe0 == 0x60,
            intensity: d & 0xd0 == 0x50,
        })
    }

    // 첫 프레임 안에서만 Xing을 읽고, 실제 프레임 수가 일치할 때만 지연을 제거한다.
    fn xing(&self, data: &[u8]) -> Option<(usize, usize, usize)> {
        // CRC 보호가 있는 LAME 파일도 Info 위치를 보호 비트가 없는 헤더에 맞춘다.
        let tag = [self.main, self.main + 4 - self.side]
            .into_iter()
            .filter_map(|offset| data.get(offset..self.size))
            .find(|v| matches!(v.get(..4), Some(b"Xing" | b"Info")))?;
        let flags = u32::from_be_bytes(tag.get(4..8)?.try_into().ok()?);
        let mut p = 8;
        let mut count = 0;
        for (mask, n) in [(1, 4), (2, 4), (4, 100), (8, 4)] {
            if flags & mask != 0 {
                if mask == 1 {
                    count = tag
                        .get(p..p + 4)
                        .map_or(0, |v| u32::from_be_bytes(v.try_into().unwrap()) as usize)
                }
                p += n
            }
        }
        if let Some(v) = tag.get(p..p + 24)
            && matches!(&v[..4], b"LAME" | b"Lavc" | b"Lavf")
        {
            let delay = (usize::from(v[21]) << 4) + usize::from(v[22] >> 4);
            let pad = (usize::from(v[22] & 15) << 8) + usize::from(v[23]);
            if pad >= 529 {
                return Some((count, delay + 529, pad - 529));
            }
        }
        Some((0, 0, 0))
    }
}

struct Bands {
    long: [usize; 23],
    short: [usize; 14],
}
impl Bands {
    fn new(rate: u32) -> Self {
        let long = match rate {
            48000 => [
                0, 4, 8, 12, 16, 20, 24, 30, 36, 42, 50, 60, 72, 88, 106, 128, 156, 190, 230, 276,
                330, 384, 576,
            ],
            44100 => [
                0, 4, 8, 12, 16, 20, 24, 30, 36, 44, 52, 62, 74, 90, 110, 134, 162, 196, 238, 288,
                342, 418, 576,
            ],
            32000 => [
                0, 4, 8, 12, 16, 20, 24, 30, 36, 44, 54, 66, 82, 102, 126, 156, 194, 240, 296, 364,
                448, 550, 576,
            ],
            24000 => [
                0, 6, 12, 18, 24, 30, 36, 44, 54, 66, 80, 96, 114, 136, 162, 194, 232, 278, 332,
                394, 464, 540, 576,
            ],
            8000 => [
                0, 12, 24, 36, 48, 60, 72, 88, 108, 132, 160, 192, 232, 280, 336, 400, 476, 566,
                568, 570, 572, 574, 576,
            ],
            _ => [
                0, 6, 12, 18, 24, 30, 36, 44, 54, 66, 80, 96, 116, 140, 168, 200, 238, 284, 336,
                396, 464, 522, 576,
            ],
        };
        let short = match rate {
            48000 => [0, 4, 8, 12, 16, 22, 28, 38, 50, 64, 80, 100, 126, 192],
            44100 => [0, 4, 8, 12, 16, 22, 30, 40, 52, 66, 84, 106, 136, 192],
            32000 => [0, 4, 8, 12, 16, 22, 30, 42, 58, 78, 104, 138, 180, 192],
            24000 => [0, 4, 8, 12, 18, 26, 36, 48, 62, 80, 104, 136, 180, 192],
            22050 => [0, 4, 8, 12, 18, 24, 32, 42, 56, 74, 100, 132, 174, 192],
            8000 => [0, 8, 16, 24, 36, 52, 72, 96, 124, 160, 162, 164, 166, 192],
            _ => [0, 4, 8, 12, 18, 26, 36, 48, 62, 80, 104, 134, 174, 192],
        };
        Self { long, short }
    }
}

#[derive(Default, Clone, Copy)]
struct Unit {
    length: usize,
    pairs: usize,
    gain: usize,
    compress: usize,
    kind: usize,
    mixed: bool,
    books: [usize; 3],
    gains: [usize; 3],
    regions: [usize; 2],
    pre: bool,
    scale: usize,
    quad: bool,
}
impl Unit {
    fn side(b: &mut Bits, h: &Header, bands: &Bands) -> Result<Self> {
        let mut g = Self {
            length: b.read(12)?,
            pairs: b.read(9)?,
            gain: b.read(8)?,
            compress: b.read(if h.lsf { 9 } else { 4 })?,
            ..Self::default()
        };
        ensure!(g.pairs <= 288, "MP3 계수 개수 초과");
        if b.read(1)? != 0 {
            g.kind = b.read(2)?;
            ensure!(g.kind != 0, "MP3 블록 종류 오류");
            g.mixed = b.read(1)? != 0;
            for v in &mut g.books[..2] {
                *v = b.read(5)?
            }
            for v in &mut g.gains {
                *v = b.read(3)?
            }
            g.regions = [
                if g.kind == 2 {
                    bands.short[3] * 3
                } else {
                    bands.long[8]
                },
                576,
            ];
        } else {
            for v in &mut g.books {
                *v = b.read(5)?
            }
            let a = b.read(4)? + 1;
            let z = a + b.read(3)? + 1;
            g.regions = [bands.long[a], bands.long[z.min(22)]];
        }
        g.pre = !h.lsf && b.read(1)? != 0;
        g.scale = b.read(1)? + 1;
        g.quad = b.read(1)? != 0;
        Ok(g)
    }
    fn scales(
        &mut self,
        b: &mut Bits,
        lsf: bool,
        reuse: usize,
        sf: &mut [usize; 39],
    ) -> Result<()> {
        let short = self.kind == 2;
        let c = self.compress;
        if !lsf {
            let a = [0, 0, 0, 0, 3, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4][c];
            let z = [0, 1, 2, 3, 0, 1, 2, 3, 1, 2, 3, 1, 2, 3, 2, 3][c];
            if short {
                let split = if self.mixed { 17 } else { 18 };
                for (i, v) in sf[..split + 18].iter_mut().enumerate() {
                    *v = b.read(if i < split { a } else { z })?
                }
                sf[split + 18..].fill(0);
            } else {
                for (i, (start, end)) in [(0, 6), (6, 11), (11, 16), (16, 21)]
                    .into_iter()
                    .enumerate()
                {
                    if reuse & (8 >> i) == 0 {
                        for v in &mut sf[start..end] {
                            *v = b.read(if i < 2 { a } else { z })?
                        }
                    }
                }
                sf[21] = 0;
            }
        } else {
            let (width, counts) = if c < 400 {
                (
                    [c / 80, c / 16 % 5, c / 4 % 4, c % 4],
                    [[6, 5, 5, 5], [9, 9, 9, 9], [6, 9, 9, 9]],
                )
            } else if c < 500 {
                let x = c - 400;
                (
                    [x / 20, x / 4 % 5, x % 4, 0],
                    [[6, 5, 7, 3], [9, 9, 12, 6], [6, 9, 12, 6]],
                )
            } else {
                self.pre = true;
                let x = c - 500;
                (
                    [x / 3, x % 3, 0, 0],
                    [[11, 10, 0, 0], [18, 18, 0, 0], [15, 18, 0, 0]],
                )
            };
            let mut pos = 0;
            for (n, w) in counts[if short { 1 + self.mixed as usize } else { 0 }]
                .into_iter()
                .zip(width)
            {
                for v in &mut sf[pos..pos + n] {
                    *v = b.read(w)?
                }
                pos += n
            }
            sf[pos..].fill(0);
        }
        Ok(())
    }
}

// 9비트까지는 한 번에 해석하고 긴 코드에만 추가 탐색을 쓴다.
struct Tree {
    nodes: Vec<[usize; 2]>,
    prefix: [(u16, u8); 512],
}
const LEAF: usize = 256;
impl Tree {
    fn new(codes: &[u32]) -> Self {
        let mut nodes = vec![[0; 2]];
        for (symbol, &code) in codes.iter().enumerate() {
            let mut p = 0;
            for i in (0..code >> 16).rev() {
                let bit = (((code & 65535) >> i) & 1) as usize;
                if i == 0 {
                    nodes[p][bit] = LEAF + symbol
                } else if nodes[p][bit] == 0 {
                    nodes[p][bit] = nodes.len();
                    nodes.push([0; 2])
                }
                p = nodes[p][bit];
            }
        }
        let prefix = std::array::from_fn(|v| {
            let mut p = 0;
            for i in 0..9 {
                p = nodes[p][v >> (8 - i) & 1];
                if p >= LEAF {
                    return (p as u16, (i + 1) as u8);
                }
            }
            (p as u16, 9)
        });
        Self { nodes, prefix }
    }
    #[inline]
    fn symbol(&self, word: u64) -> (usize, usize) {
        let (p, n) = self.prefix[(word >> 55) as usize];
        let mut p = p as usize;
        let mut n = n as usize;
        while p < LEAF {
            p = self.nodes[p][(word >> (63 - n)) as usize & 1];
            n += 1;
        }
        (p - LEAF, n)
    }
}
// 최대 19비트 부호와 13비트 확장 두 개, 부호 두 개가 한 번에 읽힌다.
// 같은 부호표를 쓰는 16~23, 24~31은 각각 트리 하나만 유지한다.
static BOOKS: LazyLock<Vec<Option<Tree>>> = LazyLock::new(|| {
    (0..=24)
        .map(|id| match id {
            0 | 4 | 14 | 17..=23 => None,
            _ => Some(Tree::new(tables::book(id).2)),
        })
        .collect()
});
static COUNT: LazyLock<Tree> = LazyLock::new(|| Tree::new(&tables::QUADS));
static POWER: LazyLock<[f32; 8207]> =
    LazyLock::new(|| std::array::from_fn(|i| (i as f64).powf(4. / 3.) as f32));

#[inline]
fn signed(word: u64, n: &mut usize, mut v: usize, extra: usize, power: &[f32]) -> f32 {
    if v == 0 {
        return 0.;
    }
    if v == 15 && extra != 0 {
        v += ((word << *n) >> (64 - extra)) as usize;
        *n += extra;
    }
    let negative = (word << *n) >> 63 != 0;
    *n += 1;
    if negative { -power[v] } else { power[v] }
}
fn quad(b: &mut Bits, flat: bool) -> Option<[f32; 4]> {
    let word = b.top();
    let (code, mut n) = if flat {
        (15 - (word >> 60) as usize, 4)
    } else {
        COUNT.symbol(word)
    };
    let mut values = [0.; 4];
    for (i, v) in values.iter_mut().enumerate() {
        if code & (8 >> i) != 0 {
            *v = if (word << n) >> 63 == 0 { 1. } else { -1. };
            n += 1;
        }
    }
    if n > b.end - b.pos {
        return None;
    }
    b.pos += n;
    Some(values)
}

impl Unit {
    fn spectrum(
        &self,
        b: &mut Bits,
        bands: &Bands,
        sf: &[usize; 39],
        lsf: bool,
    ) -> Result<[f32; 576]> {
        let mut x = [0.; 576];
        let mut pos = 0;
        for (book, end) in self
            .books
            .into_iter()
            .zip([self.regions[0], self.regions[1], 576])
        {
            let end = end.min(self.pairs * 2);
            if pos >= end {
                continue;
            }
            if book != 0 {
                let base = match book {
                    16..=23 => 16,
                    24..=31 => 24,
                    _ => book,
                };
                let tree = BOOKS[base].as_ref().context("예약된 MP3 부호표")?;
                let (side, extra, _) = tables::book(book);
                let power = &*POWER;
                for pair in x[pos..end].as_chunks_mut::<2>().0 {
                    let word = b.top();
                    let (symbol, mut n) = tree.symbol(word);
                    pair[0] = signed(word, &mut n, symbol / side, extra, power);
                    pair[1] = signed(word, &mut n, symbol % side, extra, power);
                    ensure!(n <= b.end - b.pos, "MP3 허프먼 코드 부족");
                    b.pos += n;
                }
            }
            pos = end
        }
        // 마지막 불완전한 네 계수는 패딩이다.
        while pos <= 572 && b.pos < b.end {
            let Some(v) = quad(b, self.quad) else { break };
            x[pos..pos + 4].copy_from_slice(&v);
            pos += 4
        }
        let gain = |v: usize| ((self.gain as f32 - 210.) * 0.25 - v as f32 * 0.5).exp2();
        let nlong = if self.kind != 2 {
            22
        } else if !self.mixed {
            0
        } else if lsf {
            6
        } else {
            8
        };
        for i in 0..nlong {
            let pre = if self.pre {
                [
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 3, 2, 0,
                ][i]
            } else {
                0
            };
            let mult = gain(self.scale * (sf[i] + pre));
            for v in &mut x[bands.long[i]..bands.long[i + 1]] {
                *v *= mult
            }
        }
        if self.kind == 2 {
            let mut p = bands.long[nlong];
            let mut index = nlong;
            for i in (if self.mixed { 3 } else { 0 })..13 {
                let len = bands.short[i + 1] - bands.short[i];
                if p >= pos {
                    break;
                }
                // 48 kHz의 마지막 단대역은 창 하나에 66개 계수를 쓴다.
                let mut temp = [0.; 3 * 66];
                for w in 0..3 {
                    let mult = gain(self.scale * sf[index] + 4 * self.gains[w]);
                    index += 1;
                    for j in 0..len {
                        temp[j * 3 + w] = x[p + w * len + j] * mult
                    }
                }
                x[p..p + 3 * len].copy_from_slice(&temp[..3 * len]);
                p += 3 * len;
            }
        }
        Ok(x)
    }
}

pub(super) fn decode(data: &[u8], report: impl Fn(usize, usize)) -> Result<Audio> {
    let initial = Header::parse(data)?;
    let rate = initial.rate;
    let channels = initial.channels;
    let bands = Bands::new(rate);
    let mut filters = [synthesis::Filter::default(); 2];
    let mut pcm = Vec::new();
    let trim = initial.xing(data);
    let mut offset = if trim.is_some() { initial.size } else { 0 };
    let mut reservoir = Vec::with_capacity(2048);
    let mut frames = 0;
    while offset < data.len() {
        let tail = &data[offset..];
        if tail.starts_with(b"TAG") || tail.starts_with(b"APETAGEX") || tail.iter().all(|&x| x == 0)
        {
            break;
        }
        let h = Header::parse(tail)?;
        ensure!(
            h.rate == rate && h.channels == channels,
            "MP3 채널 또는 주파수 변경"
        );
        if h.intensity {
            return Err(super::Unsupported.into());
        }
        let mut side = Bits::new(&tail[h.side..h.main]);
        let back = side.read(if h.lsf { 8 } else { 9 })?;
        side.read(if h.lsf { channels } else { 7 - 2 * channels })?;
        let mut reuse = [0; 2];
        if !h.lsf {
            for r in &mut reuse[..channels] {
                *r = side.read(4)?
            }
        }
        // 앞 프레임의 사용하지 않은 공간에 현재 프레임의 첫 비트가 들어갈 수 있다.
        ensure!(
            back <= reservoir.len(),
            "MP3 비트 저장소에 필요한 앞 프레임 누락"
        );
        let mut pos = (reservoir.len() - back) * 8;
        reservoir.extend_from_slice(&tail[h.main..h.size]);
        let mut sf = [[0; 39]; 2];
        let mut out = [[0.; 576]; 2];
        for gr in 0..if h.lsf { 1 } else { 2 } {
            let mut units = [Unit::default(); 2];
            let mut spectrum = [[0.; 576]; 2];
            for ch in 0..channels {
                let mut unit = Unit::side(&mut side, &h, &bands)?;
                let end = pos + unit.length;
                ensure!(end <= reservoir.len() * 8, "MP3 프레임 길이 초과");
                let mut b = Bits {
                    data: &reservoir,
                    pos,
                    end,
                };
                unit.scales(
                    &mut b,
                    h.lsf,
                    if gr == 0 { 0 } else { reuse[ch] },
                    &mut sf[ch],
                )?;
                spectrum[ch] = unit.spectrum(&mut b, &bands, &sf[ch], h.lsf)?;
                units[ch] = unit;
                pos = end;
            }
            if h.ms {
                let [left, right] = &mut spectrum;
                for (l, r) in left.iter_mut().zip(right) {
                    let (a, b) = (*l, *r);
                    *l = (a + b) * std::f32::consts::FRAC_1_SQRT_2;
                    *r = (a - b) * std::f32::consts::FRAC_1_SQRT_2;
                }
            }
            for ch in 0..channels {
                filters[ch].run(&units[ch], &mut spectrum[ch], &mut out[ch]);
            }
            pcm.try_reserve(576 * channels)?;
            for i in 0..576 {
                for channel in &out[..channels] {
                    pcm.push(channel[i].clamp(-1., 1.))
                }
            }
        }
        if reservoir.len() > 511 {
            reservoir.drain(..reservoir.len() - 511);
        }
        offset += h.size;
        frames += 1;
        report(offset, data.len());
    }
    ensure!(frames > 0, "MP3 오디오 프레임 없음");
    if let Some((expected, start, end)) = trim
        && expected == frames
        && start + end < pcm.len() / channels
    {
        pcm.truncate(pcm.len() - end * channels);
        pcm.drain(..start * channels);
    }
    Ok(Audio {
        rate,
        channels: channels as u16,
        depth: None,
        pcm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_codeword_decodes_even_with_nonzero_padding() {
        for id in (1..32).filter(|i| !matches!(i, 4 | 14)).chain([32]) {
            let codes = if id == 32 {
                &tables::QUADS[..]
            } else {
                tables::book(id).2
            };
            let tree = Tree::new(codes);
            for (i, &v) in codes.iter().enumerate() {
                let n = (v >> 16) as usize;
                let word = ((v & 65535) as u64) << (64 - n);
                for bits in [word, word | (u64::MAX >> n)] {
                    assert_eq!(tree.symbol(bits), (i, n), "book {id}");
                }
            }
        }
    }
}
