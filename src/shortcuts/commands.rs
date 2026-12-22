//! 물리 입력 → 기능 또는 매크로. 포트 이름·배정·순서는 PC 설정에만 보관한다.
use super::midi::{Action as A, Signal, Source};
use super::*;
use crate::instrument_surface::PadKind;
use crate::project::MixParameter;
#[path = "command_editor.rs"]
mod editor;
use editor::Editor;
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) enum Input {
    Key(String),
    Midi(Source),
    Button(String),
    Axis(String),
    Note(u8),
    Pad(u8, PadKind),
    Expression(u8, MixParameter),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Trigger {
    device: String,
    input: Input,
}

impl Trigger {
    fn label(&self, config: &Config) -> String {
        let label = match &self.input {
            Input::Key(k) | Input::Button(k) | Input::Axis(k) => k.clone(),
            Input::Midi(s) => s.label(),
            Input::Note(n) => note_name(*n),
            Input::Pad(n, k) => format!(
                "{} #{}",
                match k {
                    PadKind::Press => "누름",
                    PadKind::Toggle => "토글",
                    PadKind::Fader => "페이더",
                },
                n
            ),
            Input::Expression(ch, p) => format!("CH {ch} · {p:?}"),
        };
        if self.device == GENERIC {
            return label;
        }
        let dev = config
            .aliases
            .get(&self.device)
            .filter(|n| !n.is_empty())
            .cloned()
            .or_else(|| {
                config.slots.get(&self.device).map(|&number| {
                    zones::label(Device {
                        kind: zones::kind(&self.device),
                        number,
                    })
                })
            })
            .unwrap_or_else(|| display(&self.device).to_string());
        format!("{dev} · {label}")
    }
    fn profile_key(&self) -> Option<String> {
        match &self.input {
            Input::Key(k) | Input::Button(k) => Some(k.clone()),
            Input::Midi(Source {
                signal: Signal::Note(n),
                ..
            })
            | Input::Note(n) => Some(n.to_string()),
            _ => None,
        }
    }
    fn analog(&self) -> bool {
        matches!(
            self.input,
            Input::Axis(_)
                | Input::Midi(Source {
                    signal: Signal::Cc(_),
                    ..
                })
                | Input::Pad(_, PadKind::Fader)
                | Input::Expression(..)
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Step {
    action: A,
    track: usize,
    value: u8,
}
impl Step {
    fn new(action: A) -> Self {
        Self {
            action,
            track: 0,
            value: 50,
        }
    }
    fn label(self) -> String {
        let mut s = self.action.label().to_string();
        if self.action.channel() {
            s += &if self.track == 0 {
                " · 현재".into()
            } else {
                format!(" · {:02}", self.track)
            };
        }
        if self.action.continuous() {
            s += &format!(" · {}%", self.value);
        }
        s
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Target {
    Function(Step),
    Macro(u64),
}
impl Target {
    fn label(self, book: &Book) -> String {
        match self {
            Self::Function(s) => s.label(),
            Self::Macro(id) => book
                .macros
                .iter()
                .find(|m| m.id == id)
                .map_or_else(|| "없는 매크로".into(), |m| format!("매크로 · {}", m.name)),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Sequence {
    id: u64,
    name: String,
    steps: Vec<Step>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Assignment {
    trigger: Trigger,
    target: Target,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Book {
    assignments: Vec<Assignment>,
    // 저장 순서가 편집기의 표시 순서다. 실제 입력 처리용 색인은 설정 파일에 기록하지 않는다.
    #[serde(skip)]
    lookup: OnceLock<HashMap<String, HashMap<Input, usize>>>,
    macros: Vec<Sequence>,
    // 구 설정에는 이 필드가 없다. 새 기본키를 한 번만 채워 사용자가 해제한 키를 되살리지 않는다.
    #[serde(default)]
    navigation_defaults: bool,
    #[serde(default)]
    arrow_defaults: bool,
}
impl Default for Book {
    fn default() -> Self {
        use A::*;
        let assignments = [
            ("Ctrl+S", Save),
            ("Ctrl+Shift+S", SaveAs),
            ("Ctrl+O", Open),
            ("Ctrl+N", New),
            ("Ctrl+Z", Undo),
            ("Ctrl+Shift+Z", Redo),
            ("Ctrl+Y", Redo),
            ("F5", Play),
            ("F6", Record),
            ("Escape", Stop),
            ("PageUp", OctUp),
            ("PageDown", OctDown),
            ("Alt+ArrowLeft", BackBar),
            ("Alt+ArrowRight", ForwardBar),
            ("Alt+ArrowUp", Louder),
            ("Alt+ArrowDown", Quieter),
        ]
        .into_iter()
        .map(|(k, a)| Assignment {
            trigger: Trigger {
                device: GENERIC.into(),
                input: Input::Key(k.into()),
            },
            target: Target::Function(Step::new(a)),
        })
        .collect();
        let mut book = Self {
            assignments,
            lookup: OnceLock::new(),
            macros: vec![],
            navigation_defaults: false,
            arrow_defaults: false,
        };
        book.add_navigation_defaults();
        book
    }
}
impl Book {
    pub(super) fn add_navigation_defaults(&mut self) {
        if !self.arrow_defaults {
            for &(key, cursor, extend, edit) in crate::timeline::ARROW_BINDINGS {
                for (mods, action) in [
                    (egui::Modifiers::NONE, cursor),
                    (egui::Modifiers::SHIFT, extend),
                    (egui::Modifiers::CTRL, edit),
                ] {
                    self.add_default(chord(key, mods), action);
                }
            }
            self.arrow_defaults = true;
        }
        if self.navigation_defaults {
            return;
        }
        for (key, action) in [
            ("Home", A::First),
            ("End", A::End),
            ("Delete", A::CutBlocks),
            ("Insert", A::PasteBlocks),
            ("Ctrl+C", A::CopyBlocks),
            ("Ctrl+X", A::CutBlocks),
            ("Ctrl+V", A::PasteBlocks),
            ("F7", A::Perform),
            ("F8", A::EditNotes),
            ("F11", A::Maximize),
        ] {
            self.add_default(Input::Key(key.into()), action);
        }
        self.navigation_defaults = true;
    }
    fn add_default(&mut self, input: Input, action: A) {
        if !self
            .assignments
            .iter()
            .any(|a| a.trigger.device == GENERIC && a.trigger.input == input)
        {
            self.entries_mut().push(Assignment {
                trigger: Trigger {
                    device: GENERIC.into(),
                    input,
                },
                target: Target::Function(Step::new(action)),
            });
        }
    }
    // 순서나 장치가 바뀌면 예전 번호를 더 이상 참조할 수 없다. 수정 경로를 한 곳에 모은다.
    fn entries_mut(&mut self) -> &mut Vec<Assignment> {
        self.lookup.take();
        &mut self.assignments
    }

    fn find(&self, device: &str, input: &Input) -> Option<&Assignment> {
        let lookup = self.lookup.get_or_init(|| {
            let mut devices = HashMap::<String, HashMap<Input, usize>>::new();
            for (index, a) in self.assignments.iter().enumerate() {
                // 수동 편집한 설정에 동일한 키가 두 번 있어도 처음 배정이 우선한다.
                devices
                    .entry(a.trigger.device.clone())
                    .or_default()
                    .entry(a.trigger.input.clone())
                    .or_insert(index);
            }
            devices
        });
        let exact = |name: &str| lookup.get(name)?.get(input).copied();
        let index = exact(device).or_else(|| {
            if device != GENERIC && matches!(input, Input::Key(_)) {
                exact(GENERIC)
            } else {
                None
            }
        })?;
        self.assignments.get(index)
    }
    fn assign(&mut self, trigger: Trigger, target: Target) {
        self.entries_mut().retain(|a| a.trigger != trigger);
        self.entries_mut().push(Assignment { trigger, target });
    }
    pub(super) fn remove_device(&mut self, id: &str) {
        self.entries_mut().retain(|a| a.trigger.device != id);
    }
    pub(super) fn rekey(&mut self, old: &str, new: &str) {
        for a in self.entries_mut() {
            if a.trigger.device == old {
                a.trigger.device = new.into();
            }
        }
    }
    pub(super) fn uses_midi(&self, device: &str, src: Source) -> bool {
        self.find(device, &Input::Midi(src)).is_some()
    }
    pub(super) fn reconcile_midi(&mut self, device: &str, map: &midi::Map) {
        let reserved: HashSet<_> = map.assignments().map(|(src, ..)| src).collect();
        self.entries_mut().retain(|a| {
            a.trigger.device != device
                || !matches!(a.trigger.input, Input::Midi(s) if reserved.contains(&s))
        });
    }
}
#[derive(Default)]
pub(super) struct State {
    pub(super) editor: Option<Editor>,
    // CC 버튼과 축은 같은 방향의 값이 반복되어도 한 번만 동작한다.
    held: Vec<Trigger>,
    repeat: Option<HeldArrow>,
}
// OS의 키 반복 속도에 의존하지 않는다. 최초 누름은 즉시, 이후에는 한 틱에 한 칸씩 이동한다.
struct HeldArrow {
    device: String,
    key: Key,
    modifiers: egui::Modifiers,
    action: A,
    mode: usize,
    started: f64,
    next: f64,
}
impl HeldArrow {
    const DELAY: f64 = 0.32;

    fn due(&mut self, now: f64) -> bool {
        if now < self.next {
            return false;
        }
        // 렌더링이 밀려도 지나간 스텝을 한꺼번에 실행하지 않는다.
        let elapsed = (now - self.started - Self::DELAY).max(0.);
        self.next = now + (0.135 / (1. + 1.9 * elapsed)).max(0.024);
        true
    }
}
impl State {
    pub(super) fn cancel_repeat(&mut self) {
        self.repeat = None;
    }
    pub(super) fn listening(&self) -> bool {
        self.editor.as_ref().is_some_and(|e| e.listening)
    }
    pub(super) fn disconnect(&mut self, id: &str) {
        self.held.retain(|t| t.device != id);
        if self.repeat.as_ref().is_some_and(|r| r.device == id) {
            self.cancel_repeat();
        }
    }
    fn edge(&mut self, t: &Trigger, v: f32) -> bool {
        // 스틱과 벤더는 가운데가 원점이므로 어느 방향이든 기울였다가 놓으면 다시 입력할 수 있다.
        let (level, on, off) = match t.input {
            Input::Axis(_) | Input::Expression(_, MixParameter::Bend) => {
                ((v - 0.5).abs(), 0.3, 0.15)
            }
            // 일부 버튼은 127 대신 1을 전송한다.
            Input::Midi(Source {
                signal: Signal::Cc(_),
                ..
            }) => (v, 1. / 127., 0.),
            _ => (v, 0.55, 0.45),
        };
        if level <= off {
            self.held.retain(|old| old != t);
        }
        if level < on || self.held.contains(t) {
            return false;
        }
        self.held.push(t.clone());
        true
    }
}
fn chord(key: Key, m: egui::Modifiers) -> Input {
    let mut s = String::new();
    if m.ctrl || m.command {
        s.push_str("Ctrl+");
    }
    if m.alt {
        s.push_str("Alt+");
    }
    if m.shift {
        s.push_str("Shift+");
    }
    s.push_str(&format!("{key:?}"));
    Input::Key(s)
}
impl Shortcuts {
    pub(crate) fn hint(&self, actions: &[A], track: usize) -> String {
        let mut lines = vec![];
        for &action in actions {
            let fits = |n| n == 0 || n == track;
            let describe = |n, name: String| {
                if n == 0 && track != 0 {
                    format!("현재 선택 · {name}")
                } else {
                    name
                }
            };
            let mut names: Vec<_> = self
                .config
                .commands
                .assignments
                .iter()
                .filter_map(|a| {
                    if let Target::Function(s) = a.target
                        && s.action == action
                        && fits(s.track)
                    {
                        Some(describe(s.track, a.trigger.label(&self.config)))
                    } else {
                        None
                    }
                })
                .collect();
            for (d, p) in &self.config.devices {
                for (src, a, n) in p.midi.assignments() {
                    if a == action && fits(n) {
                        names.push(describe(n, format!("{} · {}", display(d), src.label())));
                    }
                }
                for (key, b) in &p.bindings {
                    if legacy(*b) == Some(action)
                        && !self.config.commands.assignments.iter().any(|a| {
                            a.trigger.device == *d
                                && a.trigger.profile_key().as_ref() == Some(key)
                                && !matches!(a.trigger.input, Input::Midi(_))
                        })
                    {
                        names.push(format!("{} · {key}", display(d)));
                    }
                }
            }
            if !names.is_empty() {
                lines.push(format!("{}  {}", action.label(), names.join(" / ")));
            }
        }
        lines.join("\n")
    }
    pub(crate) fn tell(&self, r: &egui::Response, actions: &[A], track: usize) {
        if r.hovered() || r.contains_pointer() {
            let text = self.hint(actions, track);
            if !text.is_empty() {
                r.clone().on_hover_text(&text).on_disabled_hover_text(text);
            }
        }
    }
}
fn legacy(b: Binding) -> Option<A> {
    Some(match b {
        Binding::Play => A::Play,
        Binding::Stop => A::Stop,
        Binding::Click => A::Click,
        Binding::Record => A::Record,
        Binding::Next => A::Next,
        Binding::Previous => A::Previous,
        Binding::Undo => A::Undo,
        Binding::Redo => A::Redo,
        _ => return None,
    })
}
impl Studio {
    fn execute_step(
        &mut self,
        ui: &egui::Ui,
        s: Step,
        name: &str,
        input: Option<f32>,
        switch: bool,
    ) -> bool {
        let a = s.action;
        if let Some(done) = self.workspace_command(ui, a) {
            return done;
        }
        let t = s.track.checked_sub(1).unwrap_or(self.track);
        if a.channel() && t >= self.p.tracks.len() {
            self.status = Status::Error("단축키의 대상 채널을 찾을 수 없습니다.".into());
            return false;
        }
        if matches!(
            a,
            A::Save | A::SaveAs | A::New | A::Open | A::Undo | A::Redo
        ) && !self.idle()
        {
            self.status = Status::Message(format!("정지한 뒤 {} 기능을 사용하세요.", a.label()));
            return false;
        }
        if a == A::Record && !self.tr.playing && self.mode != 1 && self.mode != layout::LIVE_MODE {
            self.status = "녹음은 연주 모드에서 시작하세요.".into();
            return false;
        }
        if matches!(a, A::Undo | A::Redo)
            && !matches!(
                self.mode,
                0 | 1
                    | 2
                    | layout::MIX_MODE
                    | layout::ARRANGE_MODE
                    | layout::LIVE_MODE
                    | layout::VOCAL_MODE
            )
        {
            return false;
        }
        if self.tr.record
            && matches!(
                a,
                A::First | A::End | A::BackBar | A::ForwardBar | A::Seek | A::Previous | A::Next
            )
        {
            return false;
        }
        let end = if a == A::Seek {
            self.shortcuts
                .midi
                .seek
                .map_or_else(|| self.p.playback_end(), |(_, end)| end)
        } else {
            0.
        };
        self.apply_function(
            a,
            t,
            input.unwrap_or(s.value as f32 / 100.).clamp(0., 1.),
            switch,
            name,
            end,
        );
        true
    }

    pub(super) fn function_input(
        &mut self,
        ui: &egui::Ui,
        name: &str,
        input: Input,
        v: f32,
        keyboard: Option<(Key, egui::Modifiers)>,
    ) -> bool {
        let device = zones::physical(name);
        let state = &mut self.shortcuts.commands;
        if let Some(editor) = &mut state.editor {
            if editor.listening && ui.input(|i| i.focused) {
                editor.capture(device, input, v);
            }
            return true;
        }
        let Some(binding) = self.shortcuts.config.commands.find(device, &input) else {
            return false;
        };
        let target = binding.target;
        // 악기 모드의 파형은 egui의 Copy/Cut/Paste와 물리 키 이벤트를 직접 처리한다.
        // 그 외의 사용자 지정 바인딩, MIDI, 매크로는 그대로 실행한다.
        if self.mode == 0
            && self.wave_focus.is_some()
            && matches!(&input, Input::Key(k) if matches!(k.as_str(),"Ctrl+C"|"Ctrl+X"|"Ctrl+V"|"Delete"))
            && matches!(target,Target::Function(step) if matches!(step.action,A::CopyBlocks|A::CutBlocks|A::PasteBlocks))
        {
            return false;
        }
        // 운영체제가 외부 텍스트를 보낸 Ctrl+V는 이전 음표를 붙이지 않는다.
        // Insert나 전용 패드는 뮤지션 내부의 음표 클립보드를 직접 사용한다.
        let paste = matches!(target, Target::Function(step) if step.action == A::PasteBlocks);
        if paste && matches!(&input, Input::Key(k) if k == "Ctrl+V") {
            let external = ui.input(|i| {
                i.events.iter().any(|event| {
                    matches!(event, egui::Event::Paste(s) if s != crate::timeline::NOTE_CLIPBOARD_LABEL)
                })
            });
            if external {
                return false;
            }
        }
        let toggle = matches!(input, Input::Pad(_, PadKind::Toggle));
        let analog = binding.trigger.analog();
        let level = matches!(target,Target::Function(s) if s.action.continuous());
        // 토글은 상태를 보내고, 페이더는 값을 보낸다. 일반 버튼은 눌림만 소비한다.
        if analog && !level {
            if !state.edge(&binding.trigger, v) {
                return true;
            }
        } else if !analog && !toggle && v == 0. {
            return true;
        }
        if !ui.input(|i| i.focused)
            || (ui.input(|i| i.pointer.primary_down())
                && matches!(
                    target,
                    Target::Function(Step {
                        action: A::Undo | A::Redo,
                        ..
                    }) | Target::Macro(_)
                ))
            || ui.ctx().text_edit_focused()
            || ui.ctx().memory(|m| m.top_modal_layer().is_some())
            || self.layout_edit
            || self.reference.is_some()
            || self.loading.is_some()
            || self.shortcuts.open
            || self.shortcuts.editor.is_some()
        {
            return true;
        }
        match target {
            Target::Function(step) => {
                let value = (analog || toggle).then_some(v);
                if self.execute_step(ui, step, name, value, toggle)
                    && let Some((key, modifiers)) = keyboard
                    && crate::timeline::arrow_action(step.action).is_some()
                {
                    let now = ui.input(|i| i.time);
                    self.shortcuts.commands.repeat = Some(HeldArrow {
                        device: name.into(),
                        key,
                        modifiers,
                        action: step.action,
                        mode: self.mode,
                        started: now,
                        next: now + HeldArrow::DELAY,
                    });
                }
            }
            Target::Macro(id) => {
                if let Some(seq) = self
                    .shortcuts
                    .config
                    .commands
                    .macros
                    .iter()
                    .find(|m| m.id == id)
                {
                    // 매크로는 단일 기능만 포함한다. 파일 대화상자 이후 남은 명령을 다른 곡에 실행하지 않는다.
                    let steps = seq.steps.clone();
                    for step in steps {
                        if !self.execute_step(ui, step, name, None, false) {
                            break;
                        }
                        self.flush_midi_seek();
                        if matches!(step.action, A::Save | A::SaveAs | A::New | A::Open) {
                            break;
                        }
                    }
                }
            }
        }
        true
    }
    pub(super) fn hardware_command(&mut self, ui: &egui::Ui, event: &Event) -> bool {
        // MIDI Learn과 일반 단축키가 포트·채널·음표를 다르게 해석하지 않도록 한 번만 분류한다.
        match event {
            Event::MidiCc(name, channel, cc, raw) => {
                return self.midi_input(
                    ui,
                    name,
                    Source {
                        channel: *channel,
                        signal: Signal::Cc(*cc),
                    },
                    *raw,
                );
            }
            Event::Down(name, id, note, velocity) if name.starts_with("MIDI ") => {
                let channel = midi::note_channel(name, *id);
                return self.midi_input(
                    ui,
                    name,
                    Source {
                        channel,
                        signal: Signal::Note(*note),
                    },
                    (velocity * 127.).round() as u8,
                );
            }
            Event::MidiExpression(..) if self.shortcuts.midi.open() => return true,
            _ => {}
        }
        if self.shortcuts.midi.open() || self.shortcuts.identify {
            return false;
        }
        let (name, control, v) = match event {
            Event::Keypad(n, p) => (n, Input::Pad(p.number, p.kind), p.value),
            Event::Pad(n, _, key) => (n, Input::Button(key.clone()), 1.),
            Event::Axis(n, axis, v) => (n, Input::Axis(axis.clone()), (v + 1.) * 0.5),
            Event::Down(n, _, k, _) if n.starts_with("Phone ") => (n, Input::Note(*k), 1.),
            Event::MidiExpression(n, ch, p, v) => (n, Input::Expression(*ch, *p), *v),
            Event::Control(n, p, v) => (n, Input::Expression(0, *p), *v),
            _ => return false,
        };
        if name.starts_with("Phone ") && !self.routes.contains_key(name) {
            return true;
        }
        if matches!(control, Input::Expression(0, MixParameter::Pedal))
            && v < 0.5
            && self.shortcuts.pedals.contains_key(&(name.clone(), 0))
        {
            return false;
        }
        self.function_input(ui, name, control, v, None)
    }

    pub(super) fn key_command(
        &mut self,
        ui: &egui::Ui,
        name: &str,
        key: Key,
        m: egui::Modifiers,
    ) -> bool {
        self.shortcuts.commands.cancel_repeat();
        self.function_input(ui, name, chord(key, m), 1., Some((key, m)))
    }
    pub(super) fn repeat_arrow(&mut self, ui: &egui::Ui) {
        let Some(mut held) = self.shortcuts.commands.repeat.take() else {
            return;
        };
        let (now, down, mods) = ui.input(|i| (i.time, i.key_down(held.key), i.modifiers));
        let down = if held.device == GENERIC {
            down
        } else {
            self.shortcuts
                .pressed
                .contains(&(held.device.clone(), held.key))
        };
        if !down
            // 재생 중에는 누를 때 한 번만 탐색해 렌더러가 연속으로 재시작되는 것을 막는다.
            || self.tr.playing
            || self.loading.is_some()
            || self.reference.is_some()
            || held.mode != self.mode
            || mods.shift != held.modifiers.shift
            || mods.alt != held.modifiers.alt
            || (mods.ctrl || mods.command) != (held.modifiers.ctrl || held.modifiers.command)
            || !self.accepts_commands(ui)
            || egui::Popup::is_any_open(ui.ctx())
            || ui.input(|i| i.pointer.primary_down())
        {
            return;
        }
        if held.due(now) && self.workspace_command(ui, held.action) != Some(true) {
            return;
        }
        self.shortcuts.commands.repeat = Some(held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn trigger(device: &str, input: Input) -> Trigger {
        Trigger {
            device: device.into(),
            input,
        }
    }

    #[test]
    fn navigation_defaults_follow_physical_keys_and_existing_clipboard_chords() {
        let book = Book::default();
        for (scan, action) in [
            (102, A::First),
            (107, A::End),
            (111, A::CutBlocks),
            (110, A::PasteBlocks),
            (65, A::Perform),
            (66, A::EditNotes),
            (87, A::Maximize),
        ] {
            let key = chord(key_name(scan).unwrap(), egui::Modifiers::NONE);
            assert_eq!(
                book.find("USB 1", &key).unwrap().target,
                Target::Function(Step::new(action))
            );
        }
        for (key, action) in [
            (Key::C, A::CopyBlocks),
            (Key::X, A::CutBlocks),
            (Key::V, A::PasteBlocks),
        ] {
            let key = chord(key, egui::Modifiers::CTRL);
            assert_eq!(
                book.find(GENERIC, &key).unwrap().target,
                Target::Function(Step::new(action))
            );
        }
    }

    #[test]
    fn arrow_defaults_distinguish_navigation_selection_edit_and_bar() {
        let mut book = Book::default();
        for (mods, action) in [
            (egui::Modifiers::NONE, A::CursorRight),
            (egui::Modifiers::CTRL, A::MoveRight),
            (egui::Modifiers::SHIFT, A::ExtendRight),
            (egui::Modifiers::ALT, A::ForwardBar),
        ] {
            let input = chord(Key::ArrowRight, mods);
            assert_eq!(
                book.find("USB 1", &input).unwrap().target,
                Target::Function(Step::new(action))
            );
        }
        let input = chord(Key::ArrowLeft, egui::Modifiers::SHIFT);
        book.entries_mut()
            .iter_mut()
            .find(|a| a.trigger.input == input)
            .unwrap()
            .target = Target::Macro(1);
        book.arrow_defaults = false;
        book.add_navigation_defaults();
        assert_eq!(book.find(GENERIC, &input).unwrap().target, Target::Macro(1));
        book.entries_mut().retain(|a| a.trigger.input != input);
        book.add_navigation_defaults();
        assert!(book.find(GENERIC, &input).is_none());
    }

    #[test]
    fn lookup_tracks_replacement_reconnect_and_removal() {
        let mut book = Book::default();
        let key = chord(Key::Home, egui::Modifiers::NONE);
        let fallback = Target::Function(Step::new(A::First));
        assert_eq!(book.find("USB A", &key).unwrap().target, fallback);
        book.assign(trigger("USB A", key.clone()), Target::Macro(1));
        assert_eq!(book.find("USB A", &key).unwrap().target, Target::Macro(1));
        book.assign(trigger("USB A", key.clone()), Target::Macro(2));
        assert_eq!(book.find("USB A", &key).unwrap().target, Target::Macro(2));
        book.rekey("USB A", "USB B");
        assert_eq!(book.find("USB A", &key).unwrap().target, fallback);
        assert_eq!(book.find("USB B", &key).unwrap().target, Target::Macro(2));
        book.remove_device("USB B");
        assert_eq!(book.find("USB B", &key).unwrap().target, fallback);
        assert!(!serde_json::to_string(&book).unwrap().contains("lookup"));
    }

    #[test]
    fn arrow_hold_accelerates_without_burst_after_frame_delay() {
        let mut held = HeldArrow {
            device: GENERIC.into(),
            key: Key::ArrowRight,
            modifiers: egui::Modifiers::NONE,
            action: A::CursorRight,
            mode: 2,
            started: 0.,
            next: HeldArrow::DELAY,
        };
        assert!(!held.due(0.2));
        assert!(held.due(HeldArrow::DELAY));
        let initial = held.next - HeldArrow::DELAY;
        assert!(held.due(1.2));
        let later = held.next - 1.2;
        assert!(later < initial);
        assert!(held.due(8.));
        assert!(held.next - 8. < later);
        assert!(!held.due(8.001));
    }

    #[test]
    fn existing_macro_wins_and_removed_defaults_stay_removed() {
        let mut book: Book = json5::from_str(
            r#"{
            assignments: [{trigger:{device:"Keyboard", input:{Key:"F8"}}, target:{Macro:1}}],
            macros: [{id:1, name:"맞춤", steps:[{action:"Stop",track:0,value:50}]}]
        }"#,
        )
        .unwrap();
        book.add_navigation_defaults();
        let f8 = Input::Key("F8".into());
        let home = Input::Key("Home".into());
        assert_eq!(book.find(GENERIC, &f8).unwrap().target, Target::Macro(1));
        assert!(book.find(GENERIC, &home).is_some());
        book.entries_mut().retain(|a| a.trigger.input != home);
        let mut saved: Book = json5::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
        saved.add_navigation_defaults();
        assert!(saved.find(GENERIC, &home).is_none());
        assert_eq!(saved.find(GENERIC, &f8).unwrap().target, Target::Macro(1));
    }

    #[test]
    fn device_bindings_and_macro_order_survive_settings_round_trip() {
        let mut config = Config::default();
        let book = &mut config.commands;
        let key = chord(Key::S, egui::Modifiers::CTRL);
        let steps = vec![Step::new(A::Stop), Step::new(A::First), Step::new(A::Play)];
        book.macros.push(Sequence {
            id: 1,
            name: "처음부터 다시".into(),
            steps: steps.clone(),
        });
        let sources = [
            trigger("Keyboard A", key.clone()),
            trigger("AI-a", Input::Pad(1, PadKind::Press)),
            trigger(
                "MIDI 1",
                Input::Midi(Source {
                    channel: 10,
                    signal: Signal::Note(36),
                }),
            ),
            trigger("Gamepad 1", Input::Button("North".into())),
        ];
        for t in &sources {
            book.assign(t.clone(), Target::Macro(1));
        }
        let encoded = serde_json::to_string_pretty(&config).unwrap();
        let decoded: Config = json5::from_str(&encoded).unwrap();
        let mut book = decoded.commands;
        assert_eq!(book.macros[0].steps, steps);
        for t in &sources {
            assert_eq!(
                book.find(&t.device, &t.input).unwrap().target,
                Target::Macro(1)
            );
        }
        assert_eq!(
            book.find("Keyboard B", &key).unwrap().target,
            Target::Function(Step::new(A::Save))
        );
        assert!(book.find("AI-b", &sources[1].input).is_none());
        book.assign(sources[1].clone(), Target::Function(Step::new(A::Play)));
        assert_eq!(
            book.find("AI-a", &sources[1].input).unwrap().target,
            Target::Function(Step::new(A::Play))
        );
        book.remove_device("AI-a");
        assert!(book.find("AI-a", &sources[1].input).is_none());
        book.rekey("Keyboard A", "Keyboard C");
        assert_eq!(
            book.find("Keyboard C", &key).unwrap().target,
            Target::Macro(1)
        );
    }

    #[test]
    fn cc_button_and_centered_stick_trigger_once_until_release() {
        let mut s = State::default();
        let cc = trigger(
            "MIDI 1",
            Input::Midi(Source {
                channel: 1,
                signal: Signal::Cc(20),
            }),
        );
        let axis = trigger("Gamepad 1", Input::Axis("LeftStickX".into()));
        assert!(s.edge(&cc, 1. / 127.));
        assert!(!s.edge(&cc, 1.));
        assert!(!s.edge(&cc, 0.));
        assert!(s.edge(&cc, 1.));
        assert!(s.edge(&axis, 0.));
        assert!(!s.edge(&axis, 0.05));
        assert!(!s.edge(&axis, 0.51));
        assert!(s.edge(&axis, 1.));
        s.disconnect("Gamepad 1");
        assert!(s.edge(&axis, 1.));
        assert!(!s.edge(&cc, 1.));
    }

    #[test]
    fn profile_only_takes_over_matching_port_and_signal() {
        let src = Source {
            channel: 1,
            signal: Signal::Cc(7),
        };
        let mut book = Book::default();
        for name in ["MIDI A", "MIDI B"] {
            book.assign(
                trigger(name, Input::Midi(src)),
                Target::Function(Step::new(A::Volume)),
            );
        }
        assert!(book.uses_midi("MIDI A", src));
        let profile:midi::Map=json5::from_str(r#"{name:"Slider", bindings:[{source:{channel:1,signal:{Cc:7}},action:"Volume",mode:"Pickup",track:0}]}"#).unwrap();
        book.reconcile_midi("MIDI A", &profile);
        assert!(!book.uses_midi("MIDI A", src));
        assert!(book.uses_midi("MIDI B", src));
    }
}
