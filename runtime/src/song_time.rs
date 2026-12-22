//! 악보의 박 위치를 경과 시간으로 바꾸고, 횟수가 정해진 점프를 포함한 연주 길이를 계산한다.
use crate::project::{Action, Project};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
struct TempoSegment {
    start_beat: f64,
    start_seconds: f64,
    bpm: f64,
}

impl TempoSegment {
    fn seconds_at(&self, beat: f64) -> f64 {
        self.start_seconds + (beat - self.start_beat) * 60. / self.bpm
    }
}

struct Jump {
    beat: f64,
    target: f64,
    times: u16,
}

pub struct SongTime {
    tempos: Vec<TempoSegment>,
    jumps: Vec<Jump>,
}

impl SongTime {
    pub fn new(project: &Project, rate: u32) -> Self {
        let mut current = TempoSegment {
            start_beat: 0.,
            start_seconds: 0.,
            bpm: project.playback_tempo(project.bpm, rate),
        };
        let mut tempos = vec![current];
        let mut jumps = Vec::new();
        let mut events: Vec<_> = project
            .control_events()
            .filter(|(_, action)| matches!(action, Action::Tempo(_) | Action::Jump { .. }))
            .collect();
        // 안정 정렬해야 같은 박에서는 악보에 나중에 적힌 템포가 적용된다.
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (beat, action) in events {
            match *action {
                Action::Tempo(bpm) => {
                    current = TempoSegment {
                        start_beat: beat,
                        start_seconds: current.seconds_at(beat),
                        bpm: project.playback_tempo(bpm, rate),
                    };
                    tempos.push(current);
                }
                Action::Jump { target, times } if times > 0 => {
                    jumps.push(Jump {
                        beat,
                        target,
                        times,
                    });
                }
                _ => {}
            }
        }
        Self { tempos, jumps }
    }

    pub fn seconds(&self, beat: f64) -> f64 {
        let next = self
            .tempos
            .partition_point(|segment| segment.start_beat <= beat);
        self.tempos[next.saturating_sub(1)].seconds_at(beat)
    }

    /// 오디오와 녹음은 절대 시간으로 유지하고 편집 화면에서만 박으로 역변환한다.
    pub fn beat_at_seconds(&self, seconds: f64) -> f64 {
        let i = self
            .tempos
            .partition_point(|segment| segment.start_seconds <= seconds);
        let t = self.tempos[i.saturating_sub(1)];
        (t.start_beat + (seconds - t.start_seconds) * t.bpm / 60.).max(0.)
    }

    pub fn remaining(&self, start: f64, end: f64) -> f64 {
        let mut available: BTreeMap<_, _> = self
            .jumps
            .iter()
            .enumerate()
            .map(|(index, jump)| (index, jump.times))
            .collect();
        let mut at = start;
        let mut total = 0.;
        while at <= end {
            let from = self.jumps.partition_point(|jump| jump.beat < at);
            let Some((&index, &count)) = available.range(from..).next() else {
                break;
            };
            let jump = &self.jumps[index];
            if jump.beat > end {
                break;
            }
            let jump_seconds = self.seconds(jump.beat);
            total += jump_seconds - self.seconds(at);
            let next = self.jumps.partition_point(|other| other.beat < jump.target);
            // 목적지에서 처음 만나는 명령이 자신이면 남은 반복 시간을 한 번에 더할 수 있다.
            if available
                .range(next..)
                .next()
                .is_some_and(|(&id, _)| id == index)
            {
                total += (jump_seconds - self.seconds(jump.target)) * f64::from(count - 1);
                available.remove(&index);
            } else if count == 1 {
                available.remove(&index);
            } else {
                available.insert(index, count - 1);
            }
            at = jump.target;
        }
        total + (self.seconds(end) - self.seconds(at)).max(0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Control;
    #[test]
    fn initial_and_tied_tempos_keep_score_order_after_sorting() {
        let mut p = Project::empty();
        p.song_info.initial_controls = vec![Action::Tempo(120.)];
        p.controls = [(4., 90.), (0., 60.), (2., 120.), (4., 30.)]
            .into_iter()
            .map(|(beat, bpm)| Control {
                beat,
                action: Action::Tempo(bpm),
            })
            .collect();
        let clock = SongTime::new(&p, 48000);
        assert_eq!(clock.seconds(2.), 2.);
        assert_eq!(clock.seconds(4.), 3.);
        assert_eq!(clock.seconds(5.), 5.);
    }

    #[test]
    fn tempo_changes_and_bounded_jumps_use_seconds() {
        let mut p = Project::empty();
        p.bpm = 120.;
        p.controls = vec![
            Control {
                beat: 2.,
                action: Action::Tempo(60.),
            },
            Control {
                beat: 4.,
                action: Action::Jump {
                    target: 1.,
                    times: 2,
                },
            },
        ];
        let m = SongTime::new(&p, 48000);
        assert_eq!(m.seconds(4.), 3.);
        assert_eq!(m.remaining(0., 6.), 10.);
        assert_eq!(m.remaining(5., 6.), 1.);
    }
}
