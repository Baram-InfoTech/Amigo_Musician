use amm_runtime::monitor::Spectrum;
pub type Signal = amm_runtime::monitor::Signal<N>;
#[cfg(test)]
use std::f32::consts::TAU;

pub const N: usize = 1024;
pub const BANDS: usize = 36;
pub const TRACE: usize = 256;

/// 상승 영점에 맞춰 파형의 흔들림을 줄이고 각 구간에서 절댓값이 가장 큰 샘플을 남긴다.
pub fn waveform(pcm: &[f32; N]) -> [f32; TRACE] {
    let start = pcm[..N / 4]
        .windows(2)
        .position(|p| p[0] <= 0. && p[1] > 0.)
        .unwrap_or(0);
    std::array::from_fn(|i| {
        let group = &pcm[start + 3 * i..start + 3 * i + 3];
        group
            .iter()
            .copied()
            .fold(0_f32, |a, b| if a.abs() > b.abs() { a } else { b })
            .clamp(-1., 1.)
    })
}

pub struct SpectrumDisplay {
    pub levels: [f32; BANDS],
    pub peaks: [f32; BANDS],
    fft: Spectrum<N>,
    scale: BandScale,
    hold: [f32; BANDS],
    last: Option<std::time::Instant>,
}
impl Default for SpectrumDisplay {
    fn default() -> Self {
        Self {
            levels: [0.; BANDS],
            peaks: [0.; BANDS],
            fft: Spectrum::hann(false),
            scale: Default::default(),
            hold: [0.; BANDS],
            last: None,
        }
    }
}
impl SpectrumDisplay {
    pub fn update(&mut self, pcm: &[f32; N], rate: u32) {
        let now = std::time::Instant::now();
        let dt = self
            .last
            .replace(now)
            .map_or(0., |last| (now - last).as_secs_f32());
        let bands = self.scale.project(self.fft.magnitudes(pcm), rate);
        self.advance(bands, dt);
    }
    fn advance(&mut self, bands: [f32; BANDS], dt: f32) {
        for (i, value) in bands.into_iter().enumerate() {
            self.levels[i] = value.max(self.levels[i] - 1.7 * dt);
            if value >= self.peaks[i] {
                self.peaks[i] = value;
                self.hold[i] = 0.18;
            } else {
                let decay = (dt - self.hold[i]).max(0.);
                self.hold[i] = (self.hold[i] - dt).max(0.);
                self.peaks[i] = (self.peaks[i] - 0.70 * decay).max(self.levels[i]);
            }
        }
    }
}

// 같은 출력 장치에서 그리는 동안 주파수별 막대 위치와 저음 보간 비율은 일정하다.
#[derive(Default)]
struct BandScale {
    rate: u32,
    bins: Vec<usize>,
    interpolate: Vec<(usize, usize, f32)>,
}
impl BandScale {
    fn configure(&mut self, rate: u32) {
        self.rate = rate;
        self.bins.clear();
        self.interpolate.clear();
        let high = (rate as f32 * 0.5).min(20000.);
        let bin_hz = rate as f32 / N as f32;
        for i in 1..=N / 2 {
            let hz = i as f32 * bin_hz;
            if hz > high {
                break;
            }
            let index = ((hz / 35.).ln() / (high / 35.).ln() * BANDS as f32) as usize;
            self.bins.push(index.min(BANDS - 1));
        }
        // FFT 눈금보다 좁은 저역 대역에서는 인접한 두 주파수의 크기를 보간한다.
        let edge = |n: f32| 35. * (high / 35.).powf(n / BANDS as f32) / bin_hz;
        for index in 0..BANDS {
            if edge(index as f32).ceil() >= edge((index + 1) as f32).ceil() {
                let f = edge(index as f32 + 0.5).clamp(0., N as f32 / 2. - 1.);
                self.interpolate.push((index, f as usize, f.fract()));
            }
        }
    }
    fn project(&mut self, data: &[f32], rate: u32) -> [f32; BANDS] {
        if rate == 0 {
            return [0.; BANDS];
        }
        if self.rate != rate {
            self.configure(rate);
        }
        let mut bands = [0.0f32; BANDS];
        for (&index, &value) in self.bins.iter().zip(&data[1..]) {
            bands[index] = bands[index].max(value);
        }
        for &(index, i, t) in &self.interpolate {
            bands[index] = data[i] + (data[i + 1] - data[i]) * t;
        }
        bands.map(|v| ((20. * v.max(0.0001).log10() + 72.) / 72.).clamp(0., 1.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caps_hold_then_fall_independently_of_frame_rate() {
        let mut display = SpectrumDisplay::default();
        display.advance([1.; BANDS], 0.);
        display.advance([0.; BANDS], 0.1);
        assert_eq!(display.peaks[0], 1.);
        assert!(display.levels[0] < display.peaks[0]);
        display.advance([0.; BANDS], 0.3);
        assert!((display.peaks[0] - (1. - 0.22 * 0.7)).abs() < 1e-5);
        display.advance([0.; BANDS], 2.);
        assert_eq!(display.peaks[0], 0.);
    }
    #[test]
    fn detects_a_tone_and_digital_silence() {
        let rate = 48000;
        let hz = rate as f32 * 32. / N as f32;
        let pcm = std::array::from_fn(|i| (TAU * 32. * i as f32 / N as f32).sin());
        let mut fft = Spectrum::<N>::hann(false);
        let mut scale = BandScale::default();
        let bands = scale.project(fft.magnitudes(&pcm), rate);
        let max = bands
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        let expected = ((hz / 35.).ln() / (20000f32 / 35.).ln() * BANDS as f32) as usize;
        assert_eq!(max.0, expected);
        assert!(*max.1 > 0.99);
        assert_eq!(scale.project(fft.magnitudes(&[0.; N]), rate), [0.; BANDS]);
    }
}

#[test]
#[ignore = "화면 분석 처리 시간 비교"]
fn spectrum_profile() {
    let mut display = SpectrumDisplay::default();
    let mut pcm = std::array::from_fn(|i| (0.3 * i as f32).sin());
    let mut times = [0.; 5];
    for t in &mut times {
        let now = std::time::Instant::now();
        for i in 0..2000 {
            pcm[i % N] *= -1.;
            display.update(std::hint::black_box(&pcm), 48000);
            std::hint::black_box(&display);
        }
        *t = now.elapsed().as_secs_f64() * 500.;
    }
    times.sort_by(f64::total_cmp);
    eprintln!("spectrum median {:.3} us/frame", times[2]);
}
