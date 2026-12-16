//! 실시간 연주와 악보 재생에서 같은 규칙으로 주법과 샘플 영역을 선택한다.
use crate::{mixer::Sound, project::*};
use std::{collections::HashMap, sync::mpsc::Sender};

/// 음을 누를 때 정해지는 발음 정보. 트랙은 페달·주법을 관리하고, 채널은
/// 믹서 출력을 정한다. 악기 미리듣기는 트랙 상태를 유지하면서 채널을 우회할 수 있다.
#[derive(Clone, Copy)]
pub struct NoteInput {
    pub id: u64,
    pub track: usize,
    pub channel: Option<usize>,
    pub instrument: usize,
    pub key: u8,
    pub strength: f32,
}

impl NoteInput {
    pub fn routed(id: u64, track: usize, instrument: usize, key: u8, strength: f32) -> Self {
        Self {
            id,
            track,
            channel: Some(track),
            instrument,
            key,
            strength,
        }
    }

    pub fn preview(id: u64, instrument: usize, key: u8, strength: f32) -> Self {
        Self {
            channel: None,
            ..Self::routed(id, 0, instrument, key, strength)
        }
    }
}

/// 악보의 주법과 피치 곡선은 실제 발음할 때까지 빌린다.
/// 실시간 연주는 키를 놓기 전까지 길이를 알 수 없다.
enum Origin<'a> {
    Live { beat: Option<f64>, audition: bool },
    Score(&'a Note),
}

#[derive(Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Controls {
    technique: u8,
    pedal: bool,
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Held {
    source: Option<input_zones::Device>,
    track: usize,
    key: u8,
    pressed: bool,
    instrument: usize,
    release: Vec<Sound>,
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Performance {
    controls: HashMap<usize, Controls>,
    lanes: HashMap<usize, crate::ensemble::Lane>,
    held: HashMap<u64, Held>,
    repeats: HashMap<(usize, usize, u8, u8), usize>,
    pub last_instrument: Option<usize>,
    pub last_regions: Vec<usize>,
}
impl Performance {
    pub(crate) fn prepare_ensemble(&mut self, project: &Project) {
        self.lanes = crate::ensemble::lanes(project);
    }
    pub fn technique(&self, track: usize) -> u8 {
        self.controls
            .get(&track)
            .copied()
            .unwrap_or_default()
            .technique
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn seek(&mut self) {
        self.held.retain(|id, _| *id < 1 << 60);
        self.controls.clear();
        self.repeats.clear();
    }
    pub fn control(
        &mut self,
        tracks: &[usize],
        param: MixParameter,
        percent: f32,
        tx: &Sender<Sound>,
    ) {
        for &track in tracks {
            let control = self.controls.entry(track).or_default();
            match param {
                MixParameter::Technique => control.technique = percent.round() as u8,
                MixParameter::Pedal => {
                    control.pedal = percent >= 50.;
                    if !control.pedal {
                        let keys: Vec<_> = self
                            .held
                            .iter()
                            .filter(|(_, h)| h.track == track && !h.pressed)
                            .map(|(id, _)| *id)
                            .collect();
                        for id in keys {
                            self.finish(id, tx);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    pub fn on(&mut self, project: &Project, input: NoteInput, tx: &Sender<Sound>) {
        self.live(project, input, None, false, tx);
    }

    pub fn live(
        &mut self,
        project: &Project,
        input: NoteInput,
        beat: Option<f64>,
        audition: bool,
        tx: &Sender<Sound>,
    ) {
        self.start(project, input, Origin::Live { beat, audition }, tx);
    }

    // 음높이·세기와 주법·피치 곡선을 반드시 같은 악보 음표에서 꺼낸다.
    pub(crate) fn scheduled(
        &mut self,
        project: &Project,
        id: u64,
        track: usize,
        instrument: usize,
        note: &Note,
        tx: &Sender<Sound>,
    ) {
        let input = NoteInput::routed(id, track, instrument, note.key, note.strength);
        self.start(project, input, Origin::Score(note), tx);
    }

    fn start(
        &mut self,
        project: &Project,
        input: NoteInput,
        origin: Origin<'_>,
        tx: &Sender<Sound>,
    ) {
        let NoteInput {
            id,
            track,
            channel,
            instrument,
            key,
            strength,
        } = input;
        let (timing, audition, articulation, pitch_curve) = match origin {
            Origin::Live { beat, audition } => {
                (beat.map(|at| (at, f64::INFINITY)), audition, None, None)
            }
            Origin::Score(note) => (
                Some((note.at, note.len)),
                false,
                note.articulation.as_ref(),
                note.pitch_curve.as_ref(),
            ),
        };
        let root = &project.patches[instrument];
        let technique = root.technique(self.technique(track));
        let base = channel
            .filter(|_| !audition)
            .and_then(|ch| project.tracks.get(ch)?.ensemble)
            .or(root.ensemble);
        let (at, len) = timing.unwrap_or_default();
        let lane = timing
            .filter(|_| !audition)
            .and_then(|_| self.lanes.get(&track));
        let end = if root.mode == PlayMode::Gate && root.regions.is_empty() {
            at + len
        } else {
            f64::INFINITY
        };
        let plan = crate::ensemble::Plan::new(base, lane, at, end);
        let prev = self
            .held
            .iter()
            .filter(|(_, h)| h.track == track && h.instrument == instrument && h.pressed)
            .max_by_key(|(id, _)| *id)
            .map(|(_, h)| h.key);
        let counter = self
            .repeats
            .entry((track, instrument, key, technique))
            .or_default();
        self.last_instrument = Some(instrument);
        self.last_regions.clear();
        let mut release = Vec::new();
        let mut section = Vec::new();
        let mut send = |target: usize, region: Option<&Region>, seat: u8| {
            let mut patch = project.patches[target].clone();
            patch.tone = root.tone.or(patch.tone);
            patch.macro_fx = root.macro_fx.or(patch.macro_fx);
            if instrument != target && root.soundfont.is_some() {
                patch.soundfont.clone_from(&root.soundfont);
            }
            if instrument != target
                && let Some(t) = &root.tracker
            {
                patch.tracker = Some(t.clone());
            }
            if instrument != target && root.fade_on_release.is_some() {
                patch.fade_on_release = root.fade_on_release;
                patch.release = root.release;
            }
            if let Some(r) = region {
                patch.gain *= r.gain;
                patch.dynamic = r.dynamic;
            }
            let on_release = region.is_some_and(|r| r.trigger == Trigger::Release);
            if on_release {
                patch.mode = PlayMode::OneShot;
                patch.fade_on_release = Some(false);
            }
            let sample = project.samples[patch.sample].clone();
            let cmd = Sound::On(Box::new(crate::mixer::NoteOn {
                member: plan.as_ref().map(|p| {
                    let mut member = crate::ensemble::Member::new(p, seat, track, *counter, key);
                    member.release = on_release;
                    Box::new(member)
                }),
                identity: (instrument, key),
                articulation: articulation.cloned(),
                pitch_curve: if on_release {
                    None
                } else {
                    pitch_curve.cloned()
                },
                id,
                channel,
                patch_id: target,
                patch,
                sample,
                key: project.played_key(instrument, key),
                velocity: strength,
            }));
            if on_release {
                release.push(cmd)
            } else if plan.is_some() {
                section.push(cmd)
            } else {
                let _ = tx.send(cmd);
            }
        };
        for seat in 0..plan.as_ref().map_or(1, |p| p.voices) {
            if root.regions.is_empty() {
                send(*root.keymap.get(&key).unwrap_or(&instrument), None, seat);
            } else {
                // 같은 강도·주법 안에서만 순번을 나눈다. 동시에 울려야 하는 레이어는 보존한다.
                let step = if plan.as_ref().is_some_and(|p| p.initial.settings.alternate) {
                    seat as usize
                } else {
                    0
                };
                for (index, r) in root.regions.iter().enumerate() {
                    if r.matches(key, strength, technique, counter.wrapping_add(step), prev) {
                        if !self.last_regions.contains(&index) {
                            self.last_regions.push(index);
                        }
                        send(r.target, Some(r), seat);
                    }
                }
            }
        }
        if !section.is_empty() {
            let _ = tx.send(Sound::Section(section));
        }
        if plan.is_some() && !release.is_empty() {
            release = vec![Sound::Section(release)];
        }
        *counter = counter.wrapping_add(1);
        self.held.insert(
            id,
            Held {
                source: None,
                track,
                key,
                pressed: true,
                instrument,
                release,
            },
        );
    }
    pub fn set_input_source(&mut self, id: u64, source: input_zones::Device) {
        if let Some(held) = self.held.get_mut(&id) {
            held.source = Some(source);
        }
    }

    // 다른 장치가 같은 채널의 페달을 밟은 상태에서도 사라진 장치의 잔음만 놓는다.
    pub fn release_source(&mut self, source: input_zones::Device, tx: &Sender<Sound>) {
        let voices: Vec<_> = self
            .held
            .iter()
            .filter(|(_, h)| h.source == Some(source))
            .map(|(&id, _)| id)
            .collect();
        for id in voices {
            self.finish(id, tx);
        }
    }
    pub fn finish_scheduled(&mut self, tx: &Sender<Sound>) {
        let scheduled: Vec<_> = self
            .held
            .keys()
            .copied()
            .filter(|id| *id >= 1 << 60)
            .collect();
        for id in scheduled {
            self.finish(id, tx);
        }
    }
    pub fn off(&mut self, id: u64, tx: &Sender<Sound>) {
        if let Some(h) = self.held.get_mut(&id) {
            h.pressed = false;
            if self.controls.get(&h.track).is_some_and(|c| c.pedal) {
                return;
            }
        }
        self.finish(id, tx);
    }
    fn finish(&mut self, id: u64, tx: &Sender<Sound>) {
        let _ = tx.send(Sound::Off(id));
        if let Some(h) = self.held.remove(&id) {
            for sound in h.release {
                let _ = tx.send(sound);
            }
        }
    }

    // 키를 놓을 때 비로소 시작할 레이어도 원래 샘플에 다시 연결한다.
    pub(crate) fn reconnect(&mut self, project: &Project) -> Option<()> {
        fn bind(events: &mut [Sound], p: &Project) -> Option<()> {
            for event in events {
                match event {
                    Sound::Section(notes) => bind(notes, p)?,
                    Sound::On(note) => note.sample = p.samples.get(note.patch.sample)?.clone(),
                    _ => return None,
                }
            }
            Some(())
        }
        for h in self.held.values_mut() {
            bind(&mut h.release, project)?;
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn score_and_preview_keep_their_own_routing_and_expression() {
        let mut p = Project::empty();
        let patch = p.add("test", 44100, vec![1; 128], 60, Family::Keys);
        let track = p.track("lead", patch);
        let note = Note {
            at: 2.,
            len: 1.,
            key: 64,
            strength: 0.7,
            patch: None,
            articulation: Some(crate::tracker::Articulation {
                offset: 32,
                ..Default::default()
            }),
            pitch_curve: Some(std::sync::Arc::new(vec![crate::pitch::Point {
                beat: 0.5,
                semitones: 3,
                easing: crate::spatial::Easing::Linear,
            }])),
        };
        let (tx, rx) = mpsc::channel();
        let mut perf = Performance::default();
        perf.scheduled(&p, 1, track, patch, &note, &tx);
        perf.on(&p, NoteInput::preview(2, patch, 60, 0.8), &tx);
        let Sound::On(score) = rx.try_recv().unwrap() else {
            panic!("악보 발음 누락")
        };
        assert_eq!(
            (score.id, score.channel, score.key, score.velocity),
            (1, Some(track), note.key, note.strength)
        );
        assert_eq!(score.articulation, note.articulation);
        assert_eq!(score.pitch_curve, note.pitch_curve);
        let Sound::On(preview) = rx.try_recv().unwrap() else {
            panic!("미리듣기 발음 누락")
        };
        assert_eq!((preview.id, preview.channel, preview.key), (2, None, 60));
        assert!(preview.articulation.is_none() && preview.pitch_curve.is_none());
    }

    #[test]
    fn unplug_releases_only_that_source_even_under_shared_pedal() {
        let p = Project::studio();
        let mut play = Performance::default();
        let (tx, rx) = mpsc::channel();
        let first = input_zones::Device::default();
        let second = input_zones::Device { number: 2, ..first };
        play.control(&[0], MixParameter::Pedal, 100., &tx);
        for (id, source) in [(1, first), (2, second)] {
            play.on(&p, NoteInput::routed(id, 0, 0, 60, 0.8), &tx);
            play.set_input_source(id, source);
            play.off(id, &tx);
        }
        play.release_source(first, &tx);
        assert!(play.held.contains_key(&2));
        assert!(!play.held.contains_key(&1));
        assert_eq!(
            rx.try_iter()
                .filter_map(|s| match s {
                    Sound::Off(id) => Some(id),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            [1]
        );
        play.control(&[0], MixParameter::Pedal, 0., &tx);
        assert!(play.held.is_empty());
    }
    #[test]
    fn layers_round_robin_legato_and_pedal_release_follow_each_performance() {
        let mut p = Project::studio();
        let mut regions = Vec::new();
        for (i, (t, seq)) in [
            (Trigger::First, [1, 2]),
            (Trigger::First, [2, 2]),
            (Trigger::Legato, [1, 1]),
            (Trigger::Release, [1, 1]),
        ]
        .into_iter()
        .enumerate()
        {
            let mut r = Region::new(i);
            r.sequence = seq;
            r.trigger = t;
            r.strength = [0.55, 1.];
            if t == Trigger::Legato {
                r.interval = Some(2);
            }
            regions.push(r);
        }
        p.patches[0].regions = regions;
        let (tx, rx) = mpsc::channel();
        let mut play = Performance::default();
        let ons = || {
            rx.try_iter()
                .filter_map(|s| match s {
                    Sound::On(note) => Some(note.patch_id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        play.on(&p, NoteInput::routed(1, 0, 0, 60, 0.8), &tx);
        assert_eq!(ons(), [0]);
        play.on(&p, NoteInput::routed(2, 0, 0, 62, 0.8), &tx);
        assert_eq!(ons(), [2]);
        play.control(&[0], MixParameter::Pedal, 100., &tx);
        play.off(1, &tx);
        play.off(2, &tx);
        assert!(rx.try_iter().next().is_none());
        play.control(&[0], MixParameter::Pedal, 0., &tx);
        assert_eq!(ons(), [3, 3]);
        play.on(&p, NoteInput::routed(3, 0, 0, 60, 0.6), &tx);
        assert_eq!(ons(), [1]);
        play.on(&p, NoteInput::routed(4, 1, 0, 60, 0.6), &tx);
        assert_eq!(ons(), [0]);
        play.on(&p, NoteInput::routed(5, 2, 0, 60, 0.4), &tx);
        assert!(ons().is_empty());
    }
}
