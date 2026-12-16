//! 음표 발음 시점부터의 박과 시작음 기준 반음 차이를 저장한다.
//! 음표를 복사·이동·이조해도 곡선을 다시 쓰지 않는다.
use crate::spatial::Easing;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub beat: f64,
    pub semitones: i16,
    pub easing: Easing,
}

/// 여러 샘플 레이어와 편집 기록이 같은 지점 배열을 공유한다.
pub type Curve = Arc<Vec<Point>>;

pub fn valid(points: &[Point]) -> bool {
    !points.is_empty()
        && points
            .iter()
            .all(|p| p.beat.is_finite() && p.beat > 0. && (-127..=127).contains(&p.semitones))
        && points.windows(2).all(|p| p[0].beat < p[1].beat)
}

/// 편집기 그래프와 재생기가 동일한 보간식을 쓴다. 마지막 도착값은 발음 종료까지 유지한다.
pub fn at(points: &[Point], beat: f64) -> f32 {
    let next = points.partition_point(|p| p.beat <= beat);
    segment(points, next, beat)
}
fn segment(points: &[Point], next: usize, beat: f64) -> f32 {
    let (from, start) = if next == 0 {
        (0., 0.)
    } else {
        let a = points[next - 1];
        (a.beat, f32::from(a.semitones))
    };
    let Some(b) = points.get(next) else {
        return start;
    };
    let delta = f32::from(b.semitones) - start;
    if delta == 0. {
        return start;
    }
    let t = ((beat - from) / (b.beat - from)).clamp(0., 1.) as f32;
    (start + delta * b.easing.amount(t)).clamp(-127., 127.)
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Motion {
    points: Curve,
    next: usize,
    beat: f64,
}
impl Motion {
    pub fn new(points: Curve) -> Self {
        Self {
            points,
            next: 0,
            beat: 0.,
        }
    }
    pub fn cents(&self) -> f32 {
        segment(&self.points, self.next, self.beat) * 100.
    }
    // 보이스의 틱 시계는 템포 변경도 반영한다. 경계를 통과할 때에는
    // 다음 정기 변조 갱신까지 기다리지 않고 즉시 새 음높이를 적용한다.
    pub fn advance(&mut self, beats: f64) -> bool {
        if self.next == self.points.len() {
            return false;
        }
        self.beat += beats;
        let old = self.next;
        while self
            .points
            .get(self.next)
            .is_some_and(|p| p.beat <= self.beat + 1e-9)
        {
            self.next += 1;
        }
        self.next != old
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Player,
        project::{Action, Control, Family, Note, PlayMode, Project},
        spatial::Layout,
    };
    use anyhow::Result;
    const RATE: u32 = 16000;
    fn point(beat: f64, semitones: i16, easing: Easing) -> Point {
        Point {
            beat,
            semitones,
            easing,
        }
    }

    #[test]
    fn ten_curves_hold_and_land_exactly() {
        for easing in Easing::ALL {
            let points = [point(4., 0, Easing::Linear), point(6., 4, easing)];
            assert!(valid(&points));
            for beat in [0., 2., 4.] {
                assert_eq!(at(&points, beat), 0.);
            }
            assert_eq!(at(&points, 5.), 4. * easing.amount(0.5));
            assert_eq!(at(&points, 6.), 4.);
            assert_eq!(at(&points, 32.), 4.);
        }
        let a = point(1., 0, Easing::Linear);
        assert!(!valid(&[a, a]));
        for beat in [0., -1., f64::INFINITY, f64::NAN] {
            assert!(!valid(&[Point { beat, ..a }]));
        }
    }
    fn song() -> Project {
        let mut p = Project::empty();
        p.bpm = 120.;
        let pcm = (0..RATE * 16)
            .map(|i| {
                ((i as f64 * std::f64::consts::TAU * 261.625565 / RATE as f64).sin() * 8200.) as i16
            })
            .collect();
        let patch = p.add("C4", RATE, pcm, 60, Family::Keys);
        p.patches[patch].mode = PlayMode::OneShot;
        let track = p.track("lead", patch);
        p.tracks[track].notes.push(Note {
            at: 0.,
            len: 32.,
            key: 60,
            strength: 1.,
            patch: None,
            articulation: None,
            pitch_curve: Some(Arc::new(vec![
                point(4., 0, Easing::Linear),
                point(6., 4, Easing::Ease),
            ])),
        });
        p
    }
    fn frequency(pcm: &[f32], seconds: f64) -> f64 {
        let start = ((seconds - 0.05) * RATE as f64).round() as usize;
        let edges: Vec<_> = pcm[start..start + RATE as usize / 10]
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] <= 0. && w[1] > 0.)
            .map(|(i, w)| i as f64 + (-w[0] / (w[1] - w[0])) as f64)
            .collect();
        assert!(edges.len() > 20);
        (edges.len() - 1) as f64 * RATE as f64 / (edges.last().unwrap() - edges[0])
    }
    #[test]
    fn one_shot_preserves_phase_attack_and_seek_after_save() -> Result<()> {
        let mut p = song();
        // 원샷은 짧게 눌러도 4~6박의 곡선이 살아 있어야 한다.
        p.tracks[0].notes[0].len = 0.25;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("pitch.amm");
        p.save(&path)?;
        let reopened = Project::open(&path)?;
        assert_eq!(p.tracks, reopened.tracks);
        let mut player = Player::from_project(reopened, RATE, Layout::Mono)?;
        player.play();
        let mut pcm = vec![0.; 4 * RATE as usize];
        for part in pcm.chunks_mut(257) {
            player.render(part);
        }
        for (seconds, hz) in [
            (1., 261.626),
            (1.9, 261.626),
            (2.5, 293.665),
            (3.1, 329.628),
            (3.8, 329.628),
        ] {
            let actual = frequency(&pcm, seconds);
            eprintln!("{seconds}s  {actual:.2} Hz");
            assert!((actual - hz).abs() < 0.35);
        }
        assert!(pcm.windows(2).all(|w| (w[1] - w[0]).abs() < 0.04));
        player.seek(5.);
        let mut resumed = [0.; 2048];
        player.render(&mut resumed);
        let at = RATE as usize * 5 / 2;
        let error = resumed
            .iter()
            .zip(&pcm[at..])
            .map(|(x, y)| (x - y).abs())
            .fold(0., f32::max);
        assert!(error < 1e-5, "seek {error}");
        Ok(())
    }
    #[test]
    fn tempo_change_moves_arrival_without_restarting_the_sample() -> Result<()> {
        let mut p = song();
        p.controls.push(Control {
            beat: 4.,
            action: Action::Tempo(60.),
        });
        let mut player = Player::from_project(p, RATE, Layout::Mono)?;
        player.play();
        let mut pcm = vec![0.; 5 * RATE as usize];
        player.render(&mut pcm);
        assert!((frequency(&pcm, 3.) - 293.665).abs() < 0.3);
        assert!((frequency(&pcm, 4.2) - 329.628).abs() < 0.1);
        Ok(())
    }
    #[test]
    fn chord_keeps_independent_cursors_for_same_key_on_one_track() -> Result<()> {
        let mut p = song();
        let mut flat = p.tracks[0].notes[0].clone();
        flat.pitch_curve = None;
        p.tracks[0].notes.push(flat);
        let mut player = Player::from_project(p, RATE, Layout::Mono)?;
        player.play();
        let mut pcm = vec![0.; (RATE as usize) * 4];
        player.render(&mut pcm);
        let mut frames = player.mixer.cursors().map(|c| c.frame).collect::<Vec<_>>();
        frames.sort();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0], pcm.len() - 1);
        assert!(frames[1] > frames[0] + 5000);
        Ok(())
    }
}
