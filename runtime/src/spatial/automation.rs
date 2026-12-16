use super::LISTENER;
use crate::project::{Action, Project};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 청자 정면은 0°, 오른쪽은 +90°. 거리와 높이는 공간 배치와 같은 단위를 쓴다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Position {
    pub azimuth: f32,
    pub distance: f32,
    pub height: f32,
}

impl Position {
    pub const MAX_DISTANCE: f32 = std::f32::consts::SQRT_2;

    pub fn valid(self) -> bool {
        (-180. ..=180.).contains(&self.azimuth)
            && (0. ..=Self::MAX_DISTANCE).contains(&self.distance)
            && (-1. ..=1.).contains(&self.height)
    }

    pub fn from_xyz([x, y, height]: [f32; 3]) -> Self {
        Self {
            azimuth: x.atan2(y).to_degrees().clamp(-180., 180.),
            distance: x.hypot(y),
            height,
        }
    }

    pub fn xyz(self) -> [f32; 3] {
        let (x, y) = self.azimuth.to_radians().sin_cos();
        let distance = self.distance.clamp(0., Self::MAX_DISTANCE);
        [
            (x * distance).clamp(-1., 1.),
            (y * distance).clamp(-1., 1.),
            self.height.clamp(-1., 1.),
        ]
    }

    fn interpolate(self, target: Self, amount: f32) -> [f32; 3] {
        // 청자 위치에는 방위각이 없다. 그 지점에서는 상대 키의 방향을 따른다.
        let from = if self.distance == 0. {
            target.azimuth
        } else {
            self.azimuth
        };
        let to = if target.distance == 0. {
            from
        } else {
            target.azimuth
        };
        let delta = (to - from + 180.).rem_euclid(360.) - 180.;
        Self {
            azimuth: from + delta * amount,
            distance: self.distance + (target.distance - self.distance) * amount,
            height: self.height + (target.height - self.height) * amount,
        }
        .xyz()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Easing {
    #[default]
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
    Spring,
    Elastic,
    Bounce,
    Back,
    Jump,
}

impl Easing {
    pub const ALL: [Self; 10] = [
        Self::Linear,
        Self::Ease,
        Self::EaseIn,
        Self::EaseOut,
        Self::EaseInOut,
        Self::Spring,
        Self::Elastic,
        Self::Bounce,
        Self::Back,
        Self::Jump,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Ease => "Ease",
            Self::EaseIn => "Ease-in",
            Self::EaseOut => "Ease-out",
            Self::EaseInOut => "Ease-in-out",
            Self::Spring => "Spring",
            Self::Elastic => "Elastic",
            Self::Bounce => "Bounce",
            Self::Back => "Back",
            Self::Jump => "Jump",
        }
    }

    /// 두 키 사이(0 ≤ t < 1)의 변화량. 목표 박에서는 호출자가 도착값을 사용한다.
    /// Spring, Elastic, Back은 도중에 1을 넘어설 수 있다.
    pub fn amount(self, t: f32) -> f32 {
        match self {
            Self::Linear => t,
            Self::Ease => t * t * (3. - 2. * t),
            Self::EaseIn => t * t,
            Self::EaseOut => 1. - (1. - t).powi(2),
            Self::EaseInOut if t < 0.5 => 4. * t.powi(3),
            Self::EaseInOut => 1. - 4. * (1. - t).powi(3),
            Self::Spring => damped(t, 6., 12.),
            Self::Elastic => damped(t, 5., 25.),
            Self::Bounce => bounce(t),
            Self::Back => 1. + 2.70158 * (t - 1.).powi(3) + 1.70158 * (t - 1.).powi(2),
            Self::Jump => 0.,
        }
    }
}

fn damped(t: f32, decay: f32, frequency: f32) -> f32 {
    let wave = |t: f32| (-decay * t).exp() * (frequency * t).cos();
    1. - wave(t) + t * wave(1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Control;

    #[test]
    fn wraparound_tied_keys_and_jump_use_the_score_position() {
        let mut project = Project::empty();
        project.track("animated", 0);
        project.track("static", 0);
        project.tracks[1].position = Some([-0.4, 0.2, 0.1]);
        let position = |azimuth, height, easing| Action::Position {
            tracks: vec![0],
            position: Position {
                azimuth,
                distance: 0.8,
                height,
            },
            easing,
        };
        project
            .song_info
            .initial_controls
            .push(position(170., 0., Easing::Jump));
        project.controls = vec![
            Control {
                beat: 8.,
                action: position(90., 0., Easing::Jump),
            },
            Control {
                beat: 4.,
                action: position(60., 0., Easing::Linear),
            },
            Control {
                beat: 4.,
                action: position(-170., 0.4, Easing::Linear),
            },
        ];
        let motion = Automation::new(&project);
        let [x, y, z] = motion.at(&project, 0, 2.).unwrap();
        assert!(x.abs() < 1e-6 && (y + 0.8).abs() < 1e-6 && (z - 0.2).abs() < 1e-6);
        assert_eq!(motion.at(&project, 0, 7.999), motion.at(&project, 0, 4.));
        let [x, y, z] = motion.at(&project, 0, 8.).unwrap();
        assert!((x - 0.8).abs() < 1e-6 && y.abs() < 1e-6 && z == 0.);
        assert_eq!(motion.at(&project, 1, 2.), project.tracks[1].position);
    }

    #[test]
    fn every_curve_starts_and_finishes_at_the_key_and_stays_in_the_room() {
        let from = Position {
            azimuth: 0.,
            distance: 1.,
            height: 0.,
        };
        let to = Position {
            azimuth: 90.,
            distance: Position::MAX_DISTANCE,
            height: 1.,
        };
        for easing in Easing::ALL {
            let lane = Lane {
                keys: vec![Key {
                    beat: 1.,
                    position: to,
                    easing,
                }],
                last: None,
            };
            assert_eq!(lane.at(0., from.xyz()), from.xyz());
            assert_eq!(lane.at(1., from.xyz()), to.xyz());
            for i in 1..100 {
                assert!(
                    lane.at(i as f64 / 100., from.xyz())
                        .iter()
                        .all(|v| (-1. ..=1.).contains(v))
                );
            }
        }
        assert!(Easing::Spring.amount(0.25) > 1.);
        assert!(Easing::Elastic.amount(0.12) > 1.);
        assert!(Easing::Back.amount(0.75) > 1.);
    }
}

fn bounce(t: f32) -> f32 {
    const D: f32 = 2.75;
    let (shift, base) = if t < 1. / D {
        (0., 0.)
    } else if t < 2. / D {
        (1.5 / D, 0.75)
    } else if t < 2.5 / D {
        (2.25 / D, 0.9375)
    } else {
        (2.625 / D, 0.984375)
    };
    7.5625 * (t - shift).powi(2) + base
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Key {
    beat: f64,
    position: Position,
    easing: Easing,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Lane {
    keys: Vec<Key>,
    last: Option<[f32; 3]>,
}

impl Lane {
    fn at(&self, beat: f64, base: [f32; 3]) -> [f32; 3] {
        let index = self.keys.partition_point(|key| key.beat <= beat);
        let from = index.checked_sub(1).map(|i| self.keys[i]);
        let Some(to) = self
            .keys
            .get(index)
            .filter(|key| key.easing != Easing::Jump)
        else {
            return from.map_or(base, |key| key.position.xyz());
        };
        let start = from.map_or(0., |key| key.beat);
        if beat <= start {
            return from.map_or(base, |key| key.position.xyz());
        }
        let t = ((beat - start) / (to.beat - start)) as f32;
        from.map_or_else(|| Position::from_xyz(base), |key| key.position)
            .interpolate(to.position, to.easing.amount(t))
    }
}

/// 명령을 채널별로 정렬한다. 탐색과 반복도 악보의 박 위치에서 같은 좌표를 얻는다.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Automation {
    lanes: BTreeMap<usize, Lane>,
}

impl Automation {
    pub fn new(project: &Project) -> Self {
        let mut motion = Self::default();
        for (beat, action) in project.control_events() {
            if let Action::Position {
                tracks,
                position,
                easing,
            } = action
            {
                for &track in tracks {
                    let lane = motion.lanes.entry(track).or_default();
                    lane.keys.push(Key {
                        beat,
                        position: *position,
                        easing: *easing,
                    });
                }
            }
        }
        for lane in motion.lanes.values_mut() {
            lane.keys.sort_by(|a, b| a.beat.total_cmp(&b.beat));
            // 시작 명령과 타임라인이 같은 박을 가리키면 나중에 실행되는 위치가 남는다.
            lane.keys.reverse();
            lane.keys.dedup_by(|a, b| a.beat == b.beat);
            lane.keys.reverse();
        }
        motion
    }

    pub fn has_track(&self, track: usize) -> bool {
        self.lanes.contains_key(&track)
    }

    pub fn at(&self, project: &Project, track: usize, beat: f64) -> Option<[f32; 3]> {
        let base = project.tracks.get(track)?.position;
        self.lanes
            .get(&track)
            .map(|lane| lane.at(beat, base.unwrap_or(LISTENER)))
            .or(base)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }

    pub(crate) fn update(
        &mut self,
        project: &Project,
        beat: f64,
        mut emit: impl FnMut(usize, [f32; 3]),
    ) {
        for (&track, lane) in &mut self.lanes {
            let Some(track_data) = project.tracks.get(track) else {
                continue;
            };
            let position = lane.at(beat, track_data.position.unwrap_or(LISTENER));
            if lane.last != Some(position) {
                lane.last = Some(position);
                emit(track, position);
            }
        }
    }

    pub(crate) fn invalidate(&mut self) {
        for lane in self.lanes.values_mut() {
            lane.last = None;
        }
    }
}
