//! 음표마다 독립된 발진기 위상과 음색 이동 시간을 갖는다.
//! 음정 곡선·비브라토는 샘플러가 이미 계산한 프레임 증가량을 그대로 따른다.
use crate::{
    project::{Family, PlayMode, Project, Sample},
    spatial::Easing,
};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Engine {
    Analog,
    Fm,
    Wavetable,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Synth {
    pub engine: Engine,
    pub start: f32,
    pub end: f32,
    pub seconds: f32,
    pub curve: Easing,
    pub detune: f32,
    pub width: f32,
    pub ratio: f32,
    pub index: f32,
}
impl Synth {
    pub fn new(engine: Engine) -> Self {
        Self {
            engine,
            start: 0.85,
            end: 0.2,
            seconds: 0.6,
            curve: Easing::EaseOut,
            detune: 7.,
            width: 0.42,
            ratio: 2.,
            index: 3.,
        }
    }
    pub fn valid(self) -> bool {
        (0.0..=1.).contains(&self.start)
            && (0.0..=1.).contains(&self.end)
            && (0.001..=30.).contains(&self.seconds)
            && (-50.0..=50.).contains(&self.detune)
            && (0.05..=0.95).contains(&self.width)
            && (0.125..=16.).contains(&self.ratio)
            && (0.0..=12.).contains(&self.index)
    }
    pub fn position(self, seconds: f32) -> f32 {
        if seconds >= self.seconds {
            return self.end;
        }
        (self.start + (self.end - self.start) * self.curve.amount(seconds / self.seconds))
            .clamp(0., 1.)
    }
    pub fn add(self, p: &mut Project, name: &str) -> usize {
        // 한 주기씩 네 프레임. 웨이브테이블은 AMI에 내장된 PCM 자체가 편집 가능한 원본이다.
        let data = (0..4096)
            .map(|i| {
                let t = (i % 1024) as f64 * TAU / 1024.;
                let v = match i / 1024 {
                    0 => t.sin(),
                    1 => t.sin().asin() * 4. / TAU,
                    2 => (t.sin() + 0.5 * (2. * t).sin() + 0.25 * (3. * t).sin()) / 1.4,
                    _ => (t.sin() * 3.).tanh(),
                };
                (v * 30000.) as i16
            })
            .collect();
        let id = p.add_sample(name, Sample::from_i16(45056, data), 69, Family::Keys);
        let patch = &mut p.patches[id];
        patch.synth = Some(self);
        patch.points = [0, 0, 4096, 4096];
        patch.mode = PlayMode::Loop;
        patch.fade_on_release = Some(true);
        patch.attack = 0.006;
        patch.release = 0.16;
        id
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Oscillator {
    spec: Synth,
    phase: f64,
    second: f64,
    scale: f64,
    offset: f64,
}
// 톱니파와 펄스의 불연속점 양쪽을 한 표본씩 보정한다.
fn blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        -(t / dt - 1.).powi(2)
    } else if t > 1. - dt {
        ((t - 1.) / dt + 1.).powi(2)
    } else {
        0.
    }
}
impl Oscillator {
    pub fn new(spec: Synth, root: u8, rate: u32) -> Self {
        Self {
            spec,
            phase: 0.,
            second: 0.,
            scale: 440. * 2f64.powf((root as f64 - 69.) / 12.) / rate.max(1) as f64,
            offset: 2f64.powf(spec.detune as f64 / 1200.),
        }
    }
    pub fn next(&mut self, step: f64, seconds: f32, pcm: &[f32], channels: usize) -> f32 {
        let s = self.spec;
        let m = s.position(seconds) as f64;
        let dt = step * self.scale;
        if !(0.0..0.49).contains(&dt) {
            return 0.;
        }
        let p = self.phase;
        let q = self.second;
        self.phase = (p + dt).fract();
        let y = match s.engine {
            Engine::Analog => {
                let d = (dt * self.offset).min(0.49);
                self.second = (q + d).fract();
                let saw = 2. * p - 1. - blep(p, dt);
                let w = s.width as f64;
                let pulse =
                    (if q < w { 1. } else { -1. }) + blep(q, d) - blep((q + 1. - w).fract(), d);
                saw + (pulse - saw) * m
            }
            Engine::Fm => {
                let d = dt * s.ratio as f64;
                self.second = (q + d).fract();
                // 높은 건반은 가청 대역 안에 들어오는 측파대 수에 맞춰 변조 지수를 제한한다.
                let depth = (s.index as f64 * m).min(((0.48 - dt) / d - 1.).max(0.));
                (TAU * p + depth * (TAU * q).sin()).sin()
            }
            Engine::Wavetable => {
                let n = pcm.len() / channels / 4;
                if n < 2 {
                    return 0.;
                }
                let table = |i: usize| {
                    let x = p * n as f64;
                    let a = (x as usize).min(n - 1);
                    let at = |k: usize| pcm[(i * n + k) * channels] as f64;
                    at(a) + (at((a + 1) % n) - at(a)) * x.fract()
                };
                let z = m * 3.;
                let i = (z as usize).min(2);
                table(i) + (table(i + 1) - table(i)) * (z - i as f64)
            }
        };
        (y * 0.48) as f32
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oscillators_and_all_transitions() {
        let mut p = Project::studio();
        let mut results = vec![];
        for engine in [Engine::Analog, Engine::Fm, Engine::Wavetable] {
            let mut s = Synth::new(engine);
            let id = s.add(&mut p, "test");
            let pcm = &p.samples[p.patches[id].sample].pcm;
            for curve in Easing::ALL {
                s.curve = curve;
                assert_eq!(s.position(s.seconds), s.end);
                let mut osc = Oscillator::new(s, 69, 45056);
                let out: Vec<_> = (0..4800)
                    .map(|i| osc.next(45056. / 48000., i as f32 / 48000., pcm, 1))
                    .collect();
                assert!(out.iter().all(|v| v.abs() < 1.) && out.iter().any(|v| v.abs() > 0.1));
                if curve == Easing::Linear {
                    results.push(out);
                }
            }
        }
        assert!(results[0] != results[1] && results[1] != results[2] && results[0] != results[2]);
        p.validate().unwrap();
    }
}

#[cfg(test)]
#[test]
fn synth_bank_and_module_sound_identical() -> anyhow::Result<()> {
    use crate::{Player, bank::Bank, project::Note, spatial::Layout};
    let dir = tempfile::tempdir()?;
    let (ami, amm) = (dir.path().join("test.ami"), dir.path().join("test.amm"));
    let score = |p: &mut Project, id| {
        let i = p.track("Synth", id);
        p.tracks[i].notes.push(Note {
            at: 0.,
            len: 0.5,
            key: 69,
            strength: 0.7,
            patch: Some(id),
            articulation: None,
            pitch_curve: None,
        });
    };
    let render = |p| -> anyhow::Result<Vec<f32>> {
        let mut player = Player::from_project(p, 48000, Layout::Stereo)?;
        player.play();
        let mut data = vec![0.; 96000];
        player.render(&mut data);
        assert!(data.iter().all(|v| v.is_finite()) && data[..20000].iter().any(|x| x.abs() > 0.01));
        assert!(data[90000..].iter().all(|x| x.abs() < 0.001));
        Ok(data)
    };
    for engine in [Engine::Analog, Engine::Fm, Engine::Wavetable] {
        let mut p = Project::empty();
        let id = Synth::new(engine).add(&mut p, "Synth");
        score(&mut p, id);
        p.save(&amm)?;
        Bank::collect(&p, &[id])?.save(&ami)?;
        let expected = render(p)?;
        let mut loaded = Project::empty();
        let (id, _) = Bank::open(&ami)?.append(&mut loaded)?;
        score(&mut loaded, id);
        assert!(expected == render(loaded)?);
        assert!(expected == render(Project::open(&amm)?)?);
    }
    Ok(())
}
