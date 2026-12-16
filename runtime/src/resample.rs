//! 모든 보이스가 음역과 위상별로 미리 계산한 창 함수 기반 sinc 필터를 공유한다.
//! 정수 위치는 원본을 읽고, 반복 경계에서만 탭마다 실제 읽을 위치를 보정한다.
use std::sync::OnceLock;
const TAPS: usize = 32;
const PHASES: usize = 128;
const BANDS: usize = 65;
type Kernel = [f32; TAPS];
static FILTERS: OnceLock<Vec<Kernel>> = OnceLock::new();
pub fn prepare() {
    FILTERS.get_or_init(|| {
        let mut filters = Vec::with_capacity(BANDS * PHASES);
        for band in 0..BANDS {
            let cutoff = 2_f64.powf(-(band as f64) / 8.);
            for phase in 0..PHASES {
                let mut weights = [0.; TAPS];
                let mut sum = 0.;
                for (i, w) in weights.iter_mut().enumerate() {
                    let x = i as f64 - 15. - phase as f64 / PHASES as f64;
                    let a = std::f64::consts::PI * x;
                    let sinc = if x.abs() < 1e-9 {
                        cutoff
                    } else {
                        (cutoff * a).sin() / a
                    };
                    *w = (sinc * (0.42 + 0.5 * (a / 16.).cos() + 0.08 * (2. * a / 16.).cos()))
                        as f32;
                    sum += *w;
                }
                for w in &mut weights {
                    *w /= sum
                }
                filters.push(weights);
            }
        }
        filters
    });
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct LoopWindow {
    pub start: usize,
    pub end: usize,
    pub reflected: bool,
}

impl LoopWindow {
    fn index(self, i: isize, sample_start: usize, wrapped: bool) -> usize {
        let lo = self.start as isize;
        let width = (self.end - self.start) as isize;
        if i < lo && !wrapped {
            return i.max(sample_start as isize) as usize;
        }
        let relative = i - lo;
        let offset = if self.reflected && width > 1 {
            let span = width - 1;
            let phase = relative.rem_euclid(2 * span);
            phase.min(2 * span - phase)
        } else {
            relative.rem_euclid(width)
        };
        self.start + offset as usize
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Reader {
    band: usize,
    identity: bool,
}
impl Reader {
    pub fn new(step: f64) -> Self {
        prepare();
        Self {
            band: ((step.log2().max(0.) * 8.).ceil() as usize).min(BANDS - 1),
            identity: step == 1.,
        }
    }
    pub fn frame(
        &self,
        pcm: &[f32],
        channels: usize,
        pos: f64,
        start: usize,
        end: usize,
    ) -> [f32; 2] {
        // 32탭 모두가 음원 안에 있는 일반적인 구간이다. 한 번만 범위를 검사하고
        // 연속된 메모리에서 읽는다. 합산 순서를 바꾸면 긴 잔향에서 오차가 누적된다.
        let center = pos as usize;
        if !(self.identity && pos.fract() == 0.)
            && center >= start.saturating_add(15)
            && center.saturating_add(16) < end
            && matches!(channels, 1 | 2)
        {
            let kernel = self.kernel(pos);
            let first = (center - 15) * channels;
            let samples = &pcm[first..first + TAPS * channels];
            if channels == 1 {
                let mut sum = 0.;
                for (&v, &w) in samples.iter().zip(kernel) {
                    sum += v * w;
                }
                return [sum; 2];
            }
            let mut sum = [0.; 2];
            for (&[l, r], &w) in samples.as_chunks::<2>().0.iter().zip(kernel) {
                sum[0] += l * w;
                sum[1] += r * w;
            }
            return sum;
        }
        self.read(pcm, channels, pos, |i| {
            i.clamp(start as isize, end as isize - 1) as usize
        })
    }

    pub(crate) fn loop_frame(
        &self,
        pcm: &[f32],
        channels: usize,
        pos: f64,
        sample: std::ops::Range<usize>,
        window: LoopWindow,
        wrapped: bool,
    ) -> [f32; 2] {
        let center = pos as usize;
        if center.saturating_add(16) < window.end
            && (!wrapped || center >= window.start.saturating_add(15))
        {
            return self.frame(pcm, channels, pos, sample.start, sample.end);
        }
        self.read(pcm, channels, pos, |i| {
            window.index(i, sample.start, wrapped)
        })
    }

    #[inline]
    fn kernel(&self, pos: f64) -> &'static Kernel {
        let phase = (pos.fract() * PHASES as f64) as usize;
        &FILTERS.get().unwrap()[self.band * PHASES + phase]
    }

    #[inline]
    fn read(
        &self,
        pcm: &[f32],
        channels: usize,
        pos: f64,
        index: impl Fn(isize) -> usize,
    ) -> [f32; 2] {
        let frame = |i: usize| {
            let s = &pcm[i * channels..(i + 1) * channels];
            match s {
                [v] => [*v, *v],
                [l, r] => [*l, *r],
                _ => {
                    let mut lr = [0.; 2];
                    for (i, &v) in s.iter().enumerate() {
                        lr[i % 2] += v
                    }
                    [
                        lr[0] / channels.div_ceil(2) as f32,
                        lr[1] / (channels / 2) as f32,
                    ]
                }
            }
        };
        if self.identity && pos.fract() == 0. {
            return frame(pos as usize);
        }
        let kernel = self.kernel(pos);
        let mut out = [0.; 2];
        for (j, &w) in kernel.iter().enumerate() {
            let i = index(pos as isize + j as isize - 15);
            let s = frame(i);
            out[0] += s[0] * w;
            out[1] += s[1] * w;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contiguous_paths_keep_all_phases_and_trim_boundaries_bit_exact() {
        for ch in [1, 2, 4] {
            let pcm: Vec<_> = (0..128 * ch).map(|i| (i as f32 * 0.33).sin()).collect();
            for step in [0.6, 1., 1.25, 8.] {
                let reader = Reader::new(step);
                for frame in [5, 19, 20, 61, 82, 83, 98] {
                    for phase in 0..PHASES {
                        let pos = frame as f64 + phase as f64 / PHASES as f64;
                        let expected = reader.read(&pcm, ch, pos, |i| i.clamp(5, 98) as usize);
                        let actual = reader.frame(&pcm, ch, pos, 5, 99);
                        assert_eq!(actual.map(f32::to_bits), expected.map(f32::to_bits));
                    }
                }
            }
        }
    }

    #[test]
    fn sinc_taps_follow_the_loop_and_preserve_the_first_attack() {
        let reader = Reader::new(1.25);
        // Guard samples in the release tail would be very audible if read at the seam.
        let data = [0.9, 0.7, -0.4, 0.25, -0.75, 0.5, 0.99, 0.99];
        for reflected in [false, true] {
            let window = LoopWindow {
                start: 2,
                end: 6,
                reflected,
            };
            let cycle: &[f32] = if reflected {
                &[-0.4, 0.25, -0.75, 0.5, -0.75, 0.25]
            } else {
                &data[2..6]
            };
            let history = cycle.repeat(8);
            let mut first = data[..2].to_vec();
            first.extend_from_slice(&history);
            for pos in [1.25, 2.5, 4.5, 5.25] {
                assert_eq!(
                    reader.loop_frame(&data, 1, pos, 0..8, window, false),
                    reader.frame(&first, 1, pos, 0, first.len())
                );
            }
            let reference = cycle.repeat(16);
            let offset = (cycle.len() * 8) as f64;
            for pos in [2.25, 4.5, 5.25] {
                assert_eq!(
                    reader.loop_frame(&data, 1, pos, 0..8, window, true),
                    reader.frame(&reference, 1, offset + pos - 2., 0, reference.len())
                );
            }
        }
        let single = LoopWindow {
            start: 3,
            end: 4,
            reflected: true,
        };
        assert!((reader.loop_frame(&data, 1, 3.75, 0..8, single, true)[0] - data[3]).abs() < 1e-6);
    }

    #[test]
    fn octave_up_rejects_foldback_while_preserving_passband_and_stereo() {
        let energy = |hz: f32| {
            let pcm: Vec<_> = (0..2048)
                .flat_map(|n| {
                    let x = (n as f32 * hz * std::f32::consts::TAU / 48000.).sin();
                    [x, -x]
                })
                .collect();
            let reader = Reader::new(2.);
            (16..1008)
                .map(|i| {
                    let [l, r] = reader.frame(&pcm, 2, 2. * i as f64, 0, 2048);
                    assert!((l + r).abs() < 1e-6);
                    l * l
                })
                .sum::<f32>()
                / 992.
        };
        assert!(energy(1000.) > 0.45);
        assert!(energy(16000.) < 0.0001);
    }
}
