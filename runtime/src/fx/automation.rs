//! 효과별로 서로 독립적인 키를 보관한다. 재생 위치가 바뀌어도 앞의 명령을 다시 실행할 필요가 없다.
use super::{Chain, Equalizer};
use crate::{project::Action, spatial::Easing};
use serde::{Deserialize, Serialize};

pub(crate) fn jump() -> Easing {
    Easing::Jump
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Compressor {
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Delay {
    pub enabled: bool,
    pub delay_ms: f32,
    pub feedback: f32,
    pub wet: f32,
}

impl Chain {
    pub fn compression(&self) -> Compressor {
        Compressor {
            enabled: self.compressor,
            threshold_db: self.threshold_db,
            ratio: self.ratio,
            attack_ms: self.attack_ms,
            release_ms: self.release_ms,
            makeup_db: self.makeup_db,
        }
    }
    pub fn echo(&self) -> Delay {
        Delay {
            enabled: self.delay,
            delay_ms: self.delay_ms,
            feedback: self.feedback,
            wet: self.wet,
        }
    }
    pub fn set_compression(&mut self, v: Compressor) {
        self.compressor = v.enabled;
        self.threshold_db = v.threshold_db;
        self.ratio = v.ratio;
        self.attack_ms = v.attack_ms;
        self.release_ms = v.release_ms;
        self.makeup_db = v.makeup_db;
    }
    pub fn set_echo(&mut self, v: Delay) {
        self.delay = v.enabled;
        self.delay_ms = v.delay_ms;
        self.feedback = v.feedback;
        self.wet = v.wet;
    }
}
impl Compressor {
    pub fn valid(self) -> bool {
        (-60.0..=0.).contains(&self.threshold_db)
            && (1.0..=20.).contains(&self.ratio)
            && (0.1..=200.).contains(&self.attack_ms)
            && (5.0..=2000.).contains(&self.release_ms)
            && (0.0..=18.).contains(&self.makeup_db)
    }
}
impl Delay {
    pub fn valid(self) -> bool {
        (1.0..=1000.).contains(&self.delay_ms)
            && (0.0..=0.85).contains(&self.feedback)
            && (0.0..=1.).contains(&self.wet)
    }
}

trait Blend: Copy {
    fn blend(self, to: Self, t: f32) -> Self;
}
fn lerp(a: f32, b: f32, t: f32, min: f32, max: f32) -> f32 {
    (a + (b - a) * t).clamp(min, max)
}
impl Blend for Equalizer {
    fn blend(self, to: Self, t: f32) -> Self {
        let db = |value: Self, i: usize| if value.enabled { value.db[i] } else { 0. };
        Self {
            enabled: self.enabled || to.enabled,
            db: std::array::from_fn(|i| lerp(db(self, i), db(to, i), t, -18., 18.)),
        }
    }
}
impl Blend for Compressor {
    fn blend(self, to: Self, t: f32) -> Self {
        // 우회 상태의 압축비 1:1과 보상 0 dB가 무처리 신호에 해당한다.
        let neutral = |c: Self| {
            if c.enabled {
                c
            } else {
                Self {
                    ratio: 1.,
                    makeup_db: 0.,
                    ..c
                }
            }
        };
        let (a, b) = (neutral(self), neutral(to));
        Self {
            enabled: a.enabled || b.enabled,
            threshold_db: lerp(a.threshold_db, b.threshold_db, t, -60., 0.),
            ratio: lerp(a.ratio, b.ratio, t, 1., 20.),
            attack_ms: lerp(a.attack_ms, b.attack_ms, t, 0.1, 200.),
            release_ms: lerp(a.release_ms, b.release_ms, t, 5., 2000.),
            makeup_db: lerp(a.makeup_db, b.makeup_db, t, 0., 18.),
        }
    }
}
impl Blend for Delay {
    fn blend(self, to: Self, t: f32) -> Self {
        let wet = |d: Self| if d.enabled { d.wet } else { 0. };
        Self {
            enabled: self.enabled || to.enabled,
            delay_ms: lerp(self.delay_ms, to.delay_ms, t, 1., 1000.),
            feedback: lerp(self.feedback, to.feedback, t, 0., 0.85),
            wet: lerp(wet(self), wet(to), t, 0., 1.),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key<T> {
    pub beat: f64,
    pub value: T,
    pub curve: Easing,
}

fn sort<T>(keys: &mut Vec<Key<T>>) {
    // 같은 박의 시작 명령과 타임라인 명령 중 마지막 값이 도착값이다.
    keys.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    keys.reverse();
    keys.dedup_by(|a, b| a.beat == b.beat);
    keys.reverse();
}
fn at<T: Blend>(keys: &[Key<T>], base: T, beat: f64) -> T {
    let i = keys.partition_point(|k| k.beat <= beat + 1e-9);
    let (start, from) = if i == 0 {
        (0., base)
    } else {
        (keys[i - 1].beat, keys[i - 1].value)
    };
    let Some(to) = keys.get(i) else { return from };
    if to.curve == Easing::Jump || beat <= start {
        return from;
    }
    from.blend(
        to.value,
        to.curve.amount(((beat - start) / (to.beat - start)) as f32),
    )
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Lanes {
    eq: Vec<Key<Equalizer>>,
    comp: Vec<Key<Compressor>>,
    delay: Vec<Key<Delay>>,
}
impl Lanes {
    pub fn push(&mut self, beat: f64, action: &Action) {
        match *action {
            Action::Equalizer { eq, easing, .. } => self.eq.push(Key {
                beat,
                value: eq,
                curve: easing,
            }),
            Action::Compressor {
                compressor, easing, ..
            } => self.comp.push(Key {
                beat,
                value: compressor,
                curve: easing,
            }),
            Action::Delay { delay, easing, .. } => self.delay.push(Key {
                beat,
                value: delay,
                curve: easing,
            }),
            _ => {}
        }
    }
    pub fn prepare(&mut self) {
        sort(&mut self.eq);
        sort(&mut self.comp);
        sort(&mut self.delay);
    }
    pub fn has_delay(&self) -> bool {
        !self.delay.is_empty()
    }
    pub fn empty(&self) -> bool {
        self.eq.is_empty() && self.comp.is_empty() && self.delay.is_empty()
    }
    pub fn evaluate(&self, mut base: Chain, beat: f64) -> Chain {
        base.eq = at(&self.eq, base.eq, beat);
        base.set_compression(at(&self.comp, base.compression(), beat));
        base.set_echo(at(&self.delay, base.echo(), beat));
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolate_from_base_and_last_same_beat_target() {
        let mut lanes = Lanes::default();
        let base = Chain {
            eq: Equalizer {
                enabled: true,
                db: [-6., 1., 0.],
            },
            ..Default::default()
        };
        for db in [12., 6.] {
            lanes.push(
                4.,
                &Action::Equalizer {
                    tracks: vec![0],
                    eq: Equalizer {
                        enabled: true,
                        db: [db, 1., 0.],
                    },
                    easing: Easing::Linear,
                },
            );
        }
        let mut target = Chain {
            compressor: true,
            ratio: 5.,
            delay: true,
            wet: 0.8,
            ..base
        };
        lanes.push(
            4.,
            &Action::Compressor {
                tracks: vec![0],
                compressor: target.compression(),
                easing: Easing::Linear,
            },
        );
        lanes.push(
            4.,
            &Action::Delay {
                tracks: vec![0],
                delay: target.echo(),
                easing: Easing::EaseIn,
            },
        );
        target.delay = false;
        lanes.push(
            8.,
            &Action::Delay {
                tracks: vec![0],
                delay: target.echo(),
                easing: Easing::Jump,
            },
        );
        lanes.prepare();
        let mid = lanes.evaluate(base, 2.);
        assert_eq!(mid.eq.db, [0., 1., 0.]);
        assert_eq!(mid.ratio, 3.);
        assert_eq!(mid.wet, 0.2);
        assert_eq!(lanes.evaluate(base, 4.).eq.db[0], 6.);
        assert!(lanes.evaluate(base, 7.99).delay);
        assert!(!lanes.evaluate(base, 8.).delay);
        assert_eq!(lanes.evaluate(base, 2.), mid);
    }
    #[test]
    fn bounded_parameters_and_legacy_eq() {
        let old: Action = serde_json::from_str(
            r#"{"Equalizer":{"tracks":[1],"eq":{"enabled":true,"db":[3,0,0]}}}"#,
        )
        .unwrap();
        assert!(matches!(
            old,
            Action::Equalizer {
                easing: Easing::Jump,
                ..
            }
        ));
        let end = Chain {
            eq: Equalizer {
                enabled: true,
                db: [18., -18., 18.],
            },
            delay: true,
            delay_ms: 1000.,
            feedback: 0.85,
            wet: 1.,
            compressor: true,
            ratio: 20.,
            threshold_db: -60.,
            makeup_db: 18.,
            ..Default::default()
        };
        let base = Chain::default();
        for curve in Easing::ALL {
            for k in 0..=100 {
                let t = curve.amount(k as f32 / 100.);
                assert!(base.compression().blend(end.compression(), t).valid());
                assert!(base.echo().blend(end.echo(), t).valid());
                assert!(base.eq.blend(end.eq, t).valid());
            }
        }
    }
}

use crate::project::{MixParameter, Project};
pub fn is_jump(curve: &Easing) -> bool {
    *curve == Easing::Jump
}

impl Blend for f32 {
    fn blend(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }
}

/// 그래프와 실시간 연주가 같은 곡선을 읽는다. 즉시 변경만 쓰는 기존 곡은 추가 갱신이 없다.
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct MixAutomation {
    lanes: Vec<(usize, MixParameter, Vec<Key<f32>>)>,
}
impl MixAutomation {
    pub fn new(p: &Project) -> Self {
        let mut keys = std::collections::HashMap::new();
        for (_, a) in p.control_events() {
            if let Action::Mix {
                parameter,
                tracks,
                easing,
                ..
            } = a
                && !is_jump(easing)
                && parameter.continuous()
            {
                for &id in tracks {
                    keys.entry((id, *parameter)).or_insert_with(Vec::new);
                }
            }
        }
        if keys.is_empty() {
            return Self::default();
        }
        for (beat, a) in p.control_events() {
            if let Action::Mix {
                parameter,
                tracks,
                easing,
                percent,
            } = a
            {
                for &id in tracks {
                    if let Some(lane) = keys.get_mut(&(id, *parameter)) {
                        lane.push(Key {
                            beat,
                            value: *percent,
                            curve: *easing,
                        });
                    }
                }
            }
        }
        Self {
            lanes: keys
                .into_iter()
                .map(|((id, param), mut keys)| {
                    sort(&mut keys);
                    (id, param, keys)
                })
                .collect(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }
    pub fn update(&self, beat: f64, mut emit: impl FnMut(usize, MixParameter, f32)) {
        for (id, param, lane) in &self.lanes {
            let next = lane.partition_point(|k| k.beat <= beat + 1e-9);
            if lane.get(next).is_some_and(|k| !is_jump(&k.curve)) {
                emit(
                    *id,
                    *param,
                    at(lane, param.initial(), beat).clamp(0., param.max_percent()),
                );
            }
        }
    }
}
pub struct Curve(Vec<Key<f32>>, MixParameter);
impl Curve {
    pub fn new(p: &Project, track: usize, parameter: MixParameter) -> Self {
        let mut keys = Vec::new();
        for (beat, a) in p.control_events() {
            if let Action::Mix {
                parameter: q,
                tracks,
                easing,
                percent,
            } = a
                && *q == parameter
                && tracks.contains(&track)
            {
                keys.push(Key {
                    beat,
                    value: *percent,
                    curve: *easing,
                });
            }
        }
        sort(&mut keys);
        Self(keys, parameter)
    }
    pub fn value(&self, beat: f64) -> f32 {
        at(&self.0, self.1.initial(), beat).clamp(0., self.1.max_percent())
    }
}

/// 트랙의 추가 효과 하나에 해당하는 도착점. 기본 체인과 같은 시계와 보간식을 사용한다.
pub type InsertPoint = Key<super::Insert>;
impl Blend for super::Insert {
    fn blend(self, to: Self, t: f32) -> Self {
        use super::Insert::*;
        let f = |a, b, min, max| lerp(a, b, t, min, max);
        let unit = |a, b| f(a, b, 0., 1.);
        match (self, to) {
            (Peak { hz, q, db }, Peak { hz: h, q: r, db: d }) => Peak {
                hz: f(hz, h, 20., 20000.),
                q: f(q, r, 0.1, 12.),
                db: f(db, d, -24., 24.),
            },
            (LowPass(a), LowPass(b)) => LowPass(f(a, b, 20., 20000.)),
            (HighPass(a), HighPass(b)) => HighPass(f(a, b, 20., 20000.)),
            (Compressor(a), Compressor(b)) => Compressor(a.blend(b, t)),
            (Gain(a), Gain(b)) => Gain(f(a, b, -60., 24.)),
            (Multiband(a), Multiband(b)) => {
                let low = f(a.low, b.low, 20., 18000.);
                Multiband(super::Split {
                    low,
                    high: f(a.high, b.high, low + 1., 20000.),
                    bands: std::array::from_fn(|i| a.bands[i].blend(b.bands[i], t)),
                })
            }
            (Delay(a), Delay(b)) => Delay(a.blend(b, t)),
            (Room { decay: a, wet: x }, Room { decay: b, wet: y }) => Room {
                decay: f(a, b, 0.1, 6.),
                wet: unit(x, y),
            },
            (Chorus(a), Chorus(b)) => Chorus(unit(a, b)),
            (Flanger(a), Flanger(b)) => Flanger(unit(a, b)),
            (Width(a), Width(b)) => Width(f(a, b, 0., 2.)),
            (Saturation(a), Saturation(b)) => Saturation(f(a, b, 1., 12.)),
            (Gate(a), Gate(b)) => Gate(f(a, b, -80., 0.)),
            (Limit(a), Limit(b)) => Limit(f(a, b, -80., 0.)),
            (Crush(a), Crush(b)) => Crush(f(a as f32, b as f32, 2., 16.).round() as u8),
            _ => self,
        }
    }
}
pub(super) fn insert_at(keys: &[InsertPoint], base: super::Insert, beat: f64) -> super::Insert {
    at(keys, base, beat)
}
