//! 한 음표에서 출발하는 연주자들. 음원 선택과 발음 지연은 어택에서 정하고,
//! 나머지 수치는 발음 후에도 박 시계에 맞춰 바꾼다.
use crate::{
    project::{Action, Project},
    spatial::Easing,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

pub const MAX_PLAYERS: u8 = 16;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sum {
    Raw,
    Natural,
    Matched,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub players: u8,
    pub detune_cents: f32,
    pub delay_ms: f32,
    pub level_percent: f32,
    pub vibrato_cents: f32,
    pub spread: f32,
    pub sum: Sum,
    pub alternate: bool,
    pub stable: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            players: 4,
            detune_cents: 5.,
            delay_ms: 12.,
            level_percent: 8.,
            vibrato_cents: 2.,
            spread: 0.6,
            sum: Sum::Natural,
            alternate: true,
            stable: true,
        }
    }
}
impl Settings {
    pub fn solo() -> Self {
        Self {
            players: 1,
            detune_cents: 0.,
            delay_ms: 0.,
            level_percent: 0.,
            vibrato_cents: 0.,
            spread: 0.,
            ..Self::default()
        }
    }
    pub fn valid(&self) -> bool {
        (1..=MAX_PLAYERS).contains(&self.players)
            && (0. ..=50.).contains(&self.detune_cents)
            && (0. ..=80.).contains(&self.delay_ms)
            && (0. ..=50.).contains(&self.level_percent)
            && (0. ..=30.).contains(&self.vibrato_cents)
            && (0. ..=1.).contains(&self.spread)
    }
    fn frame(self) -> Frame {
        let settings = if self.players == 1 {
            Self::solo()
        } else {
            self
        };
        Frame {
            count: self.players as f32,
            correction: if self.sum == Sum::Raw { 0. } else { 1. },
            matched: if self.sum == Sum::Matched { 1. } else { 0. },
            settings,
        }
    }
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) struct Frame {
    pub count: f32,
    pub settings: Settings,
    pub correction: f32,
    pub matched: f32,
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Key {
    beat: f64,
    value: Settings,
    easing: Easing,
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Lane(Arc<Vec<Key>>);
pub(crate) fn lanes(project: &Project) -> HashMap<usize, Lane> {
    let mut result = HashMap::<usize, Lane>::new();
    for (beat, action) in project.control_events() {
        if let Action::Ensemble {
            tracks,
            settings,
            easing,
        } = action
        {
            for &track in tracks {
                Arc::make_mut(&mut result.entry(track).or_default().0).push(Key {
                    beat,
                    value: *settings,
                    easing: *easing,
                });
            }
        }
    }
    for lane in result.values_mut() {
        let keys = Arc::make_mut(&mut lane.0);
        keys.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        // 같은 박의 마지막 명령이 그 구간의 목표값이다.
        keys.dedup_by(|a, b| {
            if a.beat == b.beat {
                *b = *a;
                true
            } else {
                false
            }
        });
    }
    result
}
impl Lane {
    fn at(&self, base: Settings, beat: f64) -> Frame {
        let i = self.0.partition_point(|k| k.beat <= beat + 1e-9);
        let (start, from) = if i == 0 {
            (0., base)
        } else {
            let k = self.0[i - 1];
            (k.beat, k.value)
        };
        let mut f = from.frame();
        if let Some(k) = self.0.get(i) {
            let t = k
                .easing
                .amount(((beat - start) / (k.beat - start)).clamp(0., 1.) as f32);
            let to = k.value.frame();
            let lerp = |a: f32, b: f32, max: f32| (a + (b - a) * t).clamp(0., max);
            f.count = lerp(
                f.count,
                to.count,
                f32::from(from.players.max(k.value.players)),
            )
            .max(1.);
            // 합산 방식을 전환할 때도 이전 이득에서 목표 이득까지 같은 곡선으로 연결한다.
            f.correction = lerp(f.correction, to.correction, 1.);
            f.matched = lerp(f.matched, to.matched, 1.);
            let a = &mut f.settings;
            let b = to.settings;
            a.detune_cents = lerp(a.detune_cents, b.detune_cents, 50.);
            a.delay_ms = lerp(a.delay_ms, b.delay_ms, 80.);
            a.level_percent = lerp(a.level_percent, b.level_percent, 50.);
            a.vibrato_cents = lerp(a.vibrato_cents, b.vibrato_cents, 30.);
            a.spread = lerp(a.spread, b.spread, 1.);
        }
        f
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Plan {
    base: Settings,
    lane: Option<Lane>,
    beat: f64,
    pub initial: Frame,
    pub voices: u8,
}
impl Plan {
    pub fn new(base: Option<Settings>, lane: Option<&Lane>, beat: f64, end: f64) -> Option<Self> {
        let base = base.unwrap_or_else(Settings::solo);
        let initial = lane.map_or_else(|| base.frame(), |l| l.at(base, beat));
        let mut voices = initial.count.ceil() as u8;
        // 증원할 멤버도 같은 시점의 샘플과 엔벌로프를 따라가며 무음 대기한다.
        if let Some(l) = lane {
            let i = l.0.partition_point(|k| k.beat <= beat);
            for key in &l.0[i..] {
                if key.beat >= end && key.easing == Easing::Jump {
                    break;
                }
                voices = voices.max(key.value.players);
                if key.beat >= end {
                    break;
                }
            }
        }
        (voices > 1).then(|| Self {
            base,
            lane: lane.cloned(),
            beat,
            initial,
            voices,
        })
    }
}

// 같은 곡을 다시 열거나 다른 장치에서 렌더해도 연주자 특성이 재현된다.
fn random(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    (x >> 8) as f32 / 16777216.
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Member {
    plan: Plan,
    pub(crate) seat: u8,
    pub(crate) release: bool,
    pub(crate) delay_ms: f32,
    pitch: f32,
    level: f32,
    phase: f32,
    rate: f32,
    pub(crate) frame: Frame,
}
impl Member {
    pub(crate) fn new(plan: &Plan, seat: u8, track: usize, counter: usize, key: u8) -> Self {
        let salt = if plan.initial.settings.stable {
            0
        } else {
            (counter as u32)
                .wrapping_mul(131)
                .wrapping_add(u32::from(key))
        };
        let seed = (track as u32).wrapping_mul(0x9152bef5) ^ salt;
        let draw = |v: u32| random(seed ^ (seat as u32 * 32 + v));
        let delay_ms = if seat == 0 {
            0.
        } else {
            (0.1 + 0.9 * draw(1)) * plan.initial.settings.delay_ms
        };
        Self {
            plan: plan.clone(),
            seat,
            release: false,
            delay_ms,
            pitch: draw(2) * 2. - 1.,
            level: draw(3) * 2. - 1.,
            phase: draw(4) * std::f32::consts::TAU,
            rate: (4.5 + draw(5) * 1.7) * std::f32::consts::TAU,
            frame: plan.initial,
        }
    }
    pub(crate) fn update(&mut self, beats: f64, seconds: f32) -> f32 {
        if let Some(l) = &self.plan.lane {
            self.frame = l.at(self.plan.base, self.plan.beat + beats);
        }
        let s = self.frame.settings;
        s.detune_cents * self.pitch + s.vibrato_cents * (self.phase + seconds * self.rate).sin()
    }
    pub(crate) fn gain(&self) -> f32 {
        let weight = (self.frame.count - f32::from(self.seat)).clamp(0., 1.);
        weight * (1. + self.level * self.frame.settings.level_percent * 0.01)
    }
    pub(crate) fn position(&self, base: Option<[f32; 3]>) -> Option<[f32; 3]> {
        let amount = self.frame.settings.spread;
        if amount == 0. || self.frame.count <= 1. {
            return base;
        }
        let [x, y, z] = base.unwrap_or_default();
        let side = ((2. * f32::from(self.seat) + 1. - self.frame.count)
            / (self.frame.count - 1.).max(1.))
        .clamp(-1., 1.);
        let offset = amount * side;
        Some([
            (x + offset).clamp(-1., 1.),
            (y + offset.abs() * 0.22).clamp(-1., 1.),
            z,
        ])
    }
}

#[cfg(test)]
mod tests;
