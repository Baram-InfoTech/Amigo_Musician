//! SoundFont control-rate modulation and the shared stereo effects returns.
use super::ChannelMix;
use crate::tone::SoundFontVoice;

fn curve(x: f32, kind: u16) -> f32 {
    let concave = |v: f32| (-40. / 96. * (1. - v).max(0.00001).log10()).min(1.);
    match kind {
        0 => x,
        1 => concave(x),
        2 => 1. - concave(1. - x),
        3 => f32::from(x >= 0.5),
        _ => 0.,
    }
}

fn source(op: u16, key: u8, velocity: f32, mix: &ChannelMix) -> f32 {
    if op == 0 {
        return 1.;
    }
    let index = usize::from(op & 127);
    let x = if op & 128 != 0 {
        match index {
            1 => mix.wheel,
            2 => mix.dynamics,
            7 => mix.volume,
            10 => mix.pan,
            11 => mix.expression,
            74 => mix.brightness,
            _ => f32::from(mix.cc[index]) / 127.,
        }
    } else {
        match index {
            2 => velocity,
            3 => f32::from(key) / 127.,
            10 => f32::from(mix.key_pressure[key as usize]) / 127.,
            13 => mix.pressure,
            14 => mix.bend,
            16 => mix.bend_range / 127.,
            _ => return 0.,
        }
    }
    .clamp(0., 1.);
    let negative = op & 256 != 0;
    let kind = op >> 10;
    if op & 512 != 0 {
        let bipolar = (x - 0.5) * 2.;
        let shaped = if kind == 3 {
            if x >= 0.5 { 1. } else { -1. }
        } else {
            bipolar.signum() * curve(bipolar.abs(), kind)
        };
        if negative { -shaped } else { shaped }
    } else {
        curve(if negative { 1. - x } else { x }, kind)
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Modulation {
    pub pitch: f32,
    pub cutoff: f32,
    pub resonance: f32,
    pub attenuation: f32,
    pub pan: f32,
    pub sends: [f32; 2],
    pub envelope: [f32; 8],
    pub scale_delta: f32,
    pub offsets: [i32; 4],
    pub moving: bool,
}
impl Modulation {
    pub fn evaluate(
        sf: &SoundFontVoice,
        key: u8,
        velocity: f32,
        mix: &ChannelMix,
        time: f32,
        released: Option<f32>,
    ) -> Self {
        let mut m = Self {
            sends: [sf.chorus as f32, sf.reverb as f32],
            ..Default::default()
        };
        let mut g = [0f32; 60];
        g[56] = 100.;
        for i in [21, 23, 25, 26, 27, 28, 30] {
            g[i] = -12000.;
        }
        for &(i, v) in &sf.generators {
            if let Some(slot) = g.get_mut(usize::from(i)) {
                *slot = f32::from(v);
            }
        }
        for r in &sf.routes {
            let product =
                source(r.source, key, velocity, mix) * source(r.secondary, key, velocity, mix);
            let product = product * f32::from(r.amount);
            let value = match r.transform {
                0 => product,
                2 => product.abs(),
                _ => continue,
            };
            if let Some(slot) = g.get_mut(usize::from(r.destination)) {
                *slot += value;
            }
        }
        let sec = |tc: f32| {
            if tc <= -32768. {
                0.
            } else {
                (tc.clamp(-16000., 8000.) / 1200.).exp2()
            }
        };
        let lfo = |delay: f32, hz: f32| {
            let t = time - sec(delay);
            if t < 0. {
                0.
            } else {
                let phase = (t * 8.176 * (hz / 1200_f32).exp2().clamp(0.001, 64.)).fract();
                1. - 4.
                    * (phase - 0.25)
                        .rem_euclid(1.)
                        .min(1. - (phase - 0.25).rem_euclid(1.))
            }
        };
        let mod_lfo = if g[5] != 0. || g[10] != 0. || g[13] != 0. {
            lfo(g[21], g[22])
        } else {
            0.
        };
        let vib = if g[6] != 0. { lfo(g[23], g[24]) } else { 0. };
        let envelope = if g[7] != 0. || g[11] != 0. {
            let elapsed = time - released.unwrap_or(0.) - sec(g[25]);
            let attack = sec(g[26]);
            let hold = sec(g[27] + g[31] * (60. - f32::from(key)));
            let decay = sec(g[28] + g[32] * (60. - f32::from(key)));
            let sustain = (1. - g[29] / 1000.).clamp(0., 1.);
            let env = if elapsed <= 0. {
                0.
            } else if elapsed < attack {
                elapsed / attack
            } else {
                1. - (1. - sustain) * ((elapsed - attack - hold) / decay.max(0.00001)).clamp(0., 1.)
            };
            env * (1. - released.unwrap_or(0.) / sec(g[30]).max(0.00001)).max(0.)
        } else {
            0.
        };
        m.pitch = g[51] * 100. + g[52] + g[59] + g[5] * mod_lfo + g[6] * vib + g[7] * envelope;
        m.scale_delta = g[56] - 100.;
        m.moving = [5, 6, 7, 10, 11, 13].iter().any(|&i| g[i] != 0.);
        m.offsets = [(0, 4), (2, 45), (3, 50), (1, 12)]
            .map(|(fine, coarse)| (g[fine] + 32768. * g[coarse]) as i32);
        m.pan = g[17];
        m.attenuation = g[48] - g[13] * mod_lfo;
        m.cutoff = g[8] + g[10] * mod_lfo + g[11] * envelope;
        m.resonance = g[9];
        m.sends[0] += g[15];
        m.sends[1] += g[16];
        m.envelope.copy_from_slice(&g[33..41]);
        m.sends = m.sends.map(|s| (s / 1000.).clamp(0., 1.));
        m
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Delay {
    data: Vec<f32>,
    head: usize,
}
impl Delay {
    fn new(n: usize) -> Self {
        Self {
            data: vec![0.; n.max(2)],
            head: 0,
        }
    }
    fn tap(&self, back: usize) -> f32 {
        self.data[(self.head + self.data.len() - back.min(self.data.len() - 1)) % self.data.len()]
    }
    fn push(&mut self, x: f32) {
        self.data[self.head] = x;
        self.head = (self.head + 1) % self.data.len();
    }
    fn clear(&mut self) {
        self.data.fill(0.);
        self.head = 0;
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Effects {
    chorus: Delay,
    combs: [Delay; 4],
    phase: f32,
    rate: f32,
    pub remaining: usize,
}
impl Effects {
    pub fn new(rate: u32) -> Self {
        let rate = rate as f32;
        Self {
            chorus: Delay::new((rate * 0.036) as usize + 2),
            combs: [0.0297, 0.0371, 0.0411, 0.0437].map(|t| Delay::new((t * rate) as usize)),
            phase: 0.,
            rate,
            remaining: 0,
        }
    }
    pub fn clear(&mut self) {
        self.chorus.clear();
        for d in &mut self.combs {
            d.clear();
        }
        self.remaining = 0;
        self.phase = 0.;
    }
    pub fn process(&mut self, chorus: f32, reverb: f32) -> [f32; 2] {
        if reverb.abs() > 1e-8 {
            self.remaining = (self.rate * 2.) as usize;
        }
        if chorus.abs() > 1e-8 {
            self.remaining = self.remaining.max((self.rate * 0.036) as usize + 2);
        }
        if self.remaining == 0 {
            return [0.; 2];
        }
        self.remaining -= 1;
        let mut wet = [0., 0.];
        for (i, out) in wet.iter_mut().enumerate() {
            let pos = self.rate
                * (0.021 + 0.006 * (std::f32::consts::TAU * (self.phase + i as f32 * 0.25)).sin());
            let a = self.chorus.tap(pos as usize);
            *out = 2.2 * (a + (self.chorus.tap(pos as usize + 1) - a) * pos.fract());
        }
        self.phase = (self.phase + 0.31 / self.rate).fract();
        self.chorus.push(chorus);
        for (i, d) in self.combs.iter_mut().enumerate() {
            let x = d.data[d.head];
            d.push(reverb + x * 0.73);
            wet[i % 2] += x * 0.8;
        }
        wet
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{project::MixParameter, tone::SfRoute};

    #[test]
    fn controller_product_absolute_transform_and_send_limits() {
        let route = |destination, amount, transform| SfRoute {
            source: 128 + 31,
            secondary: 2,
            destination,
            amount,
            transform,
        };
        let sf = SoundFontVoice {
            routes: vec![route(52, -200, 2), route(16, 2400, 0)],
            ..Default::default()
        };
        let mut channel = ChannelMix::default();
        let read = |channel: &ChannelMix| Modulation::evaluate(&sf, 60, 0.75, channel, 0., None);
        assert_eq!(read(&channel).pitch, 0.);
        channel.set(MixParameter::MidiCc(31), 100.);
        assert_eq!(read(&channel).pitch, 150.);
        assert_eq!(read(&channel).sends, [0., 1.]);
        channel.set(MixParameter::KeyPressure(60), 100.);
        assert_eq!(source(10, 60, 0.75, &channel), 1.);
        assert_eq!(source(10, 61, 0.75, &channel), 0.);
    }

    #[test]
    fn effects_continue_after_input_and_clear_silences_returns() {
        for send in [[1., 0.], [0., 1.]] {
            let mut fx = Effects::new(44100);
            fx.process(send[0], send[1]);
            assert!((0..4410).any(|_| fx.process(0., 0.).iter().any(|x| x.abs() > 0.001)));
            fx.clear();
            assert_eq!(fx.remaining, 0);
            assert_eq!(fx.process(0., 0.), [0., 0.]);
        }
    }
}
