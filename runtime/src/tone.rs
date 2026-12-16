//! Optional sample-voice articulation shared by AMI and AMM.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModSource {
    Wheel,
    Brightness,
    Dynamics,
    Expression,
    Pressure,
    Velocity,
}
impl ModSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wheel => "휠",
            Self::Brightness => "밝기",
            Self::Dynamics => "강약",
            Self::Expression => "표현 음량",
            Self::Pressure => "채널 압력",
            Self::Velocity => "노트 세기",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tone {
    pub delay: f32,
    pub hold: f32,
    pub decay: f32,
    pub sustain: f32,
    /// Zero bypasses the filter.
    pub cutoff_hz: f32,
    pub q: f32,
    /// Initial filter offset (octaves), falling linearly to zero.
    pub sweep_octaves: f32,
    pub sweep_seconds: f32,
    /// Cutoff range in octaves for CC74, around its neutral midpoint.
    pub brightness_octaves: f32,
    pub brightness_source: ModSource,
    pub vibrato_source: ModSource,
    pub vibrato_hz: f32,
    /// Peak vibrato at full modulation wheel, in cents.
    pub vibrato_cents: f32,
}
// 기존 AMI와 SoundFont 변환에 쓰던 소수점 네 자리의 Q를 그대로 유지한다.
pub const DEFAULT_FILTER_Q: f32 = 7071. / 10000.;

impl Default for Tone {
    fn default() -> Self {
        Self {
            delay: 0.,
            hold: 0.,
            decay: 0.,
            sustain: 1.,
            cutoff_hz: 0.,
            q: DEFAULT_FILTER_Q,
            sweep_octaves: 0.,
            sweep_seconds: 0.,
            brightness_octaves: 1.,
            brightness_source: ModSource::Brightness,
            vibrato_source: ModSource::Wheel,
            vibrato_hz: 5.,
            vibrato_cents: 0.,
        }
    }
}
impl Tone {
    pub fn valid(&self) -> bool {
        [self.delay, self.hold, self.decay, self.sweep_seconds]
            .into_iter()
            .all(|x| (0.0..=60.).contains(&x))
            && (0.0..=1.).contains(&self.sustain)
            && (self.cutoff_hz == 0. || (20.0..=24000.).contains(&self.cutoff_hz))
            && (0.1..=12.).contains(&self.q)
            && (-8.0..=8.).contains(&self.sweep_octaves)
            && (0.0..=8.).contains(&self.brightness_octaves)
            && (0.0..=20.).contains(&self.vibrato_hz)
            && (0.0..=200.).contains(&self.vibrato_cents)
    }
    pub fn amplitude(&self, time: f32, attack: f32) -> f32 {
        let t = time - self.delay;
        if t < 0. {
            return 0.;
        }
        if t < attack {
            return t / attack;
        }
        let decay_time = t - attack - self.hold;
        if decay_time < 0. {
            return 1.;
        }
        if self.decay == 0. {
            return self.sustain;
        }
        1. + (self.sustain - 1.) * (decay_time / self.decay).min(1.)
    }
}

/// Topology-preserving state-variable low pass; independent stereo integrators.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct LowPass {
    state: [[f32; 2]; 2],
    a1: f32,
    a2: f32,
    a3: f32,
}
impl LowPass {
    pub fn tune(&mut self, hz: f32, q: f32, rate: f32) {
        let g = (std::f32::consts::PI * (hz / rate).clamp(0.0001, 0.45)).tan();
        self.a1 = 1. / (1. + g * (g + 1. / q));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }
    pub fn process(&mut self, mut signal: [f32; 2]) -> [f32; 2] {
        for (x, [s1, s2]) in signal.iter_mut().zip(&mut self.state) {
            let v3 = *x - *s2;
            let v1 = self.a1 * *s1 + self.a2 * v3;
            let v2 = *s2 + self.a2 * *s1 + self.a3 * v3;
            *s1 = 2. * v1 - *s1;
            *s2 = 2. * v2 - *s2;
            *x = v2;
        }
        signal
    }
}

/// SoundFont source operators keep their original polarity, direction and curve bits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SfRoute {
    pub source: u16,
    pub destination: u16,
    pub amount: i16,
    pub secondary: u16,
    pub transform: u16,
}
impl SfRoute {
    pub fn same_path(&self, other: &Self) -> bool {
        (
            self.source,
            self.destination,
            self.secondary,
            self.transform,
        ) == (
            other.source,
            other.destination,
            other.secondary,
            other.transform,
        )
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SoundFontVoice {
    pub chorus: u16,
    pub reverb: u16,
    pub exclusive_class: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub generators: Vec<(u16, i16)>,
    pub routes: Vec<SfRoute>,
}

/// 악기마다 저장하는 매크로. 지정한 입력 하나로 포화, 음색, 폭의 혼합량을 함께 조절한다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroFx {
    pub drive: f32,
    pub warmth: f32,
    pub width: f32,
    pub mix: f32,
    pub source: ModSource,
    pub depth: f32,
    pub curve: crate::spatial::Easing,
}
impl Default for MacroFx {
    fn default() -> Self {
        Self {
            drive: 0.25,
            warmth: 0.25,
            width: 1.,
            mix: 0.5,
            source: ModSource::Wheel,
            depth: 0.,
            curve: Default::default(),
        }
    }
}
impl MacroFx {
    pub fn valid(self) -> bool {
        [self.drive, self.warmth, self.mix]
            .iter()
            .all(|v| (0.0..=1.).contains(v))
            && (0.0..=2.).contains(&self.width)
            && (-1.0..=1.).contains(&self.depth)
    }
    pub(crate) fn process(
        self,
        x: [f32; 2],
        low: &mut [f32; 2],
        alpha: f32,
        input: f32,
    ) -> [f32; 2] {
        let t = if input >= 1. {
            1.
        } else {
            self.curve.amount(input.clamp(0., 1.))
        };
        let mix = (self.mix + t * self.depth).clamp(0., 1.);
        let side = (x[0] - x[1]) * 0.5 * (self.width - 1.);
        let d = self.drive * 5.;
        std::array::from_fn(|i| {
            let y = x[i] + if i == 0 { side } else { -side };
            let y = y * (1. + d) / (1. + d * y.abs());
            low[i] += alpha * (y - low[i]);
            x[i] + mix * (y + self.warmth * (low[i] - y) - x[i])
        })
    }
}
#[test]
fn macro_modulation_respects_bypass_curve_and_stereo() {
    let m = MacroFx {
        drive: 0.,
        warmth: 0.,
        width: 0.,
        mix: 0.,
        depth: 1.,
        curve: crate::spatial::Easing::EaseIn,
        ..Default::default()
    };
    let eval = |t| m.process([1., -1.], &mut [0.; 2], 0.1, t);
    assert_eq!(eval(0.), [1., -1.]);
    assert_eq!(eval(0.5), [0.75, -0.75]);
    assert_eq!(eval(1.), [0., 0.]);
    assert!(
        !MacroFx {
            depth: f32::NAN,
            ..m
        }
        .valid()
    );
}
