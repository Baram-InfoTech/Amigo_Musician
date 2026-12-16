//! Editable tracker articulation. Time is measured in 1/24-quarter-note ticks.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndAction {
    #[default]
    Cut,
    Continue,
    Off,
    Fade,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct SampleLoops {
    pub normal_ping_pong: bool,
    pub sustain: Option<[usize; 2]>,
    pub sustain_ping_pong: bool,
}

impl SampleLoops {
    pub fn sustain_range(self, start: usize, end: usize) -> Option<[usize; 2]> {
        let [a, b] = self.sustain?;
        let range = [a.max(start), b.min(end)];
        (range[0] < range[1]).then_some(range)
    }
}

/// Earlier ModPlug files run pitch effects in an integer period register.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum PeriodMode {
    Linear,
    Amiga,
}
impl PeriodMode {
    pub fn period(self, rate: u32, semitones: i16) -> u32 {
        const OCTAVE: [u32; 12] = [
            1712, 1616, 1524, 1440, 1356, 1280, 1208, 1140, 1076, 1016, 960, 907,
        ];
        let divisor = match self {
            Self::Linear => 1.,
            Self::Amiga => f64::from(rate) / 8363.,
        };
        (f64::from(OCTAVE[semitones.rem_euclid(12) as usize])
            * 2f64.powi(-i32::from(semitones.div_euclid(12)))
            / divisor)
            .floor()
            .max(1.) as u32
    }
    pub fn frequency(self, rate: u32, period: u32) -> f64 {
        let base = match self {
            Self::Linear => rate,
            Self::Amiga => 8363,
        };
        ((u64::from(base) * 1712 * 16) / u64::from(period.max(1))).max(1) as f64 / 16.
    }
    pub fn slide(self, from: u32, to: u32, amount: u8) -> u32 {
        if from == to || amount == 0 {
            return from;
        }
        let step = match self {
            Self::Amiga => u32::from(amount) * 4,
            Self::Linear => {
                let exponent = f64::from(amount) / 192. * if to > from { 1. } else { -1. };
                let multiplier = (65536. * exponent.exp2()).round() as u64;
                let shifted = ((u64::from(from) * multiplier + 32768) >> 16) as u32;
                shifted.abs_diff(from).max(1)
            }
        };
        if to > from {
            from.saturating_add(step).min(to)
        } else {
            from.saturating_sub(step).max(to)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Duplicate {
    Note,
    Sample,
    Instrument,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Envelope {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carry: bool,
    /// Signed IT units, from -32 through +32.
    pub points: Vec<(u32, f32)>,
    pub sustain: Option<[u32; 2]>,
    pub repeat: Option<[u32; 2]>,
}
impl Envelope {
    fn valid(&self) -> bool {
        !self.points.is_empty()
            && self.points.windows(2).all(|w| w[0].0 <= w[1].0)
            && self.points.iter().all(|p| (-32.0..=32.0).contains(&p.1))
            && [self.sustain, self.repeat]
                .into_iter()
                .flatten()
                .all(|[a, b]| a <= b && b <= self.points.last().unwrap().0)
    }
    fn value(&self, tick: u32) -> f32 {
        let i = self.points.partition_point(|p| p.0 <= tick);
        match (i.checked_sub(1).map(|n| self.points[n]), self.points.get(i)) {
            (Some((a, x)), Some(&(b, y))) => x + (y - x) * (tick - a) as f32 / (b - a) as f32,
            (Some((_, x)), _) | (_, Some(&(_, x))) => x,
            _ => 0.,
        }
    }
    fn next(&self, tick: u32, released: bool) -> u32 {
        let next = tick.saturating_add(1);
        let range = self.sustain.filter(|_| !released).or(self.repeat);
        range.filter(|r| next > r[1]).map_or(next, |r| r[0])
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Instrument {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_mode: Option<PeriodMode>,
    pub next_note: EndAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplicate: Option<(Duplicate, EndAction)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan_env: Option<Envelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_env: Option<Envelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter_env: Option<Envelope>,
    /// Initial IT cutoff and resonance registers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<[u8; 2]>,
    pub fade_per_tick: f32,
    pub volume: Vec<(u32, f32)>,
    pub sustain: Option<[u32; 2]>,
    pub repeat: Option<[u32; 2]>,
}
impl Instrument {
    pub fn valid(&self) -> bool {
        [&self.pan_env, &self.pitch_env, &self.filter_env]
            .into_iter()
            .flatten()
            .all(Envelope::valid)
            && self.filter.is_none_or(|r| r.iter().all(|&n| n < 128))
            && self.duplicate.is_none_or(|(_, a)| a != EndAction::Continue)
            && (0.0..=1.).contains(&self.fade_per_tick)
            && self.volume.iter().all(|(_, v)| (0.0..=1.).contains(v))
            && self.volume.windows(2).all(|p| p[0].0 <= p[1].0)
            && [self.sustain, self.repeat]
                .into_iter()
                .flatten()
                .all(|[a, b]| a <= b && self.volume.last().is_some_and(|p| b <= p.0))
    }
    fn level(&self, tick: u32) -> f32 {
        let idx = self.volume.partition_point(|p| p.0 <= tick);
        match (
            idx.checked_sub(1).map(|i| self.volume[i]),
            self.volume.get(idx),
        ) {
            (Some((a, x)), Some(&(b, y))) => x + (y - x) * (tick - a) as f32 / (b - a) as f32,
            (Some((_, v)), _) | (_, Some(&(_, v))) => v,
            _ => 1.,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Articulation {
    pub offset: usize,
    /// None delegates the note end to the instrument's new-note action.
    pub end: Option<EndAction>,
    /// (tick since attack, semitones relative to the edited attack pitch).
    pub pitch: Vec<(u32, f32)>,
    /// Stepped vibrato displacement in semitones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vibrato: Vec<(u32, f32)>,
    /// Sample restarts, measured in ticks since attack.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retrigger: Vec<u32>,
    /// IT S70..S72 applied to lingering voices after their pattern note ends.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tail: Vec<(u32, EndAction)>,
}
impl Articulation {
    pub fn valid(&self) -> bool {
        self.tail.windows(2).all(|p| p[0].0 < p[1].0)
            && self
                .tail
                .iter()
                .all(|(tick, action)| *tick > 0 && *action != EndAction::Continue)
            && self.retrigger.windows(2).all(|p| p[0] < p[1])
            && self.retrigger.first() != Some(&0)
            && self.vibrato.windows(2).all(|p| p[0].0 < p[1].0)
            && self.vibrato.iter().all(|p| (-128.0..=128.).contains(&p.1))
            && self.pitch.windows(2).all(|p| p[0].0 < p[1].0)
            && self.pitch.iter().all(|(_, v)| (-128.0..=128.).contains(v))
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Voice {
    pub instrument: Instrument,
    pub note: Articulation,
    pub detached: bool,
    pub(crate) released: bool,
    fading: bool,
    fade: f32,
    phase: f64,
    tick: u32,
    env: u32,
    level: f32,
    curve: usize,
    pub cents: f32,
    pub pan: f32,
    pub filter_value: f32,
    env_ticks: [u32; 3],
    pub restart: bool,
    trigger_index: usize,
    tail_index: usize,
    pitch: f32,
    vibrato: f32,
    vibrato_index: usize,
}
impl Voice {
    pub fn new(instrument: Instrument) -> Self {
        let level = instrument.level(0);
        let initial = |env: &Option<Envelope>| env.as_ref().map_or(0., |e| e.value(0));
        let pan = initial(&instrument.pan_env) / 32.;
        let cents = initial(&instrument.pitch_env) * 50.;
        let filter_value = initial(&instrument.filter_env);
        Self {
            instrument,
            note: Articulation {
                end: Some(EndAction::Off),
                ..Default::default()
            },
            detached: false,
            released: false,
            fading: false,
            fade: 1.,
            phase: 0.,
            tick: 0,
            env: 0,
            level,
            curve: 0,
            cents,
            pan,
            filter_value,
            env_ticks: [0; 3],
            restart: false,
            trigger_index: 0,
            tail_index: 0,
            pitch: 0.,
            vibrato: 0.,
            vibrato_index: 0,
        }
    }
    pub fn inherit_envelopes(&mut self, previous: &Self) {
        for (i, env) in [
            &self.instrument.pan_env,
            &self.instrument.pitch_env,
            &self.instrument.filter_env,
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(env) = env
                && env.carry
            {
                self.env_ticks[i] = previous.env_ticks[i];
                let value = env.value(self.env_ticks[i]);
                match i {
                    0 => self.pan = value / 32.,
                    1 => self.cents = value * 50.,
                    _ => self.filter_value = value,
                }
            }
        }
    }
    pub fn end(&mut self) {
        if self.detached {
            return;
        }
        self.detached = true;
        self.apply_end(self.note.end.unwrap_or(self.instrument.next_note));
    }
    pub fn apply_end(&mut self, action: EndAction) {
        match action {
            EndAction::Cut => self.fade = 0.,
            EndAction::Off => {
                self.released = true;
                self.fading = self.instrument.volume.is_empty() || self.instrument.repeat.is_some();
            }
            EndAction::Fade => self.fading = true,
            EndAction::Continue => {}
        }
    }
    pub fn frames_before_tick(&self, step: f64) -> usize {
        (((1. - self.phase) / step).ceil() as usize).saturating_sub(1)
    }
    pub fn advance(&mut self, step: f64) -> Option<f32> {
        if self.fade <= 0. {
            return None;
        }
        let level = self.level * self.fade;
        self.phase += step;
        if self.phase >= 1. {
            self.phase -= 1.;
            self.tick = self.tick.saturating_add(1);
            self.env = self.env.saturating_add(1);
            let loop_range = if self.released {
                None
            } else {
                self.instrument.sustain
            }
            .or(self.instrument.repeat);
            if let Some([a, b]) = loop_range
                && self.env > b
            {
                self.env = a;
            }
            self.level = self.instrument.level(self.env);
            if let Some(&(last, value)) = self.instrument.volume.last()
                && self.env >= last
                && loop_range.is_none()
            {
                if value == 0. {
                    self.fade = 0.;
                }
                if self.released {
                    self.fading = true;
                }
            }
            if self.fading {
                self.fade -= self.instrument.fade_per_tick;
            }
            while let Some(&(tick, pitch)) = self.note.pitch.get(self.curve) {
                if tick > self.tick {
                    break;
                }
                self.pitch = pitch;
                self.curve += 1;
            }
            if let Some(&(at, action)) = self.note.tail.get(self.tail_index)
                && at == self.tick
            {
                self.apply_end(action);
                self.tail_index += 1;
            }
            self.restart = self.note.retrigger.get(self.trigger_index) == Some(&self.tick);
            self.trigger_index += usize::from(self.restart);
            while let Some(&(at, v)) = self.note.vibrato.get(self.vibrato_index) {
                if at > self.tick {
                    break;
                }
                self.vibrato = v;
                self.vibrato_index += 1;
            }
            let mut values = [0.; 3];
            for (i, e) in [
                &self.instrument.pan_env,
                &self.instrument.pitch_env,
                &self.instrument.filter_env,
            ]
            .into_iter()
            .enumerate()
            {
                if let Some(e) = e {
                    self.env_ticks[i] = e.next(self.env_ticks[i], self.released);
                    values[i] = e.value(self.env_ticks[i]);
                }
            }
            self.pan = values[0] / 32.;
            self.cents = 100. * (self.pitch + self.vibrato) + 50. * values[1];
            self.filter_value = values[2];
        }
        Some(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_envelopes_sustain_carry_and_release_independently() {
        let env = Envelope {
            points: vec![(0, -32.), (2, 32.), (3, 0.)],
            sustain: Some([2, 2]),
            repeat: None,
            carry: true,
        };
        let inst = Instrument {
            pan_env: Some(env.clone()),
            pitch_env: Some(Envelope {
                carry: false,
                ..env.clone()
            }),
            filter_env: Some(env),
            ..Default::default()
        };
        assert!(inst.valid());
        let mut voice = Voice::new(inst.clone());
        assert_eq!((voice.pan, voice.cents), (-1., -1600.));
        for _ in 0..5 {
            voice.advance(1.);
        }
        assert_eq!(
            (voice.pan, voice.cents, voice.filter_value),
            (1., 1600., 32.)
        );
        let mut next = Voice::new(inst);
        next.inherit_envelopes(&voice);
        assert_eq!((next.pan, next.cents, next.filter_value), (1., -1600., 32.));
        voice.end();
        voice.advance(1.);
        assert_eq!((voice.pan, voice.cents, voice.filter_value), (0., 0., 0.));
    }

    #[test]
    fn fully_open_filter_keeps_the_last_active_coefficients() {
        let mut filter = Filter::default();
        assert_eq!(filter.process([1.; 2], [127, 0], 32., 48000.), [1.; 2]);
        let attenuated = filter.process([1.; 2], [127, 0], 0., 48000.);
        assert!(attenuated[0] > 0. && attenuated[0] < 0.5);
        let coefficients = filter.coefficients;
        filter.process([0.; 2], [127, 0], 32., 48000.);
        assert_eq!(filter.coefficients, coefficients);
    }

    #[test]
    fn sustain_releases_into_tail_while_fade_and_continue_keep_independent_state() {
        let inst = Instrument {
            volume: vec![(0, 1.), (2, 0.5), (4, 0.)],
            sustain: Some([2, 2]),
            fade_per_tick: 0.25,
            ..Default::default()
        };
        let mut held = Voice::new(inst.clone());
        for expected in [1., 0.75, 0.5, 0.5] {
            assert_eq!(held.advance(1.), Some(expected));
        }
        held.end();
        assert_eq!(held.advance(1.), Some(0.5));
        assert_eq!(held.advance(1.), Some(0.25));
        assert_eq!(held.advance(1.), None);

        for action in [EndAction::Continue, EndAction::Fade, EndAction::Cut] {
            let mut voice = Voice::new(Instrument {
                next_note: action,
                fade_per_tick: 0.25,
                ..Default::default()
            });
            voice.note.end = None;
            voice.end();
            for tick in 0..5 {
                let expected = match action {
                    EndAction::Continue => Some(1.),
                    EndAction::Fade if tick < 4 => Some(1. - tick as f32 * 0.25),
                    _ => None,
                };
                assert_eq!(voice.advance(1.), expected);
            }
        }
    }
}

/// IT two-pole resonant low pass. Registers only change on tracker ticks.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Filter {
    previous: Option<f32>,
    coefficients: [f32; 3],
    history: [[f32; 2]; 2],
}
impl Filter {
    pub fn process(
        &mut self,
        mut input: [f32; 2],
        [cut, res]: [u8; 2],
        env: f32,
        rate: f32,
    ) -> [f32; 2] {
        let cutoff = f32::from(cut) * (1. + env / 32.);
        let full_open = cutoff >= 254. && res == 0;
        if full_open && self.previous.is_none() {
            return input;
        }
        if !full_open && self.previous != Some(cutoff) {
            let freq = (110. * (0.25 + cutoff / 48.).exp2())
                .clamp(120., 20000.)
                .min(rate / 2.);
            let r = rate / (std::f32::consts::TAU * freq);
            let damping = 10f32.powf(-f32::from(res) * 24. / 2560.);
            let d = damping * (r + 1.) - 1.;
            let e = r * r;
            let g = 1. / (1. + d + e);
            self.coefficients = [g, (d + 2. * e) * g, -e * g];
            self.previous = Some(cutoff);
        }
        let [a, b, c] = self.coefficients;
        for (x, h) in input.iter_mut().zip(&mut self.history) {
            *x = a * *x + b * h[0] + c * h[1];
            *h = [*x, h[0]];
        }
        input
    }
}
