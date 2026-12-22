//! 연주용 MIDI와 조작용 MIDI는 같은 포트로 들어온다. 명시적으로 배정한
//! 메시지만 소비하고 나머지는 기존 연주 영역과 컨트롤러 녹음으로 통과시킨다.
use super::*;
use crate::{audio::Sound, project::MixParameter, timeline::Travel};

#[path = "midi_ui.rs"]
mod ui;
use ui::Editor;

pub(super) fn note_channel(name: &str, id: u32) -> u8 {
    if name.starts_with("MIDI ") {
        (id / 128) as u8 + 1
    } else {
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(super) enum Signal {
    Cc(u8),
    Note(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(super) struct Source {
    pub(super) channel: u8,
    pub(super) signal: Signal,
}
impl Source {
    pub(super) fn label(self) -> String {
        let key = match self.signal {
            Signal::Cc(n) => format!("CC {n}"),
            Signal::Note(n) => format!("{} ({n})", note_name(n)),
        };
        format!("CH {:02} · {key}", self.channel)
    }
}

macro_rules! choices {
    ($name:ident, $($key:ident => $title:literal),+ $(,)?)=>{
        #[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
        pub(crate) enum $name { $($key),+ }
        impl $name {
            pub(crate) const ALL:&'static [Self]=&[$(Self::$key),+];
            pub(crate) fn label(self)->&'static str {crate::i18n::tr(match self {$(Self::$key=>$title),+})}
        }
    }
}
choices!(Action,
    Save=>"현재 곡 저장", SaveAs=>"다른 이름으로 저장", New=>"새 곡", Open=>"곡 열기",
    CopyBlocks=>"블록 복사", CutBlocks=>"블록 잘라내기", PasteBlocks=>"블록 붙여넣기",
    Instruments=>"악기 모드", SongInfo=>"곡 정보 모드", Perform=>"연주 모드", EditNotes=>"기록 모드",
    Score=>"악보 모드", Mixer=>"믹서 모드", Arrange=>"편곡", Live=>"라이브", Vocal=>"보컬", Library=>"라이브러리", SpaceView=>"공간 설정 모드", Maximize=>"창 최대화 / 복원",
    OctDown=>"옥타브 내림", OctUp=>"옥타브 올림", OctAuto=>"옥타브 자동",
    CursorLeft=>"커서 ←", CursorRight=>"커서 →", CursorUp=>"커서 ↑", CursorDown=>"커서 ↓",
    ExtendLeft=>"범위 선택 ←", ExtendRight=>"범위 선택 →", ExtendUp=>"범위 선택 ↑", ExtendDown=>"범위 선택 ↓",
    MoveLeft=>"블록 이동 ←", MoveRight=>"블록 이동 →", MoveUp=>"블록 이동 ↑", MoveDown=>"블록 이동 ↓",
    First=>"처음으로", End=>"끝으로", Snap=>"녹음 스냅",
    Quieter=>"채널 볼륨 내림", Louder=>"채널 볼륨 올림", MasterDown=>"메인 볼륨 내림", MasterUp=>"메인 볼륨 올림",
    Master=>"메인 볼륨", Volume=>"채널 볼륨", Pan=>"패닝", Mute=>"음소거", Solo=>"솔로",
    LaunchScene=>"장면 실행", LaunchClip=>"클립", Accent=>"스팅어", Intensity=>"긴장도", Seek=>"재생 위치", Play=>"재생 / 정지", Stop=>"정지", Record=>"녹음 / 정지",
    MuteAll=>"전체 음소거", Loop=>"곡 반복", BackBar=>"이전 마디", ForwardBar=>"다음 마디", Click=>"메트로놈",
    Previous=>"이전 채널", Next=>"다음 채널", Undo=>"실행 취소", Redo=>"다시 실행",
    Expression=>"표현 음량", Wheel=>"모듈레이션", Brightness=>"필터 밝기",
    Pressure=>"압력", Bend=>"피치 벤드", Dynamics=>"강약", Automation=>"볼륨 자동화",
);
choices!(Mode, Pickup=>"따라잡기", Absolute=>"절대값", Two=>"상대 · 1/127",
    Offset=>"상대 · 65/63", Sign=>"상대 · 1/65", Press=>"누를 때", Switch=>"켜기 / 끄기");
impl Action {
    fn parameter(self) -> Option<MixParameter> {
        use MixParameter as P;
        Some(match self {
            Self::Pan => P::Pan,
            Self::Expression => P::Expression,
            Self::Brightness => P::Brightness,
            Self::Wheel => P::Wheel,
            Self::Pressure => P::Pressure,
            Self::Bend => P::Bend,
            Self::Dynamics => P::Dynamics,
            Self::Automation => P::Volume,
            _ => return None,
        })
    }
    pub(crate) fn channel(self) -> bool {
        matches!(
            self,
            Self::LaunchClip
                | Self::Volume
                | Self::Mute
                | Self::Solo
                | Self::Quieter
                | Self::Louder
        ) || self.parameter().is_some()
    }
    pub(crate) fn continuous(self) -> bool {
        matches!(
            self,
            Self::Intensity | Self::Master | Self::Volume | Self::Seek
        ) || self.parameter().is_some()
    }
    fn default_mode(self) -> Mode {
        if self == Self::Seek {
            Mode::Two
        } else if self.continuous() {
            Mode::Pickup
        } else {
            Mode::Press
        }
    }
    fn accepts(self, mode: Mode) -> bool {
        match mode {
            Mode::Press => !self.continuous(),
            Mode::Switch => matches!(
                self,
                Self::Mute | Self::Solo | Self::MuteAll | Self::Loop | Self::Click | Self::Snap
            ),
            _ => self.continuous(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Assignment {
    source: Source,
    action: Action,
    mode: Mode,
    // 0 은 현재 선택, 1부터는 화면의 채널 번호를 그대로 사용한다.
    track: usize,
}
impl Assignment {
    fn valid(self) -> bool {
        (1..=16).contains(&self.source.channel)
            && self.action.accepts(self.mode)
            && (self.track == 0 || self.action.channel())
            && match self.source.signal {
                Signal::Cc(c) => c < 120,
                Signal::Note(n) => n < 128 && self.mode == Mode::Press,
            }
    }
    fn label(self) -> String {
        if !self.action.channel() {
            self.action.label().into()
        } else if self.track == 0 {
            format!("{} · {}", crate::i18n::tr("선택"), self.action.label())
        } else {
            format!("{:02} · {}", self.track, self.action.label())
        }
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Map {
    name: String,
    bindings: Vec<Assignment>,
}

impl Map {
    pub(super) fn assignments(&self) -> impl Iterator<Item = (Source, Action, usize)> + '_ {
        self.bindings.iter().map(|a| (a.source, a.action, a.track))
    }
    pub(super) fn remove_source(&mut self, s: Source) {
        self.bindings.retain(|a| a.source != s);
    }
    fn valid(&self) -> bool {
        let mut sources = std::collections::BTreeSet::new();
        self.bindings
            .iter()
            .all(|b| b.valid() && sources.insert(b.source))
    }
    fn set(&mut self, b: Assignment) {
        if let Some(old) = self.bindings.iter_mut().find(|a| a.source == b.source) {
            *old = b;
        } else {
            self.bindings.push(b);
        }
    }
    // LX mk3 User Preset 2/3. 재생 버튼과 조그는 DAW 설정에 따라 달라져
    // 임의의 CC를 예약하지 않고 실제 장치에서 학습한다.
    fn mixer(model: &str, first: u8) -> Self {
        let mut map = Self {
            name: format!("Nektar Impact {model} mk3 · GM Mixer {first}–{}", first + 7),
            bindings: vec![],
        };
        for channel in first..first + 8 {
            for (cc, action, mode) in [
                (7, Action::Volume, Mode::Pickup),
                (10, Action::Pan, Mode::Pickup),
                (12, Action::Mute, Mode::Switch),
            ] {
                map.set(Assignment {
                    source: Source {
                        channel,
                        signal: Signal::Cc(cc),
                    },
                    action,
                    mode,
                    track: channel.into(),
                });
            }
        }
        map
    }
}

// 선택 채널이 달라지거나 마우스로 값을 바꾸면 다음 페이더 입력에서 다시 동기화한다.
#[derive(Default)]
struct Motion {
    track: usize,
    last: Option<u8>,
    output: Option<f32>,
}
impl Motion {
    fn delta(mode: Mode, value: u8) -> Option<i16> {
        let v = i16::from(value);
        Some(match mode {
            Mode::Two if v == 64 => 0,
            Mode::Two => {
                if v < 64 {
                    v
                } else {
                    v - 128
                }
            }
            Mode::Sign => {
                if v < 64 {
                    v
                } else {
                    64 - v
                }
            }
            Mode::Offset => v - 64,
            _ => return None,
        })
    }
    fn read(&mut self, mode: Mode, raw: u8, track: usize, current: f32, step: f32) -> Option<f32> {
        if self.track != track {
            *self = Self {
                track,
                ..Default::default()
            };
        }
        let prev = self.last.replace(raw);
        let x = f32::from(raw) / 127.;
        let result = match mode {
            Mode::Press => return (raw != 0 && prev.unwrap_or_default() == 0).then_some(1.),
            Mode::Switch => return Some(if raw >= 64 { 1. } else { 0. }),
            Mode::Absolute => x,
            Mode::Pickup => {
                let caught = self.output.is_some_and(|y| (y - current).abs() < 0.003);
                let target = current * 127.;
                let crossed =
                    prev.is_some_and(|p| (f32::from(p) - target) * (f32::from(raw) - target) <= 0.);
                if !caught && !crossed && (x - current).abs() > 1. / 127. {
                    self.output = None;
                    return None;
                }
                x
            }
            _ => {
                let delta = Self::delta(mode, raw)?;
                if delta == 0 {
                    return None;
                }
                (current + f32::from(delta) * step).clamp(0., 1.)
            }
        };
        self.output = Some(result);
        Some(result)
    }
}

#[derive(Default)]
pub(super) struct State {
    editor: Option<Editor>,
    motion: BTreeMap<String, BTreeMap<Source, Motion>>,
    pub(super) seek: Option<(f64, f64)>,
}
impl State {
    pub(super) fn open(&self) -> bool {
        self.editor.is_some()
    }
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
    pub(super) fn disconnect(&mut self, name: &str) {
        self.motion.remove(name);
        if let Some(e) = &mut self.editor
            && e.device == name
        {
            e.listening = false;
        }
    }
}

impl Studio {
    pub(super) fn midi_input(
        &mut self,
        ui: &egui::Ui,
        name: &str,
        source: Source,
        raw: u8,
    ) -> bool {
        if let Some(e) = &mut self.shortcuts.midi.editor {
            e.receive(name, source, raw);
        }
        // 학습 전 밟아 둔 페달은 배정을 바꿨더라도 원래 채널에서 뗀다.
        if source.signal == Signal::Cc(64)
            && raw < 64
            && self
                .shortcuts
                .pedals
                .contains_key(&(name.to_owned(), source.channel))
        {
            return false;
        }
        if self.shortcuts.midi.open() {
            return true;
        }
        if self.shortcuts.identify && matches!(source.signal, Signal::Note(_)) {
            return false;
        }
        // 음표를 단축키로 쓰면 세기와 관계없이 누름 한 번이다. CC만 연속값으로 넘긴다.
        let level = match source.signal {
            Signal::Note(_) => 1.,
            Signal::Cc(_) => f32::from(raw) / 127.,
        };
        if !self.shortcuts.identify
            && self.function_input(ui, name, commands::Input::Midi(source), level, None)
        {
            return true;
        }
        let Some(b) = self
            .shortcuts
            .config
            .devices
            .get(name)
            .and_then(|p| p.midi.bindings.iter().find(|a| a.source == source))
            .copied()
        else {
            return false;
        };
        if !b.valid()
            || !self.accepts_commands(ui)
            || self.reference.is_some()
            || self.loading.is_some()
        {
            // 다른 창으로 포커스를 옮긴 사이 버튼을 놓아도 다음 누름을 인식한다.
            if let Some(port) = self.shortcuts.midi.motion.get_mut(name) {
                port.remove(&source);
            }
            return true;
        }
        let t = if b.action.channel() {
            b.track.checked_sub(1).unwrap_or(self.track)
        } else {
            0
        };
        if b.action.channel() && t >= self.p.tracks.len() {
            self.status = Status::Message(format!("MIDI · {} 채널이 없습니다.", t + 1));
            return true;
        }
        let mut current = 0.;
        let mut step = 1. / 127.;
        let mut end = 0.;
        match b.action {
            Action::Volume => current = f32::from(self.p.tracks[t].volume) / 200.,
            Action::Master => current = f32::from(self.audio.master_percent) / 200.,
            Action::Intensity => current = self.live.intensity.unwrap_or(1.),
            Action::Seek => {
                if self.tr.record {
                    return true;
                }
                // playback_end는 곡의 모든 음표를 확인하므로 같은 입력 묶음에서는 재사용한다.
                let (beat, limit) = self
                    .shortcuts
                    .midi
                    .seek
                    .unwrap_or_else(|| (self.tr.beat, self.p.playback_end()));
                end = limit;
                if end <= 0. {
                    return true;
                }
                current = (beat / end) as f32;
                step = (self.rhythm.step().unwrap_or(0.25) / end) as f32;
            }
            a => {
                if let Some(p) = a.parameter() {
                    current = self.tr.live_value(t, p) / p.max_percent();
                }
            }
        }
        let value = if matches!(source.signal, Signal::Note(_)) {
            Some(1.)
        } else {
            // 연속 CC마다 포트 이름을 복사하지 않는다.
            let ports = &mut self.shortcuts.midi.motion;
            let port = match ports.get_mut(name) {
                Some(port) => port,
                None => ports.entry(name.to_owned()).or_default(),
            };
            let motion = port.entry(source).or_default();
            motion.read(b.mode, raw, t, current, step)
        };
        let Some(v) = value else {
            if b.mode == Mode::Pickup {
                self.status = Status::Message(format!(
                    "MIDI 대기 · {} · {raw} → {:.0}에서 연결",
                    b.label(),
                    current * 127.
                ));
            }
            return true;
        };
        if b.mode == Mode::Pickup
            && matches!(&self.status,Status::Message(s) if s.starts_with("MIDI 대기 · "))
        {
            self.status = Status::Message(format!("MIDI · {} 연결됨", b.label()));
        }
        if self.workspace_command(ui, b.action).is_none() {
            self.apply_function(b.action, t, v, b.mode == Mode::Switch, name, end);
        }
        true
    }

    // 마우스 UI와 같은 상태 변경 경로를 사용한다. 연속 입력은 0~1로 정규화한다.
    pub(super) fn apply_function(
        &mut self,
        action: Action,
        t: usize,
        v: f32,
        switch_mode: bool,
        name: &str,
        end: f64,
    ) {
        let level = |old: u8| match action {
            Action::MasterUp | Action::Louder => old.saturating_add(5).min(200),
            Action::MasterDown | Action::Quieter => old.saturating_sub(5),
            _ => (v * 200.).round() as u8,
        };
        let switch = |old: bool| {
            if switch_mode { v > 0.5 } else { !old }
        };
        match action {
            Action::Save | Action::SaveAs if self.idle() => self.save_as(action == Action::SaveAs),
            Action::New if self.idle() => self.request_song(crate::app::SongRequest::New),
            Action::Open if self.idle() => self.open_song_picker(),
            Action::First | Action::End if !self.tr.record => self.travel(
                if action == Action::First {
                    Travel::First
                } else {
                    Travel::End
                },
                1.,
            ),
            Action::Snap if !self.tr.record || self.tr.waiting_for_note => {
                self.rhythm.snap = switch(self.rhythm.snap)
            }
            Action::OctDown | Action::OctUp | Action::OctAuto => {
                let current = self
                    .map
                    .keyboard_pitch("Q", self.keyboard_octave())
                    .unwrap_or(60)
                    / 12;
                let next = match action {
                    Action::OctDown => Some(current.saturating_sub(2).clamp(2, 8)),
                    Action::OctUp => Some(current.clamp(2, 8)),
                    _ => None,
                };
                self.set_q_octave(next);
            }
            Action::MasterDown | Action::MasterUp | Action::Master => {
                self.audio.master_percent = level(self.audio.master_percent);
                let _ = self
                    .audio
                    .tx
                    .send(Sound::MasterVolume(self.audio.master_percent));
            }
            Action::Quieter | Action::Louder | Action::Volume | Action::Mute | Action::Solo => {
                let track = &mut self.p.tracks[t];
                let before = (track.volume, track.mute, track.solo);
                match action {
                    Action::Mute => track.mute = switch(track.mute),
                    Action::Solo => track.solo = switch(track.solo),
                    _ => track.volume = level(track.volume),
                }
                if before != (track.volume, track.mute, track.solo) {
                    self.history.mark("채널 믹스", None);
                    self.dirty = true;
                    self.audio.sync_channels(&self.p);
                }
            }
            Action::MuteAll => {
                let muted = switch(self.p.mute_all_channels);
                if muted != self.p.mute_all_channels {
                    self.set_mute_all(muted);
                }
            }
            Action::Loop => self.shortcuts.repeat = switch(self.shortcuts.repeat),
            Action::Click if switch_mode => {
                self.rhythm.audible = switch(self.rhythm.audible);
                self.configure_click();
            }
            Action::LaunchScene | Action::LaunchClip | Action::Accent | Action::Intensity
                if self.mode == crate::layout::LIVE_MODE =>
            {
                crate::live::hotkey(self, action, t, v);
            }
            Action::Play if self.mode == crate::layout::LIVE_MODE => {
                self.shortcut_action(Binding::Play)
            }
            Action::Seek => self.shortcuts.midi.seek = Some((f64::from(v) * end, end)),
            Action::Play | Action::BackBar | Action::ForwardBar if !self.tr.record => {
                let dir = match action {
                    Action::BackBar => Travel::PreviousBar,
                    Action::ForwardBar => Travel::NextBar,
                    _ => Travel::PlayPause,
                };
                self.travel(dir, self.rhythm.bar_beats());
            }
            a if a.parameter().is_some() => {
                let p = a.parameter().unwrap();
                // 건반을 배정하지 않은 믹서 채널도 녹음이 시작된 뒤에는 자동화를 기록한다.
                if self.tr.record && !self.tr.waiting_for_note {
                    self.tr.armed.insert(t);
                }
                let latency = self.input_latency(name);
                self.tr
                    .controller_with_latency(t, p, v * p.max_percent(), latency, &self.audio.tx);
            }
            a => self.shortcut_action(match a {
                Action::Play => Binding::Play,
                Action::Stop => Binding::Stop,
                Action::Record => Binding::Record,
                Action::Previous => Binding::Previous,
                Action::Next => Binding::Next,
                Action::Click => Binding::Click,
                Action::Undo => Binding::Undo,
                Action::Redo => Binding::Redo,
                _ => return,
            }),
        }
    }

    // 한 프레임에 조그 신호가 여럿 도착해도 탐색용 렌더러는 한 번만 시작한다.
    pub(crate) fn flush_midi_seek(&mut self) {
        if let Some((beat, end)) = self.shortcuts.midi.seek.take()
            && !self.tr.record
        {
            let playing = self.tr.playing;
            if playing {
                self.stop();
            }
            self.tr.beat = beat;
            if playing && beat < end {
                self.start(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_banks_bind_matching_channels_and_roundtrip_json5() -> anyhow::Result<()> {
        for first in [1, 9] {
            let map = Map::mixer("LX49", first);
            let json = serde_json::to_string_pretty(&map)?;
            let mut copy: Map = json5::from_str(&format!("// mixer\n{json}"))?;
            assert!(copy.valid());
            assert_eq!(map.bindings, copy.bindings);
            assert_eq!(copy.bindings.len(), 24);
            for ch in first..first + 8 {
                for (cc, action) in [(7, Action::Volume), (10, Action::Pan), (12, Action::Mute)] {
                    let a = copy
                        .bindings
                        .iter()
                        .find(|b| {
                            b.source
                                == Source {
                                    channel: ch,
                                    signal: Signal::Cc(cc),
                                }
                        })
                        .unwrap();
                    assert_eq!((a.action, a.track), (action, ch as usize));
                }
            }
            let mut b = copy.bindings[0];
            b.action = Action::Master;
            b.track = 0;
            copy.set(b);
            assert_eq!(copy.bindings.len(), 24);
            assert!(copy.valid());
            copy.bindings.push(b);
            assert!(!copy.valid());
            b.source.channel = 17;
            assert!(!b.valid());
            b.source = Source {
                channel: 1,
                signal: Signal::Note(60),
            };
            assert!(!b.valid());
        }
        Ok(())
    }

    #[test]
    fn pickup_waits_for_crossing_and_rearms_after_mouse_or_target_change() {
        let mut m = Motion::default();
        let mut input = |x, t, y| m.read(Mode::Pickup, x, t, y, 0.);
        assert_eq!(input(0, 0, 0.5), None);
        assert_eq!(input(15, 0, 0.5), None);
        assert_eq!(input(69, 0, 0.5), Some(69. / 127.));
        assert_eq!(input(74, 0, 0.545), Some(74. / 127.));
        assert_eq!(input(76, 0, 0.25), None);
        assert_eq!(input(32, 0, 0.25), Some(32. / 127.));
        assert_eq!(input(66, 1, 0.5), None);
        assert_eq!(input(63, 1, 0.5), Some(63. / 127.));
    }

    #[test]
    fn relative_encoders_and_momentary_buttons_have_distinct_edges() {
        let mut m = Motion::default();
        for (mode, up, down, neutral) in [
            (Mode::Two, 1, 127, 0),
            (Mode::Offset, 65, 63, 64),
            (Mode::Sign, 1, 65, 64),
        ] {
            assert_eq!(m.read(mode, up, 0, 0.5, 0.125), Some(0.625));
            assert_eq!(m.read(mode, down, 0, 0.5, 0.125), Some(0.375));
            assert_eq!(m.read(mode, neutral, 0, 0.5, 0.125), None);
        }
        let mut m = Motion::default();
        let edges = [127, 127, 0, 127, 0].map(|x| m.read(Mode::Press, x, 0, 0., 0.).is_some());
        assert_eq!(edges, [true, false, false, true, false]);
        assert_eq!(m.read(Mode::Switch, 0, 0, 0., 0.), Some(0.));
        assert_eq!(m.read(Mode::Switch, 127, 0, 0., 0.), Some(1.));
    }
}
