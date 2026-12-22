//! 실시간 입력을 곡의 박 위치로 바꿔 녹음한다.
//! 눌린 음과 예약된 키 해제를 따로 관리한다. 스냅으로 시작 박이 이동해도 키를 놓을 때까지 같은 음표를 추적해야 한다.

#[path = "overdub.rs"]
mod overdub;
use crate::{
    mixer::{ChannelMix, Sound},
    project::*,
};
use overdub::{Overdub, same_attack};
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::Sender,
};
/// 악보를 열 때 만드는 읽기 전용 인덱스. 노트 데이터는 프로젝트 한 곳에만 둔다.
pub(crate) struct NoteIndex {
    events: Vec<NotePosition>,
    pub(crate) boundaries: Vec<f64>,
    // 이 박을 지난 경우에만 앞 구간의 음원·변조 상태를 복원한다.
    replay_after: f64,
}

struct NotePosition {
    beat: f64,
    track: usize,
    note: usize,
}

impl NoteIndex {
    pub(crate) fn new(project: &Project) -> Self {
        let count = project.tracks.iter().map(|t| t.notes.len()).sum::<usize>();
        let mut notes = Vec::with_capacity(count);
        let mut boundaries = Vec::with_capacity(count * 2 + project.controls.len() + 1);
        boundaries.push(project.playback_end());
        let mut replay_after = if project.tracker_end.is_some() || project.has_ensemble() {
            0.
        } else {
            f64::INFINITY
        };
        // 같은 음표를 여러 번 읽지 않고 탐색과 재생 경계에 필요한 정보를 함께 모은다.
        for (track, channel) in project.tracks.iter().enumerate() {
            for (note, event) in channel.notes.iter().enumerate() {
                notes.push(NotePosition {
                    beat: event.at,
                    track,
                    note,
                });
                boundaries.extend([event.at, event.at + event.len]);
                if event.pitch_curve.is_some() {
                    replay_after = replay_after.min(event.at);
                }
            }
        }
        for (beat, action) in project.control_events() {
            boundaries.push(beat);
            // 점프가 있는 곡은 같은 박에 여러 연주 시점이 대응하므로 기존 직접 탐색을 유지한다.
            if matches!(action, Action::Jump { .. }) {
                replay_after = f64::INFINITY;
            }
        }
        // 같은 박은 채널·입력 순서로 비교한다. 트래커 중복음 처리 순서를 지키면서
        // 큰 곡에서도 정렬용 음표 배열을 하나 더 만들지 않는다.
        notes.sort_unstable_by(|a, b| {
            a.beat
                .total_cmp(&b.beat)
                .then_with(|| (a.track, a.note).cmp(&(b.track, b.note)))
        });
        boundaries.sort_unstable_by(f64::total_cmp);
        boundaries.dedup();
        Self {
            replay_after,
            events: notes,
            boundaries,
        }
    }

    pub(crate) fn needs_replay(&self, beat: f64) -> bool {
        beat > self.replay_after
    }

    // 같은 프레임의 이벤트가 버퍼 크기에 따른 누적 소수 오차로 한 샘플씩 어긋나지 않게 한다.
    fn snap_boundary(&self, beat: f64) -> f64 {
        let i = self.boundaries.partition_point(|&t| t < beat - 1e-9);
        self.boundaries
            .get(i)
            .copied()
            .filter(|&t| (t - beat).abs() < 1e-9)
            .unwrap_or(beat)
    }

    fn between(&self, start: f64, end: f64) -> impl Iterator<Item = &NotePosition> {
        let first = self.events.partition_point(|note| note.beat < start);
        self.events[first..]
            .iter()
            .take_while(move |note| note.beat < end)
    }
}

/// 다음 종료 박에 도달한 경우에만 울리는 음을 순회한다.
/// 같은 구간에서 여러 음을 놓을 때는 발음 순서를 유지해야 릴리스 샘플의 순서도 보존된다.
#[derive(serde::Serialize, serde::Deserialize)]
struct ScheduledReleases {
    notes: Vec<(f64, u64)>,
    earliest: f64,
}

impl Default for ScheduledReleases {
    fn default() -> Self {
        Self {
            notes: Vec::new(),
            earliest: f64::INFINITY,
        }
    }
}

impl ScheduledReleases {
    fn schedule(&mut self, end: f64, id: u64) {
        self.earliest = self.earliest.min(end);
        self.notes.push((end, id));
    }

    fn release_through(&mut self, beat: f64, mut release: impl FnMut(u64)) {
        if beat < self.earliest {
            return;
        }
        self.earliest = f64::INFINITY;
        self.notes.retain(|&(end, id)| {
            if end <= beat {
                release(id);
                false
            } else {
                self.earliest = self.earliest.min(end);
                true
            }
        });
    }

    fn clear(&mut self) {
        self.notes.clear();
        self.earliest = f64::INFINITY;
    }
}

struct HeldNote {
    latency_ms: u16,
    track: usize,
    key: u8,
    strength: f32,
    start: f64,
}

#[derive(Clone, Copy, Default)]
struct TakeGrid {
    origin: f64,
    step: Option<f64>,
}

impl TakeGrid {
    fn nearest(self, beat: f64) -> f64 {
        self.step.map_or(beat, |step| {
            self.origin + ((beat - self.origin) / step).round().max(0.) * step
        })
    }

    // 점프 위치를 넘어 반올림한 마지막 음은 점프 직전의 연주 가능한 칸에 둔다.
    fn clip_at_jump(self, note: &mut Note, end: f64) {
        if let Some(step) = self.step
            && note.at >= end
        {
            let last = (((end - self.origin) / step - 1e-9).ceil() - 1.).max(0.);
            note.at = self.origin + last * step;
        }
        note.len = note.len.min((end - note.at).max(0.));
    }
}

impl HeldNote {
    fn recorded(&self, end: f64, grid: TakeGrid) -> (usize, Note) {
        let start = grid.nearest(self.start);
        let length = (grid.nearest(end) - start).max(grid.step.unwrap_or(0.001));
        (
            self.track,
            Note {
                at: start,
                len: length,
                key: self.key,
                strength: self.strength,
                pitch_curve: None,
                articulation: None,
                patch: None,
            },
        )
    }
}

struct RecordedSegment {
    notes: Vec<(usize, Note)>,
    controls: Vec<Control>,
}

/// 재생을 시작할 때 채널 목록을 복제하지 않고 정렬에 필요한 박과 위치만 보관한다.
#[derive(serde::Serialize, serde::Deserialize)]
struct ScheduledCommand {
    beat: f64,
    index: usize,
}

impl ScheduledCommand {
    fn action<'a>(&self, project: &'a Project) -> &'a Action {
        let initial = &project.song_info.initial_controls;
        if let Some(action) = initial.get(self.index) {
            action
        } else {
            &project.controls[self.index - initial.len()].action
        }
    }
}

/// 재생 위치를 박 단위로 관리한다. 템포 변경과 점프가 있는 박에서 구간을 나누어 처리한다.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Transport {
    pub performance: crate::performance::Performance,
    pub beat: f64,
    pub playing: bool,
    pub record: bool,
    pub waiting_for_note: bool,
    pub armed: HashSet<usize>,
    live_controls: HashMap<(usize, MixParameter), f32>,
    #[serde(skip)]
    held: HashMap<u64, HeldNote>,
    scheduled: ScheduledReleases,
    visits: HashMap<usize, u16>,
    #[serde(skip)]
    captures: Vec<Control>,
    #[serde(skip)]
    segments: Vec<RecordedSegment>,
    #[serde(skip)]
    grid: TakeGrid,
    #[serde(skip)]
    take_tempos: Vec<(f64, f64)>,
    #[serde(skip)]
    captured: Vec<(usize, Note)>,
    rate: u32,
    tempo: f64,
    serial: u64,
    commands: Vec<ScheduledCommand>,
    next_control: usize,
    end: f64,
    effect_clock: bool,
    pub(crate) motion: crate::fx::MixAutomation,
    pub(crate) spatial: crate::spatial::Automation,
}
impl Default for Transport {
    fn default() -> Self {
        Self {
            live_controls: Default::default(),
            performance: Default::default(),
            beat: 0.,
            playing: false,
            record: false,
            waiting_for_note: false,
            armed: Default::default(),
            held: Default::default(),
            scheduled: ScheduledReleases::default(),
            visits: Default::default(),
            captures: vec![],
            segments: vec![],
            grid: TakeGrid::default(),
            take_tempos: Vec::new(),
            captured: vec![],
            rate: 48000,
            tempo: 120.,
            serial: 1 << 60,
            commands: Vec::new(),
            next_control: 0,
            end: 0.,
            effect_clock: false,
            motion: Default::default(),
            spatial: Default::default(),
        }
    }
}
impl Transport {
    pub fn set_recording_step(&mut self, step: Option<f64>) {
        if !self.record || self.waiting_for_note {
            self.grid.step = step.filter(|s| s.is_finite() && *s > 0.);
        }
    }

    pub fn recording_origin(&self) -> f64 {
        self.grid.origin
    }

    pub fn set_output_rate(&mut self, rate: u32) {
        self.rate = rate;
    }

    pub fn prepare_spatial(&mut self, project: &Project) {
        self.performance.prepare_ensemble(project);
        self.spatial = crate::spatial::Automation::new(project);
        self.motion = crate::fx::MixAutomation::new(project);
    }

    pub fn spatial_position(&self, project: &Project, track: usize) -> Option<[f32; 3]> {
        self.spatial.at(project, track, self.beat)
    }

    pub fn start(
        &mut self,
        project: &Project,
        record: bool,
        armed: HashSet<usize>,
        tx: &Sender<Sound>,
    ) {
        self.start_with_end(project, record, armed, project.playback_end(), tx);
    }

    // 편집 중에는 최신 악보를 사용한다. 고정된 악보를 재생할 때는 스템을 포함한
    // 전체 길이가 이미 결정되어 있으므로 재시작마다 모든 음표를 검사할 필요가 없다.
    pub(crate) fn start_with_end(
        &mut self,
        project: &Project,
        record: bool,
        armed: HashSet<usize>,
        end: f64,
        tx: &Sender<Sound>,
    ) {
        self.playing = true;
        self.record = record;
        self.waiting_for_note = record;
        self.armed = armed;
        self.held.clear();
        self.grid.origin = self.beat;
        self.segments.clear();
        self.captured.clear();
        self.captures.clear();
        self.visits.clear();
        self.performance.reset();
        self.commands = project
            .control_events()
            .enumerate()
            .map(|(index, (beat, _))| ScheduledCommand { beat, index })
            .collect();
        // 안정 정렬로 첫 박에서는 초기 명령이 타임라인 명령보다 먼저 적용된다.
        self.commands.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        self.effect_clock = project
            .control_events()
            .any(|(_, action)| action.is_effect())
            || project.song_info.console.automated();
        self.end = end;
        self.chase(project, tx);
        self.take_tempos.clear();
        if self.record {
            self.take_tempos.push((self.beat, self.tempo));
        }
        let had_spatial_motion = !self.spatial.is_empty();
        self.prepare_spatial(project);
        if had_spatial_motion || !self.spatial.is_empty() {
            let _ = tx.send(Sound::ClearAnimatedPositions);
        }
        self.update_spatial(project, tx);
        if record {
            self.record_live_controllers(tx);
        } else {
            let _ = tx.send(Sound::AlignMetronome(self.beat, Vec::new()));
        }
    }

    // 구간 시작 시점에 이미 눌린 페달이나 휠도 테이크의 첫 상태에 포함한다.
    fn record_live_controllers(&mut self, tx: &Sender<Sound>) {
        let current: Vec<_> = self
            .live_controls
            .iter()
            .filter(|((track, _), _)| self.armed.contains(track))
            .map(|(&key, &value)| (key, value))
            .collect();
        for ((track, parameter), percent) in current {
            self.controller(track, parameter, percent, tx);
        }
    }

    pub fn sync_effect_clock(&self, tx: &Sender<Sound>) {
        if self.effect_clock {
            let tempo = if self.waiting_for_note {
                0.
            } else {
                self.tempo
            };
            let _ = tx.send(Sound::EffectClock(self.beat, tempo));
        }
    }

    // 소리는 즉시 내고 기록 시각만 앞당긴다. 템포 경계를 역순으로 지나되 점프 전으로 넘어가지 않는다.
    fn capture_beat(&self, latency_ms: u16) -> f64 {
        if latency_ms == 0 {
            return self.beat;
        }
        let mut seconds = f64::from(latency_ms) / 1000.;
        let mut end = self.beat;
        for &(start, tempo) in self.take_tempos.iter().rev() {
            let span = (end - start) * 60. / tempo;
            if seconds <= span {
                return (end - seconds * tempo / 60.).max(start);
            }
            seconds -= span;
            end = start;
        }
        self.grid.origin
    }

    pub fn down(&mut self, id: u64, track: usize, key: u8, strength: f32) -> bool {
        self.down_with_latency(id, track, key, strength, 0)
    }
    pub fn down_with_latency(
        &mut self,
        id: u64,
        track: usize,
        key: u8,
        strength: f32,
        latency_ms: u16,
    ) -> bool {
        if self.record && self.armed.contains(&track) {
            let first = self.waiting_for_note;
            if self.waiting_for_note {
                self.waiting_for_note = false;
                // 대기 중 움직인 휠·페달은 첫 음과 같은 박에서 최종 상태만 기록한다.
                for (&(channel, parameter), &percent) in &self.live_controls {
                    if self.armed.contains(&channel) {
                        self.captures.push(Control {
                            beat: self.beat,
                            action: Action::Mix {
                                easing: crate::spatial::Easing::Jump,
                                tracks: vec![channel],
                                parameter,
                                percent,
                            },
                        });
                    }
                }
            }
            self.held.insert(
                id,
                HeldNote {
                    track,
                    key,
                    strength,
                    start: self.capture_beat(latency_ms),
                    latency_ms,
                },
            );
            return first;
        }
        false
    }

    pub fn up(&mut self, id: u64) {
        if let Some(held) = self.held.remove(&id) {
            self.captured
                .push(held.recorded(self.capture_beat(held.latency_ms), self.grid));
        }
    }
    /// 확정 전인 테이크도 타임라인의 음역 계산에 포함한다.
    pub fn recording_pitches(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        self.segments
            .iter()
            .flat_map(|s| &s.notes)
            .chain(&self.captured)
            .map(|(track, note)| (*track, note.key))
            .chain(self.held.values().map(|n| (n.track, n.key)))
    }

    /// 확정 전에도 정지 후와 같은 순서로 테이크를 합성한다.
    pub fn recording_preview(
        &self,
        track: usize,
        original: &[Note],
        from: f64,
        to: f64,
    ) -> Option<Vec<Note>> {
        if !self.record || self.waiting_for_note || !self.armed.contains(&track) {
            return None;
        }
        let visible = |n: &Note| n.at < to && n.at + n.len > from;
        let mut notes: Vec<_> = original.iter().filter(|n| visible(n)).cloned().collect();
        let mut overdub = Overdub::default();
        for (_, note) in self
            .segments
            .iter()
            .flat_map(|s| &s.notes)
            .chain(&self.captured)
            .filter(|(ch, _)| *ch == track)
        {
            overdub.insert(&mut notes, note.clone());
        }
        let mut held: Vec<_> = self.held.iter().filter(|(_, n)| n.track == track).collect();
        held.sort_unstable_by_key(|(id, _)| **id);
        for (_, note) in held {
            overdub.insert(
                &mut notes,
                note.recorded(self.capture_beat(note.latency_ms), self.grid)
                    .1,
            );
        }
        notes.retain(visible);
        Some(notes)
    }

    pub fn remove_track_controls(&mut self, id: usize) {
        self.live_controls = std::mem::take(&mut self.live_controls)
            .into_iter()
            .filter(|((t, _), _)| *t != id)
            .map(|((t, k), v)| ((if t > id { t - 1 } else { t }, k), v))
            .collect();
    }
    pub fn restore_live_mix(&self, tx: &Sender<Sound>) {
        for (&(track, parameter), &percent) in &self.live_controls {
            let _ = tx.send(Sound::Mix {
                tracks: vec![track],
                parameter,
                percent,
            });
        }
    }
    pub fn live_value(&self, track: usize, param: MixParameter) -> f32 {
        self.live_controls
            .get(&(track, param))
            .copied()
            .unwrap_or_else(|| param.initial())
    }
    pub fn controller(
        &mut self,
        track: usize,
        param: MixParameter,
        percent: f32,
        tx: &Sender<Sound>,
    ) {
        self.controller_with_latency(track, param, percent, 0, tx);
    }
    pub fn controller_with_latency(
        &mut self,
        track: usize,
        param: MixParameter,
        percent: f32,
        latency_ms: u16,
        tx: &Sender<Sound>,
    ) {
        self.live_controls.insert((track, param), percent);
        self.performance.control(&[track], param, percent, tx);
        let _ = tx.send(Sound::Mix {
            tracks: vec![track],
            parameter: param,
            percent,
        });
        if self.record && !self.waiting_for_note && self.armed.contains(&track) {
            self.captures.push(Control {
                beat: self.capture_beat(latency_ms),
                action: Action::Mix {
                    easing: crate::spatial::Easing::Jump,
                    tracks: vec![track],
                    parameter: param,
                    percent,
                },
            });
        }
    }
    fn close_segment(&mut self, stopping: bool) {
        // 점프를 가로지르는 긴 음은 각 녹음 구간의 경계에서 나눈다.
        let mut held: Vec<_> = self.held.iter().collect();
        held.sort_unstable_by_key(|(id, _)| **id);
        for (_, held) in held {
            if self.beat > held.start || stopping {
                self.captured
                    .push(held.recorded(self.capture_beat(held.latency_ms), self.grid));
            }
        }
        if !stopping {
            for (_, note) in &mut self.captured {
                self.grid.clip_at_jump(note, self.beat);
            }
            self.captured.retain(|(_, note)| note.len > 0.);
        }
        self.segments.push(RecordedSegment {
            notes: std::mem::take(&mut self.captured),
            controls: std::mem::take(&mut self.captures),
        });
    }

    fn jump(&mut self, project: &Project, target: f64, tx: &Sender<Sound>) {
        if self.record {
            self.close_segment(false);
            for held in self.held.values_mut() {
                held.start = target;
            }
        }
        self.scheduled.clear();
        let _ = tx.send(Sound::ClearScheduled);
        self.performance.seek();
        self.beat = target;
        self.grid.origin = target;
        let _ = tx.send(Sound::AlignMetronome(
            if self.record { 0. } else { target },
            Vec::new(),
        ));
        self.chase(project, tx);
        self.take_tempos.clear();
        if self.record {
            self.take_tempos.push((self.beat, self.tempo));
            self.record_live_controllers(tx);
        }
    }
    fn silence_scheduled(&mut self, tx: &Sender<Sound>) {
        self.release_through(f64::INFINITY, tx);
    }
    pub fn advance(&mut self, project: &Project, seconds: f64, tx: &Sender<Sound>) {
        self.advance_inner(project, seconds, tx, None);
    }
    pub(crate) fn set_playback_end(&mut self, end: f64) {
        self.end = end;
    }
    pub(crate) fn tempo(&self) -> f64 {
        self.tempo
    }
    pub(crate) fn advance_indexed(
        &mut self,
        project: &Project,
        index: &NoteIndex,
        seconds: f64,
        tx: &Sender<Sound>,
    ) {
        self.advance_inner(project, seconds, tx, Some(index));
    }

    /// 현재 박에서 만난 제어 명령을 원래 순서로 적용하고, 점프가 실행되면 즉시 목적지를 반환한다.
    pub(crate) fn apply_stage_start(&mut self, project: &Project, tx: &Sender<Sound>) {
        // 초기 템포·주법·패닝은 공연에서도 유효하다. 구간 이동은 장면 예약이 담당한다.
        for (_, action) in project.control_events().filter(|(at, _)| *at == 0.) {
            match action {
                Action::Tempo(bpm) => self.tempo = project.playback_tempo(*bpm, self.rate),
                Action::Mix {
                    tracks,
                    parameter,
                    percent,
                    ..
                } => {
                    self.performance.control(tracks, *parameter, *percent, tx);
                    let _ = tx.send(Sound::Mix {
                        tracks: tracks.clone(),
                        parameter: *parameter,
                        percent: *percent,
                    });
                }
                _ => {}
            }
        }
    }
    fn apply_controls(&mut self, project: &Project, tx: &Sender<Sound>) -> Option<f64> {
        let first = self.next_control;
        while let Some(c) = self.commands.get(self.next_control) {
            let idx = self.next_control;
            if c.beat > self.beat {
                break;
            }
            self.next_control += 1;
            match *c.action(project) {
                Action::Tempo(v) => {
                    self.tempo = project.playback_tempo(v, self.rate);
                    if self.record {
                        self.take_tempos.push((self.beat, self.tempo));
                    }
                    let _ = tx.send(Sound::Tempo(self.tempo));
                }
                Action::Mix {
                    ref tracks,
                    parameter,
                    percent,
                    ..
                } => {
                    let targets: Vec<_> = tracks
                        .iter()
                        .copied()
                        .filter(|t| {
                            !self.record
                                || !parameter.performance()
                                || !self.armed.contains(t)
                                || !self.live_controls.contains_key(&(*t, parameter))
                        })
                        .collect();
                    self.performance.control(&targets, parameter, percent, tx);
                    let _ = tx.send(Sound::Mix {
                        tracks: targets,
                        parameter,
                        percent,
                    });
                }
                Action::Jump { target, times } => {
                    let count = self.visits.entry(idx).or_default();
                    if *count < times {
                        *count += 1;
                        return Some(target);
                    }
                }
                Action::Ensemble { .. }
                | Action::Equalizer { .. }
                | Action::Compressor { .. }
                | Action::Delay { .. } => {}
                Action::Position { .. } => {}
            }
        }
        // 악보 시간과 효과 시계를 명령 경계에서 맞춘다. 중간 보간은 믹서에서 수행한다.
        if self.next_control != first {
            self.sync_effect_clock(tx);
        }
        None
    }

    fn advance_inner(
        &mut self,
        project: &Project,
        mut seconds: f64,
        tx: &Sender<Sound>,
        index: Option<&NoteIndex>,
    ) {
        if !self.playing || self.waiting_for_note {
            return;
        }
        // 한 콜백에서 같은 위치로 점프하는 곡이 오디오 장치를 무기한 점유하지 않게 한다.
        for _ in 0..512 {
            if seconds <= 0. {
                break;
            }
            if let Some(target) = self.apply_controls(project, tx) {
                self.jump(project, target, tx);
                continue;
            }
            let limit = self
                .commands
                .get(self.next_control)
                .map_or(f64::INFINITY, |c| c.beat);
            let to = self.beat + seconds * self.tempo / 60.;
            let to = index.map_or(to, |i| i.snap_boundary(to).max(self.beat));
            let end = to.min(limit);
            self.schedule_interval(project, index, end, tx);
            seconds = (to - end) * 60. / self.tempo;
            self.beat = end;
            if !self.record && self.beat >= self.end && end != limit {
                self.playing = false;
                self.silence_scheduled(tx);
                self.performance.finish_scheduled(tx);
                if project.tracker_end.is_some() {
                    let _ = tx.send(Sound::ClearScheduled);
                }
                let _ = tx.send(Sound::MixState(Vec::new()));
                break;
            }
        }
        self.update_spatial(project, tx);
    }

    pub(crate) fn update_spatial(&mut self, project: &Project, tx: &Sender<Sound>) {
        let beat = self.beat;
        if self.playing {
            self.motion.update(beat, |track, parameter, percent| {
                if self.record
                    && self.armed.contains(&track)
                    && self.live_controls.contains_key(&(track, parameter))
                {
                    return;
                }
                let _ = tx.send(Sound::Automated {
                    track,
                    parameter,
                    percent,
                });
            });
        }
        self.spatial.update(project, beat, |track, position| {
            let _ = tx.send(Sound::AnimatedPosition { track, position });
        });
    }
    /// 겹쳐 녹음할 때 현재 테이크가 같은 박·같은 음을 이미 냈으면 원래 음표의 중복 발음을 막는다.
    fn take_contains_attack(&self, track: usize, note: &Note) -> bool {
        self.held.values().any(|held| {
            held.track == track
                && held.key == note.key
                && (self.grid.nearest(held.start) - note.at).abs() < 1e-9
        }) || self
            .captured
            .iter()
            .any(|(channel, captured)| *channel == track && same_attack(captured, note))
    }

    fn schedule_interval(
        &mut self,
        project: &Project,
        index: Option<&NoteIndex>,
        end: f64,
        tx: &Sender<Sound>,
    ) {
        if let Some(index) = index {
            // 재생용 스냅숏에서는 채널별 검색이나 콜백 안의 임시 할당·정렬이 필요 없다.
            for event in index.between(self.beat, end) {
                self.start_note(
                    project,
                    event.track,
                    &project.tracks[event.track].notes[event.note],
                    tx,
                );
            }
        } else {
            // 편집 중에는 노트가 추가되거나 이동할 수 있으므로 매번 현재 프로젝트에서 읽는다.
            let mut due = Vec::new();
            for (track, channel) in project.tracks.iter().enumerate() {
                let overdubbing = self.record && self.armed.contains(&track);
                due.extend(
                    channel
                        .notes
                        .iter()
                        .filter(|n| n.at >= self.beat && n.at < end)
                        .filter(|note| !overdubbing || !self.take_contains_attack(track, note))
                        .map(|note| (track, note)),
                );
            }
            due.sort_by(|a, b| a.1.at.total_cmp(&b.1.at));
            for (track, note) in due {
                self.start_note(project, track, note, tx);
            }
        }
        self.release_through(end, tx);
    }

    fn start_note(&mut self, project: &Project, track: usize, note: &Note, tx: &Sender<Sound>) {
        // 같은 박에 끝나는 음을 먼저 놓아야 리트리거와 배타 그룹의 순서가 유지된다.
        self.release_through(note.at, tx);
        let channel = &project.tracks[track];
        // 고정 원본은 음소거한 동안 보이스를 만들지 않는다. 일반 음소거의 중간 복귀는 유지한다.
        if channel.mute
            && project
                .song_info
                .console
                .tracks
                .get(track)
                .is_some_and(|r| r.frozen_to.is_some())
        {
            return;
        }
        let patch = if channel.use_channel_patch {
            channel.patch
        } else {
            note.patch.unwrap_or(channel.patch)
        };
        self.serial += 1;
        self.performance
            .scheduled(project, self.serial, track, patch, note, tx);
        self.scheduled.schedule(note.at + note.len, self.serial);
    }

    fn release_through(&mut self, beat: f64, tx: &Sender<Sound>) {
        self.scheduled
            .release_through(beat, |id| self.performance.off(id, tx));
    }

    /// 탐색·점프 직전까지 누적된 템포와 채널 제어값을 복원한다.
    fn chase(&mut self, project: &Project, tx: &Sender<Sound>) {
        self.next_control = self.commands.partition_point(|c| c.beat < self.beat);
        let mut mix = vec![ChannelMix::default(); project.tracks.len()];
        self.tempo = project.playback_tempo(project.bpm, self.rate);
        for c in &self.commands[..self.next_control] {
            match *c.action(project) {
                Action::Tempo(v) => self.tempo = project.playback_tempo(v, self.rate),
                Action::Mix {
                    ref tracks,
                    parameter,
                    percent,
                    ..
                } => {
                    self.performance.control(tracks, parameter, percent, tx);
                    for &track in tracks {
                        mix[track].set(parameter, percent);
                    }
                }
                Action::Ensemble { .. }
                | Action::Equalizer { .. }
                | Action::Compressor { .. }
                | Action::Delay { .. } => {}
                Action::Jump { .. } | Action::Position { .. } => {}
            }
        }
        let _ = tx.send(Sound::Tempo(self.tempo));
        self.sync_effect_clock(tx);
        let _ = tx.send(Sound::MixState(mix));
    }
    /// 테이크를 프로젝트에 합치고 라이브 입력 상태를 비운다.
    pub fn stop(&mut self, project: &mut Project, tx: &Sender<Sound>) {
        if self.record && !self.waiting_for_note {
            self.close_segment(true);
            let mut takes = HashMap::<usize, Overdub>::new();
            for segment in self.segments.drain(..) {
                for control in segment.controls {
                    // 이전 테이크의 자동화는 같은 위치의 같은 파라미터를 다시 기록했을 때만 갱신한다.
                    if let Action::Mix {
                        parameter, tracks, ..
                    } = &control.action
                    {
                        project.controls.retain_mut(|previous| {
                            if (previous.beat - control.beat).abs() < 1e-9
                                && let Action::Mix {
                                    parameter: old,
                                    tracks: targets,
                                    ..
                                } = &mut previous.action
                                && old == parameter
                            {
                                targets.retain(|track| !tracks.contains(track));
                                !targets.is_empty()
                            } else {
                                true
                            }
                        });
                    }
                    project.controls.push(control);
                }
                for (track, note) in segment.notes {
                    takes
                        .entry(track)
                        .or_default()
                        .insert(&mut project.tracks[track].notes, note);
                }
            }
        }
        self.playing = false;
        self.record = false;
        self.waiting_for_note = false;
        self.held.clear();
        self.silence_scheduled(tx);
        self.performance.reset();
        self.spatial.invalidate();
        let _ = tx.send(Sound::Clear);
        let _ = tx.send(Sound::MixState(Vec::new()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn latency_corrects_both_edges_and_controls_across_tempo_changes() {
        let mut p = Project::studio();
        p.bpm = 120.;
        p.controls.push(Control {
            beat: 1.,
            action: Action::Tempo(60.),
        });
        let (tx, _) = mpsc::channel();
        let mut tr = Transport::default();
        tr.start(&p, true, HashSet::from([0, 1]), &tx);
        tr.down_with_latency(1, 0, 60, 0.8, 100);
        tr.advance(&p, 0.55, &tx);
        tr.up(1);
        tr.down_with_latency(2, 0, 64, 0.8, 100);
        tr.down_with_latency(3, 1, 65, 0.8, 0);
        tr.controller_with_latency(0, MixParameter::Wheel, 33., 100, &tx);
        tr.advance(&p, 0.3, &tx);
        tr.up(2);
        tr.up(3);
        tr.stop(&mut p, &tx);
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-8, "{a} != {b}");
        near(p.tracks[0].notes[0].at, 0.);
        near(p.tracks[0].notes[0].len, 0.9);
        near(p.tracks[0].notes[1].at, 0.9);
        near(p.tracks[0].notes[1].len, 0.35);
        near(p.tracks[1].notes[0].at, 1.05);
        near(
            p.controls
                .iter()
                .find(|c| matches!(c.action, Action::Mix { .. }))
                .unwrap()
                .beat,
            0.9,
        );
    }

    #[test]
    fn latency_precedes_snapping_and_never_crosses_jump_origin() {
        let mut p = Project::studio();
        p.bpm = 120.;
        let (tx, _) = mpsc::channel();
        let mut tr = Transport::default();
        tr.set_recording_step(Some(0.25));
        tr.start(&p, true, HashSet::from([0]), &tx);
        tr.down(1, 0, 60, 0.8);
        tr.advance(&p, 0.23, &tx);
        tr.down_with_latency(2, 0, 62, 0.8, 100);
        tr.advance(&p, 0.25, &tx);
        tr.up(2);
        tr.up(1);
        tr.jump(&p, 8., &tx);
        tr.advance(&p, 0.01, &tx);
        assert_eq!(tr.capture_beat(500), 8.);
        tr.stop(&mut p, &tx);
        let note = p.tracks[0].notes.iter().find(|n| n.key == 62).unwrap();
        assert_eq!((note.at, note.len), (0.25, 0.5));
    }
    #[test]
    fn scheduled_releases_keep_onset_order_and_reset_the_next_deadline() {
        let mut releases = ScheduledReleases::default();
        let mut released = Vec::new();
        for (end, id) in [(8., 1), (4., 2), (3., 3), (4., 4)] {
            releases.schedule(end, id);
        }
        releases.release_through(2., |id| released.push(id));
        assert!(released.is_empty());
        releases.release_through(4., |id| released.push(id));
        assert_eq!(released, [2, 3, 4]);
        assert_eq!(releases.earliest, 8.);

        releases.schedule(5., 5);
        releases.release_through(5., |id| released.push(id));
        releases.clear(); // 점프 이전의 긴 음은 새 구간으로 넘어가지 않는다.
        releases.schedule(1., 6);
        releases.release_through(f64::INFINITY, |id| released.push(id));
        assert_eq!(released, [2, 3, 4, 5, 6]);
        assert!(releases.earliest.is_infinite());
    }

    #[test]
    fn snapped_attacks_releases_and_short_taps_match_the_preview_from_a_fractional_start() {
        let mut p = Project::studio();
        p.bpm = 60.;
        let mut tr = Transport {
            beat: 3.125,
            ..Default::default()
        };
        let (tx, _) = mpsc::channel();
        tr.set_recording_step(Some(0.25));
        tr.start(&p, true, HashSet::from([0, 1]), &tx);
        tr.advance(&p, 3., &tx);
        assert!(tr.down(1, 0, 60, 0.8));
        tr.advance(&p, 0.08, &tx);
        tr.up(1);
        tr.advance(&p, 0.19, &tx);
        assert!(!tr.down(2, 1, 62, 0.7));
        tr.advance(&p, 0.39, &tx);
        tr.up(2);
        tr.advance(&p, 0.28, &tx);
        tr.down(3, 0, 64, 0.6);
        let times = |notes: &[Note]| {
            notes
                .iter()
                .map(|n| (n.key, n.at, n.len))
                .collect::<Vec<_>>()
        };
        let shown = times(&tr.recording_preview(0, &[], 0., 8.).unwrap());
        assert_eq!(shown, [(60, 3.125, 0.25), (64, 4.125, 0.25)]);
        tr.stop(&mut p, &tx);
        assert_eq!(times(&p.tracks[0].notes), shown);
        assert_eq!(times(&p.tracks[1].notes), [(62, 3.375, 0.5)]);
        tr.set_recording_step(None);
        tr.beat = 5.;
        tr.start(&p, true, HashSet::from([1]), &tx);
        tr.down(4, 1, 72, 0.5);
        tr.advance(&p, 0.093, &tx);
        tr.up(4);
        tr.stop(&mut p, &tx);
        assert!((p.tracks[1].notes.last().unwrap().len - 0.093).abs() < 1e-9);
    }

    #[test]
    fn rounded_notes_do_not_cross_jump_boundaries_or_erase_other_channels_past_stop() {
        let mut p = Project::studio();
        p.bpm = 60.;
        p.controls = vec![Control {
            beat: 1.9,
            action: Action::Jump {
                target: 6.,
                times: 1,
            },
        }];
        let old = Note {
            at: 6.4,
            len: 0.3,
            key: 40,
            strength: 0.8,
            pitch_curve: None,
            articulation: None,
            patch: None,
        };
        p.tracks[0].notes.push(old.clone());
        p.tracks[1].notes.push(old);
        let (tx, _) = mpsc::channel();
        let mut tr = Transport::default();
        tr.set_recording_step(Some(0.5));
        tr.start(&p, true, HashSet::from([0, 1]), &tx);
        tr.down(1, 0, 60, 0.8);
        tr.up(1);
        tr.advance(&p, 1.89, &tx);
        tr.down(2, 0, 64, 0.7);
        tr.advance(&p, 0.05, &tx);
        tr.up(2);
        tr.stop(&mut p, &tx);
        let notes = &p.tracks[0].notes;
        assert!(
            notes
                .iter()
                .any(|n| n.at == 1.5 && (n.at + n.len - 1.9).abs() < 1e-9)
        );
        assert!(
            notes
                .iter()
                .any(|n| n.key == 64 && n.at == 6. && n.len == 0.5)
        );
        assert!(
            notes
                .iter()
                .any(|n| n.key == 40 && n.at == 6.4 && n.len == 0.3)
        );
        assert_eq!(p.tracks[1].notes[0].at, 6.4);
    }

    #[test]
    fn waiting_cannot_erase_notes_and_only_an_armed_note_starts_the_clock() {
        let mut p = Project::studio();
        p.bpm = 60.;
        p.tracks[0].notes.push(Note {
            at: 4.,
            len: 2.,
            key: 45,
            strength: 0.8,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
        let (tx, _) = mpsc::channel();
        let mut tr = Transport {
            beat: 4.,
            ..Default::default()
        };
        tr.start(&p, true, HashSet::from([0]), &tx);
        tr.controller(0, MixParameter::Wheel, 40., &tx);
        tr.down(1, 1, 60, 0.8);
        tr.up(1);
        tr.advance(&p, 6., &tx);
        assert!(tr.waiting_for_note);
        assert_eq!(tr.beat, 4.);
        assert!(
            tr.recording_preview(0, &p.tracks[0].notes, 0., 8.)
                .is_none()
        );
        tr.stop(&mut p, &tx);
        assert!(p.controls.is_empty());
        assert_eq!(p.tracks[0].notes[0].len, 2.);

        tr.start(&p, true, HashSet::from([0, 1]), &tx);
        tr.advance(&p, 30., &tx);
        tr.down(2, 0, 106, 0.7);
        let preview = |t: &Transport, track| {
            t.recording_preview(track, &p.tracks[track].notes, 0., 8.)
                .unwrap()
                .into_iter()
                .map(|n| (n.at, n.len, n.key))
                .collect::<Vec<_>>()
        };
        assert!(preview(&tr, 0).contains(&(4., 0.001, 106)));
        tr.advance(&p, 0.5, &tx);
        tr.down(3, 1, 32, 0.9);
        tr.advance(&p, 0.5, &tx);
        tr.up(2);
        assert!(preview(&tr, 0).contains(&(4., 1., 106)));
        assert!(preview(&tr, 1).contains(&(4.5, 0.5, 32)));
        assert!(tr.recording_pitches().any(|pair| pair == (0, 106)));
        let committed = [preview(&tr, 0), preview(&tr, 1)];
        tr.stop(&mut p, &tx);
        for (track, expected) in p.tracks.iter().zip(committed) {
            assert_eq!(
                track
                    .notes
                    .iter()
                    .map(|n| (n.at, n.len, n.key))
                    .collect::<Vec<_>>(),
                expected
            );
        }
        assert_eq!(p.controls.len(), 1);
        assert_eq!(p.controls[0].beat, 4.);
    }

    #[test]
    fn overdub_keeps_existing_chords_rests_and_untouched_controller_events() {
        let mut project = Project::studio();
        project.bpm = 60.;
        let note = |at, len, key| Note {
            at,
            len,
            key,
            strength: 0.5,
            pitch_curve: None,
            articulation: None,
            patch: None,
        };
        project.tracks[0].notes = vec![note(0., 2., 60), note(0., 2., 64), note(1., 1., 65)];
        project.controls.push(Control {
            beat: 1.,
            action: Action::Mix {
                easing: crate::spatial::Easing::Jump,
                tracks: vec![0, 1],
                parameter: MixParameter::Wheel,
                percent: 37.,
            },
        });
        let (tx, _) = mpsc::channel();
        let mut transport = Transport::default();
        transport.start(&project, true, HashSet::from([0]), &tx);
        transport.down(1, 0, 60, 0.8);
        transport.down(2, 0, 67, 0.9);
        transport.advance(&project, 0.5, &tx);
        transport.up(1);
        transport.up(2);
        transport.advance(&project, 1.5, &tx);
        let shown = transport
            .recording_preview(0, &project.tracks[0].notes, 0., 4.)
            .unwrap();
        transport.stop(&mut project, &tx);
        let summary = |notes: &[Note]| {
            notes
                .iter()
                .map(|n| (n.at, n.len, n.key))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            summary(&shown),
            [(0., 0.5, 60), (0., 2., 64), (1., 1., 65), (0., 0.5, 67)]
        );
        assert_eq!(summary(&project.tracks[0].notes), summary(&shown));
        assert_eq!(project.controls.len(), 1);
        assert!(matches!(&project.controls[0].action,
            Action::Mix { tracks, parameter: MixParameter::Wheel, percent: 37., .. } if tracks == &[0, 1]));
    }

    #[test]
    fn held_note_preview_merges_the_same_attack_after_a_backward_jump() {
        let mut p = Project::studio();
        p.bpm = 60.;
        p.controls = vec![Control {
            beat: 2.,
            action: Action::Jump {
                target: 0.,
                times: 1,
            },
        }];
        let (tx, _) = mpsc::channel();
        let mut tr = Transport::default();
        tr.start(&p, true, HashSet::from([0]), &tx);
        tr.down(1, 0, 40, 0.8);
        tr.advance(&p, 2.5, &tx);
        assert_eq!(tr.beat, 0.5);
        let intervals = |notes: &[Note]| {
            let mut result = notes.iter().map(|n| (n.at, n.len)).collect::<Vec<_>>();
            result.sort_by(|a, b| a.0.total_cmp(&b.0));
            result
        };
        let shown = tr.recording_preview(0, &[], 0., 4.).unwrap();
        assert_eq!(intervals(&shown), [(0., 0.5)]);
        tr.stop(&mut p, &tx);
        assert_eq!(intervals(&p.tracks[0].notes), intervals(&shown));
    }

    #[test]
    fn indexed_windows_preserve_ties_boundaries_and_backward_jumps() {
        let mut project = Project::studio();
        let note = |at, key| Note {
            at,
            key,
            len: 0.5,
            strength: 0.8,
            patch: None,
            pitch_curve: None,
            articulation: None,
        };
        project.tracks[0].notes = vec![note(1., 67), note(0., 60), note(1., 64)];
        project.tracks[1].notes = vec![note(1., 62), note(0.5, 65)];
        let index = NoteIndex::new(&project);
        let keys = |a, b| {
            index
                .between(a, b)
                .map(|entry| {
                    (
                        entry.track,
                        project.tracks[entry.track].notes[entry.note].key,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(0., 1.), [(0, 60), (1, 65)]);
        assert_eq!(keys(1., 1.5), [(0, 67), (0, 64), (1, 62)]);
        assert!(keys(1., 1.).is_empty());
        assert_eq!(keys(0.5, 1.), [(1, 65)]);
        assert!(!index.needs_replay(10.));
        project.tracks[0].notes[0].pitch_curve =
            Some(std::sync::Arc::new(vec![crate::pitch::Point {
                beat: 1.,
                semitones: 4,
                easing: crate::spatial::Easing::Ease,
            }]));
        let pitched = NoteIndex::new(&project);
        assert!(!pitched.needs_replay(1.));
        assert!(pitched.needs_replay(1.01));
        project.controls.push(Control {
            beat: 3.,
            action: Action::Jump {
                target: 0.,
                times: 1,
            },
        });
        assert!(!NoteIndex::new(&project).needs_replay(2.));
    }

    #[test]
    fn recorded_strength_and_controllers_survive_replacing_a_take() {
        let mut p = Project::studio();
        let mut tr = Transport::default();
        let (tx, _rx) = mpsc::channel();
        tr.controller(0, MixParameter::Technique, 2., &tx);
        tr.start(&p, true, HashSet::from([0]), &tx);
        tr.down(123, 0, 60, 0.8123456);
        tr.advance(&p, 0.1, &tx);
        tr.controller(0, MixParameter::Expression, 37.182, &tx);
        for param in [
            MixParameter::Pressure,
            MixParameter::Wheel,
            MixParameter::Bend,
            MixParameter::Brightness,
        ] {
            tr.controller(0, param, 67.125, &tx);
        }
        tr.up(123);
        tr.stop(&mut p, &tx);
        assert_eq!(p.tracks[0].notes[0].strength, 0.8123456);
        assert!(p.controls.iter().any(|c| matches!(
            c.action,
            Action::Mix {
                parameter: MixParameter::Technique,
                percent: 2.,
                ..
            }
        )));
        let path = tempfile::tempdir().unwrap();
        let file = path.path().join("take.amm");
        p.save(&file).unwrap();
        let loaded = Project::open(&file).unwrap();
        for param in [
            MixParameter::Pressure,
            MixParameter::Wheel,
            MixParameter::Bend,
            MixParameter::Brightness,
        ] {
            assert!(loaded.controls.iter().any(|c| c.beat>0. && matches!(c.action,Action::Mix {parameter,percent:67.125,..} if parameter==param)));
        }
        let mut playback = Transport::default();
        let (play_tx, play_rx) = mpsc::channel();
        playback.start(&loaded, false, HashSet::new(), &play_tx);
        playback.advance(&loaded, 0.11, &play_tx);
        let sent: HashSet<_> = play_rx
            .try_iter()
            .filter_map(|event| match event {
                Sound::Mix {
                    tracks,
                    parameter,
                    percent: 67.125,
                } if tracks == [0] => Some(parameter),
                _ => None,
            })
            .collect();
        assert_eq!(
            sent,
            HashSet::from([
                MixParameter::Pressure,
                MixParameter::Wheel,
                MixParameter::Brightness,
                MixParameter::Bend
            ])
        );
        tr.beat = 2.;
        tr.start(&loaded, false, HashSet::new(), &tx);
        assert_eq!(tr.performance.technique(0), 2);
        assert!(loaded.controls.iter().any(|c|matches!(c.action,Action::Mix{parameter:MixParameter::Expression,percent,..} if percent==37.182)));
    }

    #[test]
    fn seek_and_backward_jump_restore_channel_mix_without_changing_faders() {
        let mut p = Project::studio();
        p.bpm = 60.;
        let volume = |beat, percent| Control {
            beat,
            action: Action::Mix {
                easing: crate::spatial::Easing::Jump,
                tracks: vec![1, 3],
                parameter: MixParameter::Volume,
                percent,
            },
        };
        p.controls = vec![
            volume(2., 30.),
            volume(0., 70.),
            Control {
                beat: 3.,
                action: Action::Jump {
                    target: 1.,
                    times: 1,
                },
            },
        ];
        let mut transport = Transport {
            beat: 2.5,
            ..Default::default()
        };
        let (tx, rx) = mpsc::channel();
        transport.start(&p, false, HashSet::new(), &tx);
        transport.advance(&p, 0.75, &tx);
        assert_eq!(transport.beat, 1.25);
        let states: Vec<_> = rx
            .try_iter()
            .filter_map(|m| match m {
                Sound::MixState(s) => Some(s),
                _ => None,
            })
            .collect();
        let mut expected = ChannelMix::default();
        expected.set(MixParameter::Volume, 30.);
        assert_eq!(
            states[0],
            [
                ChannelMix::default(),
                expected,
                ChannelMix::default(),
                expected
            ]
        );
        expected.set(MixParameter::Volume, 70.);
        assert_eq!(
            states[1],
            [
                ChannelMix::default(),
                expected,
                ChannelMix::default(),
                expected
            ]
        );
        transport.advance(&p, 1., &tx);
        let commands: Vec<_> = rx
            .try_iter()
            .filter_map(|cmd| match cmd {
                Sound::Mix {
                    tracks,
                    parameter: MixParameter::Volume,
                    percent,
                } => Some((tracks, percent)),
                _ => None,
            })
            .collect();
        assert_eq!(commands, [(vec![1, 3], 30.)]);
        assert_eq!(p.tracks[1].volume, 100);
        transport.stop(&mut p, &tx);
        assert!(
            rx.try_iter()
                .any(|s| matches!(s,Sound::MixState(v) if v.is_empty()))
        );
    }
}
