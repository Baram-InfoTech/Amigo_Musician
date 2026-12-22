//! 장치의 샘플 클록으로 클릭을 생성한다. 프로젝트의 시간 단위는 4분음표 한 개다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Meter {
    TwoFour,
    ThreeFour,
    #[default]
    FourFour,
    SixEight,
}

impl Meter {
    pub const ALL: [Self; 4] = [
        Self::TwoFour,
        Self::ThreeFour,
        Self::FourFour,
        Self::SixEight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::TwoFour => "2/4",
            Self::ThreeFour => "3/4",
            Self::FourFour => "4/4",
            Self::SixEight => "6/8",
        }
    }

    pub fn pulse_beats(self) -> f64 {
        if self == Self::SixEight { 1.5 } else { 1. }
    }

    pub fn pulses_per_bar(self) -> u8 {
        match self {
            Self::TwoFour | Self::SixEight => 2,
            Self::ThreeFour => 3,
            Self::FourFour => 4,
        }
    }
}

pub(crate) struct Metronome {
    meter: Option<Meter>,
    rate: f64,
    step: f64,
    until_pulse: f64,
    next_pulse: u8,
    click: usize,
    accent: bool,
    sounds: [Vec<f32>; 2],
}

impl Metronome {
    pub fn new(rate: u32) -> Self {
        let rate = f64::from(rate.max(1));
        // 짧은 나무 블록 소리. 첫 박은 높은 음으로 구분하고 사운드 장치에서 파형을 재사용한다.
        let sounds = [990., 1480.].map(|hz| {
            let len = (rate * 0.024).ceil() as usize;
            (0..len)
                .map(|i| {
                    let t = i as f64 / rate;
                    let attack = (t / 0.001).min(1.);
                    let envelope = attack * (1. - i as f64 / len as f64).powi(4);
                    (0.28 * envelope * (std::f64::consts::TAU * hz * t).sin()) as f32
                })
                .collect()
        });
        Self {
            meter: None,
            rate,
            step: 2. / rate,
            until_pulse: 0.,
            next_pulse: 0,
            click: usize::MAX,
            accent: false,
            sounds,
        }
    }

    pub fn set_tempo(&mut self, bpm: f64) {
        self.step = bpm / (60. * self.rate);
    }

    pub fn configure(&mut self, meter: Option<Meter>, beat: f64) {
        self.meter = meter;
        self.align(beat);
    }

    pub fn align(&mut self, beat: f64) {
        let Some(meter) = self.meter else { return };
        let phase = beat / meter.pulse_beats();
        let next = (phase - 1e-9).ceil().max(0.);
        self.next_pulse = (next % f64::from(meter.pulses_per_bar())) as u8;
        self.until_pulse = ((next - phase) * meter.pulse_beats()).max(0.);
        self.click = usize::MAX;
    }

    /// 직전 클릭의 번호(1부터 시작)와 남은 박의 비율. 정렬 직후에는 첫 클릭을 기다린다.
    pub fn pulse(&self) -> Option<(u8, f32)> {
        let meter = self.meter?;
        if self.click == usize::MAX {
            return None;
        }
        let beat = if self.next_pulse == 0 {
            meter.pulses_per_bar()
        } else {
            self.next_pulse
        };
        Some((
            beat,
            (self.until_pulse / meter.pulse_beats()).clamp(0., 1.) as f32,
        ))
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let Some(meter) = self.meter else { return 0. };
        if self.until_pulse <= self.step * 1e-6 {
            self.accent = self.next_pulse == 0;
            self.click = 0;
            self.next_pulse = (self.next_pulse + 1) % meter.pulses_per_bar();
            self.until_pulse += meter.pulse_beats();
        }
        self.until_pulse -= self.step;
        let wave = &self.sounds[usize::from(self.accent)];
        if let Some(value) = wave.get(self.click) {
            self.click += 1;
            *value
        } else {
            0.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        mixer::{Mixer, Sound},
        project::Project,
        transport::Transport,
    };
    use std::{collections::HashSet, sync::mpsc};

    // 8 kHz에서 실제 믹서의 왼쪽 PCM을 모은다. 클릭은 사인파의 첫 영점 다음 샘플에서 검출된다.
    fn render(mixer: &mut Mixer, frames: usize, pcm: &mut Vec<f32>) {
        let mut left = frames;
        for size in [71, 256, 143].into_iter().cycle() {
            let count = left.min(size);
            mixer.render(count, |_, frame| pcm.push(frame[0]));
            left -= count;
            if left == 0 {
                break;
            }
        }
    }
    #[test]
    fn pulse_follows_clicks_across_bars_and_realigns() {
        for meter in Meter::ALL {
            let mut m = Metronome::new(8000);
            m.configure(Some(meter), 0.);
            assert_eq!(m.pulse(), None);
            for i in 0..=meter.pulses_per_bar() {
                m.next_sample();
                let (beat, remaining) = m.pulse().unwrap();
                assert_eq!(beat, 1 + i % meter.pulses_per_bar());
                assert_eq!(beat == 1, m.accent);
                assert!(remaining > 0.99);
                for _ in 1..(4000. * meter.pulse_beats()) as usize {
                    m.next_sample();
                }
                assert!(m.pulse().unwrap().1 < 0.001);
            }
            m.align(0.);
            assert_eq!(m.pulse(), None);
            m.next_sample();
            assert_eq!(m.pulse().unwrap().0, 1);
            m.configure(None, 0.);
            assert_eq!(m.pulse(), None);
        }
    }

    fn onsets(pcm: &[f32]) -> Vec<usize> {
        let mut beats = Vec::new();
        for (i, _) in pcm.iter().enumerate().filter(|(_, x)| x.abs() > 1e-5) {
            if beats.last().is_none_or(|last| i - last > 200) {
                beats.push(i);
            }
        }
        beats
    }

    #[test]
    fn idle_click_keeps_phase_when_arming_and_stopping_and_restarts_on_first_key() {
        let mut mixer = Mixer::new(8000, 2);
        let mut project = Project::studio();
        project.bpm = 120.;
        let (tx, rx) = mpsc::channel();
        let mut transport = Transport::default();
        let mut pcm = Vec::new();
        mixer.apply([Sound::Metronome(Some(Meter::FourFour), 0.)]);
        render(&mut mixer, 1500, &mut pcm);
        transport.start(&project, true, HashSet::from([0]), &tx);
        mixer.apply(rx.try_iter());
        transport.advance(&project, 30., &tx);
        assert!(!transport.down(9, 1, 65, 0.8));
        assert_eq!(transport.beat, 0.);
        render(&mut mixer, 4100, &mut pcm);
        assert!(transport.down(10, 0, 60, 0.8));
        mixer.apply([Sound::AlignMetronome(0., vec![])]);
        render(&mut mixer, 2100, &mut pcm);
        transport.stop(&mut project, &tx);
        mixer.apply(rx.try_iter());
        render(&mut mixer, 2500, &mut pcm);
        assert_eq!(onsets(&pcm), [1, 4001, 5601, 9601]);
        mixer.apply([Sound::Metronome(None, 0.)]);
        let mut silent = Vec::new();
        render(&mut mixer, 5000, &mut silent);
        assert!(silent.iter().all(|&s| s == 0.));
    }

    #[test]
    fn compound_meter_accents_and_tempo_changes_use_sample_time() {
        let mut mixer = Mixer::new(8000, 2);
        let mut pcm = Vec::new();
        mixer.apply([
            Sound::Tempo(120.),
            Sound::Metronome(Some(Meter::SixEight), 0.),
        ]);
        render(&mut mixer, 13500, &mut pcm);
        assert_eq!(onsets(&pcm), [1, 6001, 12001]);
        assert_eq!(pcm[..100], pcm[12000..12100]);
        assert_ne!(pcm[..100], pcm[6000..6100]);
        mixer.apply([Sound::Tempo(60.)]);
        render(&mut mixer, 9500, &mut pcm);
        assert_eq!(onsets(&pcm), [1, 6001, 12001, 22501]);
        mixer.apply([Sound::MasterVolume(0)]);
        let mut muted = Vec::new();
        render(&mut mixer, 13000, &mut muted);
        assert!(muted[80..].iter().all(|&s| s == 0.));
    }
}
