//! 한 장치만 믹서를 진행시키고 나머지는 같은 PCM을 각자의 클록에 맞춰 읽는다.
//! 읽는 장치가 늦어져도 합주나 녹음이 기다리지 않도록 고정 크기 링을 사용한다.
use super::Settings;
use cpal::{FromSample, SizedSample};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::*},
};

const BLOCK: usize = 4096;
type Render = Box<dyn FnMut(&mut [f32]) + Send>;

struct Producer {
    render: Render,
    scratch: Vec<f32>,
}

pub(super) struct Mix {
    pub settings: Settings,
    producer: Mutex<Producer>,
    pcm: Box<[AtomicU32]>,
    end: AtomicU64,
    next_frame: AtomicU64,
    multiple: AtomicBool,
    primary: AtomicUsize,
}

impl Mix {
    pub fn new(settings: Settings, render: impl FnMut(&mut [f32]) + Send + 'static) -> Self {
        let ch = settings.layout.channels();
        let frames = (settings.rate as usize / 2).max(BLOCK * 4);
        Self {
            settings,
            producer: Mutex::new(Producer {
                render: Box::new(render),
                scratch: vec![0.; BLOCK * ch],
            }),
            pcm: (0..frames * ch).map(|_| AtomicU32::new(0)).collect(),
            end: AtomicU64::new(0),
            next_frame: AtomicU64::new(0),
            multiple: AtomicBool::new(false),
            primary: AtomicUsize::new(0),
        }
    }

    pub fn promote(&self, id: usize, multiple: bool) {
        self.multiple.store(multiple, Release);
        self.primary.store(id, Release);
    }

    // 동시에 장치를 교체해도 렌더러 소유권은 한 콜백에만 있다.
    fn produce(&self, id: usize, until: u64, next: u64) -> bool {
        let Ok(mut producer) = self.producer.try_lock() else {
            return false;
        };
        if self.primary.load(Acquire) != id {
            return false;
        }
        let Producer { render, scratch } = &mut *producer;
        // 보조 장치가 기준 장치와 같은 시점의 PCM을 읽을 수 있도록
        // 여러 출력이 열려 있을 때만 15ms를 미리 준비한다. 하나로 돌아오면
        // 남아 있는 PCM부터 소비하여 연주 위치가 앞으로 뛰지 않게 한다.
        let until = if self.multiple.load(Acquire) {
            until + self.reserve()
        } else {
            until
        };
        let mut end = self.end.load(Relaxed);
        let ch = self.settings.layout.channels();
        while end < until {
            let n = ((until - end) as usize).min(BLOCK);
            let samples = &mut scratch[..n * ch];
            render(samples);
            let start = (end as usize).wrapping_mul(ch) % self.pcm.len();
            for (dst, value) in self.pcm[start..].iter().chain(self.pcm.iter()).zip(samples) {
                dst.store(value.to_bits(), Relaxed);
            }
            end += n as u64;
            self.end.store(end, Release);
        }
        self.next_frame.store(next, Release);
        true
    }

    fn reserve(&self) -> u64 {
        (self.settings.rate as u64 * 15).div_ceil(1000)
    }
}

#[derive(Default)]
pub(super) struct Reader {
    at: Option<f64>,
    leader: bool,
    lag: f64,
}

impl Reader {
    pub fn read<T: SizedSample + FromSample<f32>>(
        &mut self,
        mix: &Mix,
        id: usize,
        device: Settings,
        data: &mut [T],
    ) {
        let channels = device.layout.channels();
        let src = mix.settings.layout.channels();
        let step = mix.settings.rate as f64 / device.rate as f64;
        // 큰 콜백이나 극단적인 샘플레이트 비율에서도 방금 만든 PCM이 덮이지 않도록 한다.
        let max_frames = ((BLOCK as f64 / step) as usize).clamp(1, BLOCK);
        for block in data.chunks_mut(max_frames * channels) {
            let leader = mix.primary.load(Acquire) == id;
            let end = mix.end.load(Acquire);
            if leader != self.leader {
                self.at = None;
                self.leader = leader;
            }
            let count = block.len() / channels;
            let span = count as f64 * step;
            let mut speed = step;
            let mut at;
            if leader {
                at = self
                    .at
                    .unwrap_or_else(|| mix.next_frame.load(Acquire) as f64);
                let until = (at + (count - 1) as f64 * step).ceil() as u64 + 1;
                if !mix.produce(id, until, (at + span).round() as u64) {
                    block.fill(T::EQUILIBRIUM);
                    self.at = None;
                    continue;
                }
            } else {
                // 정상적인 콜백 간격 차이는 짧은 여유분으로 흡수한다. 장치 클록이
                // 조금씩 달라도 재생 지연이 계속 누적되지 않도록 읽기 속도를 보정한다.
                let reserve = (mix.reserve() as f64).max(span);
                let target = span + reserve;
                let anchor = end as f64 - target;
                at = self.at.unwrap_or(anchor);
                let behind = end as f64 - at;
                let stale = (mix.settings.rate as f64 * 0.080)
                    .max(3. * span)
                    .min((mix.pcm.len() / src) as f64 * 0.8);
                if behind > stale || behind < 0. {
                    at = anchor;
                    self.lag = 0.;
                } else {
                    self.lag += (behind - target - self.lag) * 0.02;
                    speed *= 1. + (self.lag / mix.settings.rate as f64).clamp(-0.002, 0.002);
                }
            }
            // 가장 흔한 기준 장치의 모노/스테레오 출력은 보간과 재배열을 건너뛴다.
            if leader && step == 1. && src == channels && channels <= 2 {
                let start = (at as usize).wrapping_mul(src) % mix.pcm.len();
                for (dest, value) in block
                    .iter_mut()
                    .zip(mix.pcm[start..].iter().chain(mix.pcm.iter()))
                {
                    *dest = T::from_sample(f32::from_bits(value.load(Relaxed)));
                }
                self.at = Some(at + span);
                continue;
            }
            let end = mix.end.load(Acquire);
            let order = device.layout.device_order();
            for out in block.chunks_exact_mut(channels) {
                if at < 0. || at.ceil() as u64 >= end {
                    out.fill(T::EQUILIBRIUM);
                    if at < 0. {
                        at += speed;
                    }
                    continue;
                }
                let start = (at as usize).wrapping_mul(src) % mix.pcm.len();
                let frac = at.fract() as f32;
                let mut frame = [0.; 8];
                for (i, v) in frame[..src].iter_mut().enumerate() {
                    *v = f32::from_bits(mix.pcm[start + i].load(Relaxed));
                    if frac > 0. {
                        let next = f32::from_bits(
                            mix.pcm[(start + src + i) % mix.pcm.len()].load(Relaxed),
                        );
                        *v += (next - *v) * frac;
                    }
                }
                map_channels(&mut frame, src, channels);
                for (dest, &i) in out.iter_mut().zip(&order) {
                    *dest = T::from_sample(frame[i]);
                }
                at += speed;
            }
            self.at = Some(at);
        }
    }
}

// PCM은 WAVE 순서를 유지하다 장치 직전에만 변환한다. 센터·후방을 잃지 않도록
// 접어 넣으며, 전용 저역 채널은 스테레오 스피커에 중복 전송하지 않는다.
fn map_channels(f: &mut [f32; 8], src: usize, dest: usize) {
    if src == dest {
        return;
    }
    if src == 1 {
        f[1] = f[0];
        return;
    }
    if src == 4 && dest >= 6 {
        f.swap(2, 4);
        f.swap(3, 5);
    } else if src >= 6 && dest == 6 {
        for i in 0..2 {
            f[i + 4] = ((f[i + 4] + f[i + 6]) * std::f32::consts::FRAC_1_SQRT_2).clamp(-1., 1.);
        }
    } else if dest < src {
        for i in 0..2 {
            if src >= 6 {
                f[i] += f[2] * std::f32::consts::FRAC_1_SQRT_2;
                f[4 + i] += f[6 + i];
                if dest < 4 {
                    f[i] += f[4 + i] * std::f32::consts::FRAC_1_SQRT_2;
                }
            } else if src == 4 {
                f[i] += f[2 + i] * std::f32::consts::FRAC_1_SQRT_2;
            }
            f[i] = f[i].clamp(-1., 1.);
        }
        if dest == 4 {
            f[2] = f[4].clamp(-1., 1.);
            f[3] = f[5].clamp(-1., 1.);
        }
        if dest == 1 {
            f[0] = (f[0] + f[1]) * 0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amm_runtime::spatial::Layout;
    fn stereo(rate: u32) -> Settings {
        Settings {
            layout: Layout::Stereo,
            rate,
            format: cpal::SampleFormat::F32,
        }
    }

    #[test]
    fn clocks_share_one_mix_and_promotion_does_not_restart_it() {
        let mut cursor = 0_u32;
        let mix = Mix::new(stereo(48000), move |block| {
            for frame in block.chunks_exact_mut(2) {
                cursor += 1;
                frame.copy_from_slice(&[cursor as f32, -(cursor as f32)]);
            }
        });
        mix.promote(1, true);
        let mut primary = Reader::default();
        let mut extra = Reader::default();
        let mut a = [0_f32; 1152];
        let mut b = a;
        for packet in 0..100 {
            primary.read(&mix, 1, stereo(48000), &mut a);
            extra.read(&mix, 2, stereo(48000), &mut b);
            if packet > 1 {
                assert_eq!(a[0], b[0]);
                assert_eq!(b[1], -b[0]);
            }
        }
        assert_eq!(mix.end.load(Relaxed), 57600 + mix.reserve());
        mix.promote(2, false);
        extra.read(&mix, 2, stereo(48000), &mut b);
        assert_eq!(b[0], 57601.);
    }
    #[test]
    fn different_rates_and_slow_reader_use_bounded_history() {
        let mix = Mix::new(stereo(48000), |block| block.fill(0.5));
        mix.promote(1, true);
        let mut primary = Reader::default();
        let mut extra = Reader::default();
        let mut a = [0_f32; 960];
        let mut b = [0_i16; 441];
        for packet in 0..200 {
            primary.read(&mix, 1, stereo(48000), &mut a);
            if !(10..100).contains(&packet) {
                extra.read(
                    &mix,
                    2,
                    Settings {
                        layout: Layout::Mono,
                        ..stereo(44100)
                    },
                    &mut b,
                );
                if packet > 2 {
                    assert!(b.iter().all(|&v| v == 16384));
                }
            }
        }
        assert_eq!(mix.end.load(Relaxed), 96000 + mix.reserve());
        assert!((96000. - extra.at.unwrap()).abs() < 1500.);
    }

    #[test]
    fn early_callback_does_not_silence_the_second_output() {
        let mix = Mix::new(stereo(48000), |pcm| pcm.fill(0.25));
        mix.promote(1, true);
        let mut primary = Reader::default();
        let mut extra = Reader::default();
        let mut data = [0_f32; 480];
        let mut read = |id: usize| {
            let reader = if id == 1 { &mut primary } else { &mut extra };
            reader.read(&mix, id, stereo(48000), &mut data);
            data.iter().all(|&v| v == 0.25)
        };
        for _ in 0..8 {
            read(1);
            read(2);
        }
        // 5ms 단위의 보조 콜백 두 번이 기준 장치보다 먼저 도착한 경우.
        assert!(read(2));
        assert!(read(2));
        assert!(read(1));
        assert!(read(1));
        assert!(read(2));
    }

    #[test]
    fn downmix_preserves_center_and_rear() {
        let mut a = [0., 0., 0.5, 1., 0.1, 0., 0., 0.2];
        map_channels(&mut a, 8, 2);
        assert!((a[0] - 0.6 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!((a[1] - 0.7 * std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    }
}
