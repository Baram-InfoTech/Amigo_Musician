//! 라이브와 게임은 같은 박 시계에서 실행한다. UI에서 받은 시각 대신 아직 렌더하지
//! 않은 첫 프레임을 기준으로 경계를 정한다. 일반 악보는 이 경로를 거치지 않는다.
use crate::{Player, mixer::Sound, project::Project, spatial::Easing};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub track: usize,
    pub start: f64,
    pub beats: f64,
    pub repeat: bool,
    pub gain: f32,
    pub pan: f32,
    /// 0이면 항상 연주. 값이 클수록 높은 긴장도에서 들어오는 레이어다.
    pub threshold: f32,
}
impl Clip {
    pub fn range(track: usize, start: f64, beats: f64) -> Self {
        Self {
            track,
            start,
            beats,
            repeat: true,
            gain: 1.,
            pan: 0.,
            threshold: 0.,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub clips: Vec<Clip>,
    pub fade: f64,
    pub easing: Easing,
    pub follow: Option<usize>,
    pub cycles: u16,
    #[serde(default)]
    pub equal_power: bool,
    #[serde(default)]
    pub alternate: Option<(f32, usize)>,
}
impl Scene {
    pub fn new(name: String) -> Self {
        Self {
            name,
            clips: vec![],
            fade: 0.,
            easing: Easing::EaseInOut,
            follow: None,
            cycles: 1,
            equal_power: false,
            alternate: None,
        }
    }
    pub fn duration(&self) -> f64 {
        self.clips.iter().map(|c| c.beats).fold(0., f64::max)
    }
    pub fn cell(&self, track: usize) -> Option<&Clip> {
        self.clips.iter().find(|c| c.track == track)
    }
}
pub fn valid(scenes: &[Scene], tracks: usize) -> bool {
    scenes.len() <= 1024
        && scenes.iter().all(|s| {
            let mut set = std::collections::HashSet::new();
            !s.name.trim().is_empty()
                && s.name.len() <= 512
                && (0.0..=1024.).contains(&s.fade)
                && s.cycles > 0
                && s.alternate
                    .is_none_or(|(min, i)| (0.0..=1.).contains(&min) && i < scenes.len())
                && s.follow.is_none_or(|i| i < scenes.len())
                && s.clips.iter().all(|c| {
                    c.track < tracks
                        && set.insert(c.track)
                        && (0.0..=1e8).contains(&c.start)
                        && (1. / 64.0..=1e6).contains(&c.beats)
                        && (0.0..=2.).contains(&c.gain)
                        && (-1.0..=1.).contains(&c.pan)
                        && (0.0..=1.).contains(&c.threshold)
                })
        })
}
#[derive(Clone, Copy, Debug)]
pub enum Request {
    Launch {
        scene: Option<usize>,
        track: Option<usize>,
        grid: f64,
        stinger: bool,
    },
    Control {
        track: Option<usize>,
        kind: i32,
        value: f32,
        beats: f64,
        easing: Easing,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct Adjustment {
    pub at: f64,
    pub track: Option<usize>,
    pub kind: i32,
    pub value: f32,
    pub beats: f64,
    pub easing: Easing,
}
#[derive(Clone, Copy, Debug)]
pub struct Notice {
    pub at: f64,
    pub scene: Option<usize>,
    pub track: Option<usize>,
    pub stinger: bool,
    pub queued: bool,
}
pub struct Remote {
    pub requests: SyncSender<Request>,
    pub changes: Receiver<Adjustment>,
    pub events: Receiver<Notice>,
}
pub struct Ports {
    requests: Receiver<Request>,
    changes: Sender<Adjustment>,
    events: Sender<Notice>,
}
pub fn bridge() -> (Remote, Ports) {
    let (tx, requests) = mpsc::sync_channel(256);
    let (events, rx) = mpsc::channel();
    let (send, changes) = mpsc::channel();
    (
        Remote {
            requests: tx,
            events: rx,
            changes,
        },
        Ports {
            requests,
            events,
            changes: send,
        },
    )
}

#[derive(Default, Debug, Clone, Copy)]
struct Ramp {
    start: f64,
    len: f64,
    from: f32,
    to: f32,
    curve: Easing,
}
impl Ramp {
    fn constant(value: f32) -> Self {
        Self {
            to: value,
            from: value,
            ..Default::default()
        }
    }
    fn at(self, b: f64) -> f32 {
        if b >= self.start + self.len {
            return self.to;
        }
        let t = ((b - self.start) / self.len).clamp(0., 1.) as f32;
        self.from + (self.to - self.from) * self.curve.amount(t)
    }
    fn change(&mut self, b: f64, to: f32, len: f64, curve: Easing) {
        *self = Self {
            start: b,
            len,
            from: self.at(b),
            to,
            curve,
        };
    }
}

struct Layer {
    last: Option<[f32; 2]>,
    filter: Option<Ramp>,
    last_filter: Option<f32>,
    fx: [Option<Ramp>; 4],
    xyz: Option<[Ramp; 3]>,
    cell: Option<(usize, usize, f64)>,
    level: Ramp,
    pan: Ramp,
    mute: bool,
    solo: bool,
    patch: Option<usize>,
    intensity: Ramp,
}
impl Default for Layer {
    fn default() -> Self {
        Self {
            last: None,
            filter: None,
            last_filter: None,
            fx: [None; 4],
            xyz: None,
            cell: None,
            level: Ramp::constant(1.),
            pan: Default::default(),
            mute: false,
            solo: false,
            patch: None,
            intensity: Ramp::constant(1.),
        }
    }
}
struct Run {
    scene: usize,
    clip: usize,
    stinger: bool,
    track: usize,
    origin: f64,
    index: usize,
    first: usize,
    end: usize,
    once: bool,
}
struct Pending {
    at: f64,
    scene: Option<usize>,
    track: Option<usize>,
    stinger: bool,
}
#[derive(Default)]
pub(super) struct Stage {
    events: std::collections::VecDeque<(i32, i32, f64)>,
    last_beat: Option<i32>,
    last_tempo: Option<f64>,
    ports: Option<Ports>,
    pending: Vec<Pending>,
    running: Vec<Run>,
    releases: Vec<(f64, u64)>,
    layers: Vec<Layer>,
    serial: u64,
    scene: Option<usize>,
    follow: Option<(f64, usize)>,
    pub(super) active: bool,
    tempo: Ramp,
}
const EPS: f64 = 1e-9;
fn boundary(now: f64, grid: f64) -> f64 {
    if grid <= 0. {
        now
    } else {
        (((now - EPS) / grid).ceil() * grid).max(now)
    }
}
impl Request {
    fn valid(self, p: &Project) -> bool {
        let track = match self {
            Self::Launch {
                scene,
                track,
                grid,
                stinger,
            } => {
                if !(grid == -1. || (0.0..=1024.).contains(&grid)) || (stinger && scene.is_none()) {
                    return false;
                }
                if let Some(i) = scene
                    && !p.song_info.scenes.get(i).is_some_and(|s| {
                        !s.clips.is_empty() && track.is_none_or(|t| s.cell(t).is_some())
                    })
                {
                    return false;
                }
                track
            }
            Self::Control {
                track,
                kind,
                value,
                beats,
                ..
            } => {
                if !(0.0..=1024.).contains(&beats)
                    || !value.is_finite()
                    || !match kind {
                        0 => (0.0..=2.).contains(&value),
                        1 => (-1.0..=1.).contains(&value),
                        2..=4 | 6 => (0.0..=1.).contains(&value),
                        5 => true,
                        7 => (20.0..=400.).contains(&value),
                        8 => {
                            value >= 0. && value.fract() == 0. && (value as usize) < p.patches.len()
                        }
                        9 => (-12.0..=12.).contains(&value),
                        10 => (1.0..=20.).contains(&value),
                        11 | 12 => (0.0..=1.).contains(&value),
                        13 => value.fract() == 0. && (0.0..=127.).contains(&value),
                        14..=16 => (-1.0..=1.).contains(&value),
                        _ => false,
                    }
                {
                    return false;
                }
                track
            }
        };
        track.is_none_or(|i| i < p.tracks.len())
    }
}
impl Player {
    pub fn poll_event(&mut self) -> Option<(i32, i32, f64)> {
        self.stage.events.pop_front()
    }
    pub(crate) fn set_stage_position(&mut self, track: usize, pos: [f32; 3]) {
        if self.stage.layers.is_empty() {
            self.stage
                .layers
                .resize_with(self.project.tracks.len(), Layer::default);
        }
        self.stage.layers[track].xyz = Some(pos.map(Ramp::constant));
        // 일반 플레이어의 수동 위치 해제 규칙과 달리 게임은 고정 배치 채널도 움직인다.
        self.mixer.set_position_override(track, Some(pos));
    }
    pub(super) fn reset_stage(&mut self) {
        for (i, l) in self.stage.layers.iter().enumerate() {
            if l.xyz.is_some() {
                self.mixer.set_position_override(i, None);
            }
        }
        self.stage = Stage::default();
        self.mixer.stage_levels.clear();
    }
    pub fn connect_stage(&mut self, ports: Ports) {
        self.stage.ports = Some(ports);
    }
    pub fn current_scene(&self) -> Option<usize> {
        self.stage.scene
    }
    pub fn stage_request(&mut self, r: Request) -> bool {
        if !r.valid(&self.project) {
            return false;
        }
        let now = self.transport.beat;
        let s = &mut self.stage;
        if s.layers.is_empty() {
            s.layers
                .resize_with(self.project.tracks.len(), Layer::default);
        }
        match r {
            Request::Launch {
                scene,
                track,
                grid,
                stinger,
            } => {
                if s.pending.len() >= 512
                    || (stinger && s.running.len() >= self.project.tracks.len() * 4)
                {
                    return false;
                }
                let mut at = boundary(now, grid);
                if grid < 0. {
                    for run in &s.running {
                        if !run.stinger && track.is_none_or(|t| t == run.track) {
                            let c = &self.project.song_info.scenes[run.scene].clips[run.clip];
                            at = at.max(run.origin + c.beats);
                        }
                    }
                }
                if !stinger {
                    s.pending
                        .retain(|e| e.stinger || track.is_some() && e.track != track);
                    s.follow = None;
                }
                s.pending.push(Pending {
                    at,
                    scene,
                    track,
                    stinger,
                });
                s.report(Notice {
                    at,
                    scene,
                    track,
                    stinger,
                    queued: true,
                });
            }
            Request::Control {
                track,
                kind,
                value,
                beats,
                easing,
            } => {
                if let Some(port) = &s.ports
                    && matches!(kind, 0 | 4)
                {
                    let _ = port.changes.send(Adjustment {
                        at: now,
                        track,
                        kind,
                        value,
                        beats,
                        easing,
                    });
                }
                if kind == 7 {
                    if s.tempo.to == 0. {
                        s.tempo = Ramp::constant(self.project.bpm as f32)
                    }
                    s.tempo.change(now, value, beats, easing);
                }
                for (t, l) in s
                    .layers
                    .iter_mut()
                    .enumerate()
                    .filter(|(i, _)| track.is_none_or(|t| t == *i))
                {
                    match kind {
                        0 => l.level.change(now, value, beats, easing),
                        1 => l.pan.change(now, value, beats, easing),
                        2 => l.mute = value >= 0.5,
                        3 => l.solo = value >= 0.5,
                        4 => l.intensity.change(now, value, beats, easing),
                        5 => {
                            let cell = l.cell;
                            let filter = l.filter.is_some();
                            *l = Layer {
                                cell,
                                ..Default::default()
                            };
                            self.mixer.set_position_override(t, None);
                            if let Some(rack) = &mut self.mixer.rack {
                                rack.stage_fx(t, [None; 4]);
                            }
                            self.transport.performance.control(
                                &[t],
                                crate::project::MixParameter::Technique,
                                crate::fx::Curve::new(
                                    &self.project,
                                    t,
                                    crate::project::MixParameter::Technique,
                                )
                                .value(now),
                                &self.tx,
                            );
                            if filter {
                                let _ = self.tx.send(Sound::Mix {
                                    tracks: vec![t],
                                    parameter: crate::project::MixParameter::Brightness,
                                    percent: crate::fx::Curve::new(
                                        &self.project,
                                        t,
                                        crate::project::MixParameter::Brightness,
                                    )
                                    .value(now),
                                });
                            }
                            if track.is_none() {
                                s.tempo = Ramp::default();
                            }
                        }
                        6 => l
                            .filter
                            .get_or_insert(Ramp::constant(0.5))
                            .change(now, value, beats, easing),
                        9..=12 => {
                            if let Some(rack) = &mut self.mixer.rack {
                                rack.enable_stage(t, self.layout.channels(), kind == 11);
                            }
                            let base = self.project.tracks[t].effects;
                            let origin = match kind {
                                9 if base.eq.enabled => base.eq.db[1],
                                10 => {
                                    if base.compressor {
                                        base.ratio
                                    } else {
                                        1.
                                    }
                                }
                                11 if base.delay => base.wet,
                                12 => self
                                    .project
                                    .song_info
                                    .console
                                    .tracks
                                    .get(t)
                                    .map_or(0., |r| r.send),
                                _ => 0.,
                            };
                            l.fx[kind as usize - 9]
                                .get_or_insert(Ramp::constant(origin))
                                .change(now, value, beats, easing);
                        }
                        13 => self.transport.performance.control(
                            &[t],
                            crate::project::MixParameter::Technique,
                            value,
                            &self.tx,
                        ),
                        14..=16 => {
                            let start = self
                                .mixer
                                .position_override(t)
                                .or(self.project.tracks[t].position)
                                .unwrap_or_default();
                            let coords = l.xyz.get_or_insert(start.map(Ramp::constant));
                            coords[kind as usize - 14].change(now, value, beats, easing);
                        }
                        8 => l.patch = Some(value as usize),
                        _ => {}
                    }
                }
            }
        }
        true
    }
}
impl Stage {
    fn emit(&mut self, event: (i32, i32, f64)) {
        // 게임이 이벤트를 읽지 않아도 메모리는 일정한 상한을 유지한다.
        if self.events.len() == 256 {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
    fn report(&self, event: Notice) {
        if let Some(port) = &self.ports {
            let _ = port.events.send(event);
        }
    }
}

impl Player {
    pub fn stage_bpm(&self) -> f64 {
        if self.stage.tempo.to > 0. {
            return self.stage.tempo.at(self.transport.beat).clamp(20., 400.) as f64;
        }
        self.transport.tempo()
    }
    fn launch_now(&mut self, event: Pending) {
        let Pending {
            scene,
            track,
            stinger,
            ..
        } = event;
        let now = self.transport.beat;
        let target = scene.map(|i| &self.project.song_info.scenes[i]);
        let (len, curve) = target.map_or((0., Easing::Linear), |s| (s.fade, s.easing));
        let equal = target.is_some_and(|s| s.equal_power);
        let fade = (len * 60. * self.rate as f64 / self.stage_bpm().max(1.)) as usize;
        let s = &mut self.stage;
        if !stinger {
            if !s.active {
                // 악보 연주에서 라이브로 넘길 때 PC에서 현재 누른 건반은 건드리지 않는다.
                if now == 0. {
                    self.transport.apply_stage_start(&self.project, &self.tx);
                }
                self.transport.performance.finish_scheduled(&self.tx);
                for i in 0..self.project.tracks.len() {
                    let _ = self.tx.send(Sound::StageExit(i, fade, curve, equal));
                }
                s.active = true;
                self.transport.playing = true;
            }
            for (i, l) in s.layers.iter_mut().enumerate() {
                if track.is_none_or(|t| t == i) {
                    l.cell = None;
                }
            }
            if track.is_none() {
                s.emit((2, scene.map_or(-1, |i| i as i32), now));
            }
            s.running.retain(|r| {
                if track.is_none_or(|t| r.track == t) {
                    let _ = self.tx.send(Sound::StageExit(r.track, fade, curve, equal));
                    false
                } else {
                    true
                }
            });
            s.follow = None;
            s.scene = if track.is_none() { scene } else { None };
            if track.is_none()
                && let Some(t) = target
                && let Some(next) = t.follow
                && t.duration() > 0.
            {
                s.follow = Some((now + t.duration() * f64::from(t.cycles), next));
            }
        }
        if let (Some(i), Some(target)) = (scene, target) {
            for (clip, c) in target.clips.iter().enumerate() {
                if track.is_some_and(|t| c.track != t) {
                    continue;
                }
                let notes = &self.project.tracks[c.track].notes;
                let first = notes.partition_point(|n| n.at < c.start);
                let end = notes.partition_point(|n| n.at < c.start + c.beats);
                if !stinger || s.layers[c.track].cell.is_none() {
                    s.layers[c.track].cell = Some((i, clip, now));
                }
                s.running.push(Run {
                    scene: i,
                    clip,
                    stinger,
                    track: c.track,
                    origin: now,
                    index: first,
                    first,
                    end,
                    once: stinger || !c.repeat,
                });
            }
        }
        s.report(Notice {
            scene,
            track,
            at: now,
            stinger,
            queued: false,
        });
    }
    pub(super) fn stage_block(&mut self, available: usize) -> usize {
        if self.stage.ports.is_some() {
            // 한 번에 비우는 입력 수를 제한해 장치 폭주가 렌더링을 막지 않게 한다.
            for _ in 0..256 {
                let Ok(request) = self.stage.ports.as_ref().unwrap().requests.try_recv() else {
                    break;
                };
                let _ = self.stage_request(request);
            }
        }
        let beat = (self.transport.beat + EPS).floor() as i32;
        if self.stage.last_beat != Some(beat) {
            self.stage.last_beat = Some(beat);
            self.stage.emit((0, beat, f64::from(beat)));
            if beat % 4 == 0 {
                self.stage.emit((1, beat / 4, f64::from(beat)));
            }
        }
        if self.stage.layers.is_empty() {
            return self.next_block(available);
        }
        let now = self.transport.beat;
        if let Some((at, i)) = self.stage.follow
            && at <= now + EPS
        {
            self.stage.follow = None;
            let alternate = self
                .stage
                .scene
                .and_then(|n| self.project.song_info.scenes[n].alternate);
            let i = alternate
                .filter(|(min, _)| {
                    self.stage
                        .layers
                        .first()
                        .is_some_and(|l| l.intensity.at(now) >= *min)
                })
                .map_or(i, |(_, target)| target);
            self.launch_now(Pending {
                at,
                scene: Some(i),
                track: None,
                stinger: false,
            });
        }
        while let Some(idx) = self.stage.pending.iter().position(|e| e.at <= now + EPS) {
            let event = self.stage.pending.remove(idx);
            self.launch_now(event);
        }
        let tempo = self.stage_bpm().max(1.);
        let s = &mut self.stage;
        let mut next = s.pending.iter().map(|p| p.at).fold(f64::INFINITY, f64::min);
        if let Some((at, _)) = s.follow {
            next = next.min(at);
        }
        let mut count = available.min((self.rate as usize / 400).max(1));
        let tr = &mut self.transport;
        if s.active {
            if s.last_tempo != Some(tempo) {
                s.last_tempo = Some(tempo);
                let _ = self.tx.send(Sound::Tempo(tempo));
            }
            let _ = self.tx.send(Sound::EffectClock(now, tempo));
        }
        s.releases.retain(|&(end, id)| {
            if end <= now + EPS {
                tr.performance.off(id, &self.tx);
                false
            } else {
                next = next.min(end);
                true
            }
        });
        let scenes = &self.project.song_info.scenes;
        s.running.retain_mut(|run| {
            let c = &scenes[run.scene].clips[run.clip];
            if now + EPS >= run.origin + c.beats {
                if run.once {
                    return false;
                }
                run.origin += c.beats;
                run.index = run.first;
            }
            next = next.min(run.origin + c.beats);
            let channel = &self.project.tracks[run.track];
            // 이펙트 자동화는 각 클립의 원래 악보 위치에서 시작해 반복 경계에서 되감는다.
            if !run.stinger {
                let _ = self
                    .tx
                    .send(Sound::StageClock(run.track, c.start + now - run.origin));
            }
            while run.index < run.end {
                let note = &channel.notes[run.index];
                let at = run.origin + (note.at - c.start);
                if at > now + EPS {
                    next = next.min(at);
                    break;
                }
                run.index += 1;
                let id = (1u64 << 61) + s.serial;
                s.serial += 1;
                let patch = s.layers[run.track].patch.unwrap_or_else(|| {
                    if channel.use_channel_patch {
                        channel.patch
                    } else {
                        note.patch.unwrap_or(channel.patch)
                    }
                });
                tr.performance
                    .scheduled(&self.project, id, run.track, patch, note, &self.tx);
                let end = at + note.len;
                next = next.min(end);
                s.releases.push((end, id));
            }
            true
        });
        let solo = s.layers.iter().any(|l| l.solo);
        for (i, l) in s.layers.iter_mut().enumerate() {
            if let Some(coords) = l.xyz {
                let pos = coords.map(|r| r.at(now).clamp(-1., 1.));
                if self.mixer.position_override(i) != Some(pos) {
                    self.mixer.set_position_override(i, Some(pos));
                }
            }
            if let Some(ramp) = l.filter {
                let v = ramp.at(now).clamp(0., 1.);
                if l.last_filter != Some(v) {
                    l.last_filter = Some(v);
                    let _ = self.tx.send(Sound::Mix {
                        tracks: vec![i],
                        parameter: crate::project::MixParameter::Brightness,
                        percent: v * 100.,
                    });
                }
            }
            if l.fx.iter().any(Option::is_some)
                && let Some(rack) = &mut self.mixer.rack
            {
                let mut v = [None; 4];
                for (j, r) in l.fx.iter().enumerate() {
                    let (lo, hi) = [(-12., 12.), (1., 20.), (0., 1.), (0., 1.)][j];
                    v[j] = r.map(|x| x.at(now).clamp(lo, hi));
                }
                rack.stage_fx(i, v);
            }
            let mut gain = if l.mute || solo && !l.solo {
                0.
            } else {
                l.level.at(now)
            };
            let mut pan = l.pan.at(now);
            if let Some((scene, clip, origin)) = l.cell {
                let scene = &scenes[scene];
                let c = &scene.clips[clip];
                gain *= c.gain;
                pan += c.pan;
                if c.threshold > 0. {
                    gain *= ((l.intensity.at(now) - c.threshold) / 0.1 + 1.).clamp(0., 1.);
                }
                if now < origin + scene.fade {
                    let fade = scene
                        .easing
                        .amount(((now - origin) / scene.fade) as f32)
                        .clamp(0., 1.);
                    gain *= if scene.equal_power { fade.sqrt() } else { fade };
                }
            }
            let gain = gain.clamp(0., 2.);
            let stereo = [
                gain * (1. - pan).clamp(0., 1.),
                gain * (1. + pan).clamp(0., 1.),
            ];
            if l.last != Some(stereo) {
                l.last = Some(stereo);
                let _ = self.tx.send(Sound::StageLevel(i, stereo));
            }
        }
        if !s.active {
            count = self.next_block(count);
        }
        // 경계가 블록 안에 있을 때만 분할한다. 소수 프레임은 다음 블록에서 상쇄된다.
        if next.is_finite() {
            count =
                count.min((((next - now) * 60. * self.rate as f64 / tempo).ceil() as usize).max(1));
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        project::{Family, Note, PlayMode},
        spatial::Layout,
    };
    fn example() -> Project {
        let mut p = Project::empty();
        p.bpm = 120.;
        let id = p.add("lead", 8000, vec![14000; 128], 60, Family::Keys);
        p.patches[id].mode = PlayMode::Loop;
        p.patches[id].points = [0, 0, 128, 128];
        p.track("lead", id);
        p.tracks[0].notes.push(Note {
            at: 0.,
            len: 0.75,
            key: 60,
            strength: 1.,
            patch: None,
            articulation: None,
            pitch_curve: None,
        });
        for i in 0..2 {
            let mut s = Scene::new(format!("Scene {i}"));
            s.clips.push(Clip::range(0, i as f64, 1.));
            p.song_info.scenes.push(s);
        }
        p
    }
    fn launch(i: usize) -> Request {
        Request::Launch {
            scene: Some(i),
            track: None,
            grid: 1.,
            stinger: false,
        }
    }
    fn render(p: &mut Player, n: usize) -> Vec<f32> {
        let mut samples = vec![0.; n];
        p.render(&mut samples);
        samples
    }
    #[test]
    fn boundaries_and_auto_follow() {
        let mut song = example();
        song.song_info.scenes[0].follow = Some(1);
        let mut player = Player::from_project(song, 8000, Layout::Mono).unwrap();
        let (remote, ports) = bridge();
        player.connect_stage(ports);
        remote.requests.try_send(launch(0)).unwrap();
        player.play();
        assert!(render(&mut player, 4000)[1500].abs() > 0.01);
        assert_eq!(player.current_scene(), Some(0));
        render(&mut player, 1);
        assert_eq!(player.current_scene(), Some(1));
        assert!(render(&mut player, 1500)[1400].abs() < 1e-5);
        let v: Vec<_> = remote.events.try_iter().filter(|n| !n.queued).collect();
        assert_eq!(v.len(), 2);
        assert!((v[1].at - 1.).abs() < 0.00026);
    }
    #[test]
    fn grid_replacement_and_validation() {
        let mut p = Player::from_project(example(), 8000, Layout::Mono).unwrap();
        p.play();
        assert!(!p.stage_request(launch(13)));
        assert!(!p.stage_request(Request::Launch {
            track: None,
            scene: None,
            grid: f64::NAN,
            stinger: false
        }));
        p.stage_request(launch(0));
        render(&mut p, 1357);
        p.stage_request(launch(0));
        p.stage_request(launch(1));
        assert_eq!(p.stage.pending.len(), 1);
        render(&mut p, 2643);
        assert_eq!(p.current_scene(), Some(0));
        render(&mut p, 2);
        assert_eq!(p.current_scene(), Some(1));
        p.stop();
        assert_eq!(p.current_scene(), None);
    }
    #[test]
    fn all_curves_bound_values_and_restore() {
        for easing in Easing::ALL {
            let mut p = Player::from_project(example(), 8000, Layout::Mono).unwrap();
            p.play();
            p.stage_request(launch(0));
            assert!(p.stage_request(Request::Control {
                track: Some(0),
                kind: 0,
                value: 0.,
                beats: 0.25,
                easing
            }));
            let x = render(&mut p, 2300);
            assert!(x.iter().all(|v| v.is_finite()));
            assert!(x[2100].abs() < 1e-5);
            p.stage_request(Request::Control {
                track: None,
                kind: 5,
                value: 0.,
                beats: 0.,
                easing,
            });
            assert!(render(&mut p, 500)[400].abs() > 0.01);
        }
    }
    #[test]
    fn adaptive_follow_spatial_release_and_control_ranges() {
        let mut p = example();
        p.song_info.scenes[0].follow = Some(1);
        p.song_info.scenes[0].alternate = Some((0.7, 0));
        p.song_info.scenes[0].equal_power = true;
        p.song_info.scenes[0].fade = 0.25;
        let mut player = Player::from_project(p, 8000, Layout::Stereo).unwrap();
        player.play();
        player.set_stage_position(0, [0.7, 0.1, 0.2]);
        assert_eq!(player.position_override(0), Some([0.7, 0.1, 0.2]));
        player.stage_request(launch(0));
        let input = |kind, value| Request::Control {
            track: Some(0),
            kind,
            value,
            beats: 0.25,
            easing: Easing::Elastic,
        };
        for (kind, value) in [
            (9, 8.),
            (10, 4.),
            (11, 0.5),
            (12, 0.2),
            (14, -0.2),
            (6, 0.3),
        ] {
            assert!(player.stage_request(input(kind, value)));
        }
        assert!(!player.stage_request(input(9, 30.)));
        assert!(render(&mut player, 8010).iter().all(|s| s.is_finite()));
        assert_eq!(player.current_scene(), Some(0));
        assert_eq!(player.position_override(0), Some([-0.2, 0.1, 0.2]));
        player.stage_request(input(4, 0.));
        render(&mut player, 8000);
        assert_eq!(player.current_scene(), Some(1));
        player.seek(0.);
        assert_eq!(player.position_override(0), None);
        assert_eq!(player.current_scene(), None);
    }
    #[test]
    fn scene_roundtrip_and_remap() {
        let p = example();
        let encoded = serde_json::to_string(&p.song_info).unwrap();
        let info: crate::project::SongInfo = serde_json::from_str(&encoded).unwrap();
        assert_eq!(info, p.song_info);
        let mut p = p;
        p.track("second", 0);
        p.song_info.scenes[0].clips.push(Clip::range(1, 2., 1.));
        p.remove_track(0);
        assert_eq!(p.song_info.scenes[0].clips[0].track, 0);
        assert!(p.validate().is_ok());
        p.song_info.scenes[0].clips[0].beats = 0.;
        assert!(p.validate().is_err());
    }
}
