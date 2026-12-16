//! MPEG-1 Layer III, 48 kHz 스테레오 전용. 1 kbps당 프레임 크기는 3바이트다.
//! 비트 저장소를 쓰지 않아 이전 프레임에 부호를 나눠 쓰지 않는다.
#[path = "mp3/analysis.rs"]
mod analysis;
#[path = "mp3/huffman.rs"]
mod huffman;
use crate::mp3_tables as tables;
use std::io::{self, Seek, Write};

const LONG: [usize; 23] = [
    0, 4, 8, 12, 16, 20, 24, 30, 36, 42, 50, 60, 72, 88, 106, 128, 156, 190, 230, 276, 330, 384,
    576,
];
const SHORT: [usize; 14] = [0, 4, 8, 12, 16, 22, 28, 38, 50, 64, 80, 100, 126, 192];
const FRAME: usize = 960;
const SAMPLES: usize = 1152;
pub(super) const RATES: [u16; 6] = [128, 160, 192, 224, 256, 320];
const DELAY: usize = 576;
const SKIP: usize = DELAY + 529;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Long,
    Start,
    Short,
    Stop,
}

struct Bits {
    bytes: [u8; FRAME],
    pos: usize,
}
impl Bits {
    fn new() -> Self {
        Self {
            bytes: [0; FRAME],
            pos: 0,
        }
    }
    fn code(&mut self, code: u32) {
        self.put((code & 65535) as usize, (code >> 16) as usize);
    }
    fn put(&mut self, value: usize, mut n: usize) {
        debug_assert!(n == usize::BITS as usize || value < 1 << n);
        while n > 0 {
            let space = 8 - self.pos % 8;
            let take = n.min(space);
            n -= take;
            self.bytes[self.pos / 8] |=
                (((value >> n) & ((1 << take) - 1)) << (space - take)) as u8;
            self.pos += take;
        }
    }
}

struct Spectrum {
    values: [f32; 576],
    power: [f32; 576],
    block: Block,
    scale: [usize; 36],
    offset: i32,
}
struct Packed {
    gain: usize,
    q: [u16; 576],
    plan: huffman::Plan,
    len: usize,
}

impl Spectrum {
    fn new(values: [f32; 576], block: Block) -> Self {
        let peak = values.iter().fold(0f32, |p, &x| p.max(x.abs()));
        let offset = (peak.max(1e-9).log2() * 1.5).round() as i32;
        let mut scale = [0; 36];
        let mut power = [0.; 576];
        // 마지막 대역은 스케일 팩터를 전송하지 않는다. 나머지 대역은
        // 약한 배음에도 비트를 배분하도록 대역 피크와 전체 피크의 차이를 이용한다.
        let short = block == Block::Short;
        let bands: &[usize] = if short { &SHORT } else { &LONG };
        let mut pos = 0;
        for (i, pair) in bands.windows(2).enumerate() {
            for w in 0..if short { 3 } else { 1 } {
                let end = pos + pair[1] - pair[0];
                let top = values[pos..end].iter().fold(0f32, |p, &x| p.max(x.abs()));
                let difference = (peak.max(1e-9) / top.max(1e-9)).log2();
                let sf = if i == bands.len() - 2 {
                    0
                } else {
                    (3.0 + difference * 0.32 - pos as f32 / 480.)
                        .round()
                        .clamp(0., 7.) as usize
                };
                if i < bands.len() - 2 {
                    scale[if short { i * 3 + w } else { i }] = sf;
                }
                let factor = (sf as f32 * 0.375).exp2();
                for j in pos..end {
                    let x = values[j].abs();
                    power[j] = (x * x.sqrt()).sqrt() * factor;
                }
                pos = end;
            }
        }
        Self {
            values,
            power,
            block,
            scale,
            offset,
        }
    }
    fn quantize(&self, base: i32) -> Option<Packed> {
        let gain = (base + self.offset).clamp(0, 255) as usize;
        // 복원식의 역연산. |x|^(3/4)은 한 번만 계산하고 탐색 중에는 공통 배율만 바꾼다.
        let step = ((210. - gain as f32) * 0.1875).exp2();
        let mut q = [0; 576];
        for (v, &x) in q.iter_mut().zip(&self.power) {
            *v = (x * step + 0.4054) as u16;
            if *v > 8206 {
                return None;
            }
        }
        let plan = huffman::Plan::measure(&q, self.block);
        let len = plan.bits
            + if plan.bits == 0 {
                0
            } else if self.block == Block::Short {
                108
            } else {
                63
            };
        (len <= 4095).then_some(Packed { gain, q, plan, len })
    }
    fn emit(&self, bits: &mut Bits, p: &Packed) {
        if p.len == 0 {
            return;
        }
        let start = bits.pos;
        for &s in &self.scale[..if self.block == Block::Short { 36 } else { 21 }] {
            bits.put(s, 3);
        }
        p.plan.write(bits, &p.q, &self.values);
        debug_assert_eq!(bits.pos - start, p.len);
    }
}

// 4개의 채널·시간 구간에서 필요한 비트 수를 함께 계산한다.
fn pack(spectra: &mut [Spectrum; 4], limit: usize) -> io::Result<[Packed; 4]> {
    let (mut lo, mut hi) = (0, 256);
    let mut best = None;
    let mut trial = Vec::with_capacity(4);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let mut budget = limit;
        trial.clear();
        for s in spectra.iter() {
            let Some(p) = s.quantize(mid) else { break };
            if p.len > budget {
                break;
            }
            budget -= p.len;
            trial.push(p);
        }
        // 일부 디코더는 길이 0인 마지막 구간도 시작 바이트를 먼저 읽는다.
        // 앞 구간이 모든 비트를 차지해 빈 구간이 프레임 밖에서 시작하지 않도록 한다.
        if trial.len() == 4 && (budget > 0 || trial[3].len > 0) {
            hi = mid;
            let mut values = trial.drain(..);
            best = Some(std::array::from_fn(|_| values.next().unwrap()));
        } else {
            lo = mid + 1;
        }
    }
    let mut packed = best.ok_or_else(|| io::Error::other("MP3 프레임 비트 한도 초과"))?;
    refine(spectra, &mut packed, limit);
    Ok(packed)
}

// 양자화 후 남은 비트는 실제 복원 오차를 줄일 수 있는 대역에 쓴다.
// 전체 음량만으로 순위를 매기면 약한 배음이, 상대 오차만 보면 주선율이 손해를 본다.
fn refine(spectra: &mut [Spectrum; 4], packed: &mut [Packed; 4], limit: usize) {
    static RECON: std::sync::LazyLock<Vec<f32>> =
        std::sync::LazyLock::new(|| (0..=8206).map(|n| (n as f32).powf(4. / 3.)).collect());
    let mut spare =
        limit - usize::from(packed[3].len == 0) - packed.iter().map(|p| p.len).sum::<usize>();
    let mut choices = Vec::with_capacity(144);
    for (ch, (s, p)) in spectra.iter().zip(packed.iter()).enumerate() {
        if p.len == 0 {
            continue;
        }
        let short = s.block == Block::Short;
        let bands: &[usize] = if short { &SHORT } else { &LONG };
        let mut start = 0;
        let mut index = 0;
        let gain = (210. - p.gain as f32) * 0.1875;
        for pair in bands[..bands.len() - 1].windows(2) {
            for _ in 0..if short { 3 } else { 1 } {
                let end = start + pair[1] - pair[0];
                let sf = s.scale[index];
                if sf < 7 {
                    let mut improved = 0.;
                    let mut energy = 0.;
                    let old = (-gain * 4. / 3. - sf as f32 * 0.5).exp2();
                    let step = (gain + 0.375).exp2();
                    for i in start..end {
                        let x = s.values[i].abs();
                        let q = (s.power[i] * step + 0.4054) as usize;
                        if q > 8206 {
                            improved = 0.;
                            break;
                        }
                        let err = x - RECON[p.q[i] as usize] * old;
                        let new = x - RECON[q] * old * std::f32::consts::FRAC_1_SQRT_2;
                        improved += err * err - new * new;
                        energy += x * x;
                    }
                    if improved > 0. {
                        let weight = improved / ((energy + 1e-14).sqrt() * (end - start) as f32);
                        choices.push((weight, ch, index, start, end, step));
                    }
                }
                index += 1;
                start = end;
            }
        }
    }
    choices.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for (_, ch, index, start, end, step) in choices {
        if spare == 0 {
            break;
        }
        let s = &mut spectra[ch];
        let p = &mut packed[ch];
        let mut q = p.q;
        for (v, &power) in q[start..end].iter_mut().zip(&s.power[start..end]) {
            *v = (power * step + 0.4054) as u16;
        }
        let plan = huffman::Plan::measure(&q, s.block);
        let len = p.len - p.plan.bits + plan.bits;
        if len <= 4095 && len <= p.len + spare {
            spare = spare + p.len - len;
            s.scale[index] += 1;
            p.q = q;
            p.len = len;
            p.plan = plan;
        }
    }
}

fn crc(mut c: u16, bytes: &[u8]) -> u16 {
    for &v in bytes {
        c ^= u16::from(v);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xa001 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    c
}

// 32밴드 필터의 중심은 입력보다 240프레임 늦다. 다음 변환 구간의
// 경계(576/2 - 240 = 48)부터 미리 검사해야 시작 창을 한 구간 앞에 넣을 수 있다.
#[derive(Default)]
struct Attack {
    last: [f32; 2],
    envelope: [f32; 2],
    short: bool,
    remaining: u8,
}
impl Attack {
    fn next(&mut self, lookahead: &[f32]) -> Block {
        for t in lookahead.as_chunks::<192>().0 {
            let mut energy = [0.; 2];
            for pair in t.as_chunks::<2>().0 {
                for c in 0..2 {
                    let d = pair[c] - self.last[c];
                    energy[c] += d * d + 0.002 * pair[c] * pair[c];
                }
                self.last = *pair;
            }
            for (level, now) in self.envelope.iter_mut().zip(energy) {
                if now > 14. * *level + 0.0001 {
                    self.remaining = 2;
                }
                *level = now.max(*level * 0.60);
            }
        }
        let next = self.remaining > 0;
        self.remaining = self.remaining.saturating_sub(1);
        let block = match (self.short, next) {
            (false, false) => Block::Long,
            (false, true) => Block::Start,
            (true, true) => Block::Short,
            (true, false) => Block::Stop,
        };
        self.short = next;
        block
    }
}

pub(super) struct Encoder<W> {
    out: W,
    frame_bytes: usize,
    header: u32,
    filters: [analysis::Filter; 2],
    buffer: Vec<f32>,
    samples: u64,
    frames: u32,
    checksum: u16,
    attack: Attack,
}

impl<W: Write + Seek> Encoder<W> {
    #[cfg(test)]
    pub(super) fn new(out: W) -> io::Result<Self> {
        Self::with_rate(out, 320)
    }
    pub(super) fn with_rate(mut out: W, kbps: u16) -> io::Result<Self> {
        let index = RATES
            .iter()
            .position(|&v| v == kbps)
            .ok_or_else(|| io::Error::other("지원하지 않는 MP3 비트레이트"))?
            + 9;
        let frame_bytes = kbps as usize * 3;
        out.write_all(&[0; FRAME][..frame_bytes])?;
        // 두 필터 뱅크의 총 지연은 480+576이다. 49개를 더해 표준 지연 필드에 맞춘다.
        let mut buffer = Vec::with_capacity(SAMPLES * 4);
        buffer.resize(2 * (SKIP - 1056), 0.);
        Ok(Self {
            out,
            frame_bytes,
            header: 0xfffb0444 | ((index as u32) << 12),
            filters: std::array::from_fn(|_| analysis::Filter::new()),
            buffer,
            samples: 0,
            frames: 0,
            checksum: 0,
            attack: Attack::default(),
        })
    }
    pub(super) fn push(&mut self, mut pcm: &[f32]) -> io::Result<()> {
        if !pcm.len().is_multiple_of(2) {
            return Err(io::Error::other("MP3 스테레오 프레임 누락"));
        }
        self.samples += (pcm.len() / 2) as u64;
        while !pcm.is_empty() {
            let take = pcm.len().min(SAMPLES * 4 - self.buffer.len());
            self.buffer.extend(
                pcm[..take]
                    .iter()
                    .map(|&v| if v.is_finite() { v.clamp(-1., 1.) } else { 0. }),
            );
            pcm = &pcm[take..];
            if self.buffer.len() == SAMPLES * 4 {
                self.frame()?;
            }
        }
        Ok(())
    }
    fn frame(&mut self) -> io::Result<()> {
        let mut values = [[0.; 576]; 4];
        let blocks = std::array::from_fn::<_, 2, _>(|gr| {
            self.attack.next(&self.buffer[gr * 1152..][96..1248])
        });
        for gr in 0..2 {
            let input = &self.buffer[gr * 1152..(gr + 1) * 1152];
            for c in 0..2 {
                values[2 * gr + c] = self.filters[c].analyze(input, c, blocks[gr]);
            }
        }
        let mut cross = 0.;
        let mut energy = 0.;
        for pair in values.as_chunks::<2>().0 {
            for (&l, &r) in pair[0].iter().zip(&pair[1]) {
                cross += 2. * l * r;
                energy += l * l + r * r;
            }
        }
        // 첫 두 프레임의 채널 모드가 다르면 헤더 탐색에 실패하는 디코더가 있다.
        // Joint Stereo를 유지하고 상관도가 높을 때만 M/S 부가 비트를 켠다.
        let ms = cross.abs() > 0.35 * energy;
        if ms {
            for pair in values.as_chunks_mut::<2>().0 {
                for i in 0..576 {
                    let (l, r) = (pair[0][i], pair[1][i]);
                    pair[0][i] = (l + r) * std::f32::consts::FRAC_1_SQRT_2;
                    pair[1][i] = (l - r) * std::f32::consts::FRAC_1_SQRT_2;
                }
            }
        }
        let mut spectra = std::array::from_fn(|i| Spectrum::new(values[i], blocks[i / 2]));
        let packed = pack(&mut spectra, (self.frame_bytes - 36) * 8)?;
        let mut bits = Bits::new();
        bits.put(self.header as usize | (usize::from(ms) << 5), 32);
        bits.put(0, 20);
        for (s, p) in spectra.iter().zip(&packed) {
            p.plan.side(
                &mut bits,
                s.block,
                p.gain,
                p.len,
                if p.len == 0 { 0 } else { 13 },
            );
        }
        debug_assert_eq!(bits.pos, 36 * 8);
        for (s, p) in spectra.iter().zip(&packed) {
            s.emit(&mut bits, p);
        }
        if bits.pos > self.frame_bytes * 8 {
            return Err(io::Error::other("MP3 부호 길이 초과"));
        }
        let payload = &bits.bytes[..self.frame_bytes];
        self.checksum = crc(self.checksum, payload);
        self.out.write_all(payload)?;
        self.frames = self
            .frames
            .checked_add(1)
            .ok_or_else(|| io::Error::other("MP3 프레임 수 초과"))?;
        self.buffer.drain(..SAMPLES * 2);
        Ok(())
    }
    pub(super) fn finish(mut self) -> io::Result<()> {
        // 극히 짧은 효과음도 디코더가 연속 오디오 헤더 두 개를 찾을 수 있게 한다.
        let frames = (self.samples + SKIP as u64).div_ceil(SAMPLES as u64).max(2);
        while u64::from(self.frames) < frames {
            self.buffer.resize(SAMPLES * 4, 0.);
            self.frame()?;
        }
        let pad = (frames * SAMPLES as u64 - self.samples - DELAY as u64) as u32;
        let size = (frames + 1) * self.frame_bytes as u64;
        let mut info = [0u8; FRAME];
        info[..4].copy_from_slice(&self.header.to_be_bytes());
        info[36..40].copy_from_slice(b"Info");
        // 4 GiB 이상이면 32비트 크기와 탐색표를 생략한다. 프레임 수는 유지한다.
        let bytes = u32::try_from(size).ok();
        info[43] = if bytes.is_some() { 15 } else { 1 };
        info[44..48].copy_from_slice(&self.frames.to_be_bytes());
        let offset = if let Some(bytes) = bytes {
            info[48..52].copy_from_slice(&bytes.to_be_bytes());
            for i in 0..100 {
                info[52 + i] = (i * 256 / 100) as u8;
            }
            156
        } else {
            48
        };
        // LAME은 디코더가 지연·패딩 필드를 인식할 때 검사하는 4바이트 접두사다.
        // 나머지 5바이트에는 실제 인코더 이름을 기록한다.
        let tag = &mut info[offset..];
        tag[..9].copy_from_slice(b"LAMEAmigo");
        tag[9] = 1;
        tag[20] = (self.frame_bytes / 3).min(255) as u8;
        tag[21..24].copy_from_slice(&(((DELAY as u32) << 12) | pad).to_be_bytes()[1..]);
        tag[24] = 0x44;
        tag[28..32].copy_from_slice(&bytes.unwrap_or(0).to_be_bytes());
        tag[32..34].copy_from_slice(&self.checksum.to_be_bytes());
        let sum = crc(0, &info[..offset + 34]);
        info[offset + 34..offset + 36].copy_from_slice(&sum.to_be_bytes());
        self.out.rewind()?;
        self.out.write_all(&info[..self.frame_bytes])?;
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn encode(data: &[f32], frames: usize) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        let mut enc = Encoder::new(&mut out).unwrap();
        for block in data.chunks(frames * 2) {
            enc.push(block).unwrap();
        }
        enc.finish().unwrap();
        out.into_inner()
    }

    fn decode(bytes: &[u8]) -> Vec<f32> {
        let mut file = tempfile::Builder::new().suffix(".mp3").tempfile().unwrap();
        file.write_all(bytes).unwrap();
        let sample = crate::audio_export::decode_export(file.path()).unwrap();
        assert_eq!((sample.rate, sample.channels), (48_000, 2));
        sample.pcm.iter().copied().collect()
    }

    #[test]
    fn bitrate_headers_and_gapless_length() {
        let mut dst = Cursor::new(Vec::new());
        assert!(Encoder::with_rate(&mut dst, 96).is_err());
        let input: Vec<_> = (0..32120).map(|i| (i as f32 * 0.05).sin() * 0.25).collect();
        for (index, kbps) in RATES.into_iter().enumerate() {
            let mut out = Cursor::new(Vec::new());
            let mut encoder = Encoder::with_rate(&mut out, kbps).unwrap();
            encoder.push(&input).unwrap();
            encoder.finish().unwrap();
            let bytes = out.into_inner();
            assert!(bytes.len().is_multiple_of(kbps as usize * 3));
            for frame in bytes.chunks(kbps as usize * 3) {
                assert_eq!(frame[2] >> 4, index as u8 + 9);
            }
            let y = decode(&bytes);
            assert_eq!(y.len(), input.len());
            assert!(
                y.iter()
                    .zip(&input)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
                    < input.len() as f32 * 0.001
            );
        }
    }
    #[test]
    fn trim_does_not_eat_first_or_last_attack() {
        for n in [4, 47, 48, 1151, 1152, 1153, 2303, 2400, 4801] {
            let mut x = vec![0.; n * 2];
            x[0] = 0.5;
            x[n * 2 - 1] = -0.8;
            let y = decode(&encode(&x, 31));
            assert_eq!(y.len(), x.len());
            assert!((y[0] - 0.5).abs() < 0.08 && (y[n * 2 - 1] + 0.8).abs() < 0.08);
        }
    }

    #[test]
    fn silence_and_invalid_input() {
        let mut out = Cursor::new(Vec::new());
        let mut enc = Encoder::new(&mut out).unwrap();
        assert!(enc.push(&[0.]).is_err());
        enc.push(&[f32::NAN, f32::INFINITY].repeat(4000)).unwrap();
        enc.finish().unwrap();
        assert_eq!(decode(&out.into_inner()), vec![0.; 8000]);
    }

    #[test]
    fn channel_modes_and_chunk_boundaries() {
        let mut x = Vec::new();
        for i in 0..16_000 {
            let tone = (i as f32 * std::f32::consts::TAU / 100.).sin() * 0.5;
            x.extend(match i / 4000 {
                0 => [tone, tone],
                1 => [tone, -tone],
                2 => [tone, 0.],
                _ => [0., tone],
            });
        }
        let bytes = encode(&x, 1);
        assert_eq!(bytes, encode(&x, 8192));
        assert_eq!(bytes.len() % FRAME, 0);
        let mut modes = [false; 2];
        let mut windows = [false; 4];
        for frame in bytes.as_chunks::<FRAME>().0.iter().skip(1) {
            assert_eq!(&frame[..3], &[0xff, 0xfb, 0xe4]);
            modes[usize::from((frame[3] >> 5) & 1)] = true;
            // 창 전환 플래그는 20비트 공통 헤더와 33비트 채널 정보 다음에 온다.
            for start in [32 + 20 + 33, 32 + 20 + 33 + 2 * 59] {
                let bit = |i: usize| (frame[i / 8] >> (7 - i % 8)) & 1;
                let kind = if bit(start) == 1 {
                    2 * bit(start + 1) + bit(start + 2)
                } else {
                    0
                };
                windows[usize::from(kind)] = true;
            }
        }
        assert!(modes.into_iter().all(|v| v));
        assert!(windows.into_iter().all(|v| v));
        let y = decode(&bytes);
        assert_eq!(y.len(), x.len());
        let error = x.iter().zip(y).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
        assert!(error / (x.len() as f32) < 1e-5);
    }

    #[test]
    fn full_scale_noise_stays_inside_the_bit_budget() {
        let mut rng = 31u32;
        let x: Vec<_> = (0..24000)
            .map(|_| {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                rng as i32 as f32 / i32::MAX as f32
            })
            .collect();
        let y = decode(&encode(&x, 997));
        assert_eq!(x.len(), y.len());
        let error = x.iter().zip(y).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
        assert!(error / (x.len() as f32) < 0.03);
    }
    #[test]
    fn short_windows_limit_pre_echo() {
        // 강한 역상 타격과 작은 스테레오 타격을 400프레임 간격으로 넣는다.
        // 매번 다른 변환 창 위치에 걸리도록 주기를 고른다.
        let mut x = vec![0.; 144_000 * 2];
        let attacks = (5000..144_000).step_by(10780);
        for i in attacks.clone() {
            x[i * 2..i * 2 + 2].copy_from_slice(&[0.9, -0.9]);
            x[i * 2 + 800..i * 2 + 802].copy_from_slice(&[0.25, 0.6]);
        }
        let y = decode(&encode(&x, 4096));
        let mut energy = 0.;
        for i in attacks.clone() {
            assert!(y[i * 2] > 0.7 && y[i * 2 + 1] < -0.7);
            for v in &y[2 * (i - 480)..2 * (i - 240)] {
                energy += v * v;
            }
        }
        let rms_db = 10. * (energy / (attacks.count() * 480) as f32).log10();
        assert!(rms_db < -59., "타격 5~10 ms 전 {rms_db} dBFS");
    }
}
