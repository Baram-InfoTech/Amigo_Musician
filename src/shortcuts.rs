//! 앱이 포커스를 가진 동안만 물리 키를 읽는다. 저장하는 내용은 장치별 배정표뿐이다.
#[path = "shortcuts/commands.rs"]
mod commands;
#[path = "shortcuts/connections.rs"]
mod connections;
#[path = "shortcuts/editor.rs"]
mod editor;
#[path = "shortcuts/midi.rs"]
pub(crate) mod midi;
#[path = "shortcuts/zones.rs"]
mod zones;
use super::{Event, Status, Studio, layout, settings};
use crate::formula_input::Number;
use crate::project::input_zones::Device;
use crate::{input::Mapping, project::note_name};
use eframe::egui::{self, Key};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    time::Duration,
};
#[cfg(target_os = "linux")]
#[path = "shortcuts/linux.rs"]
mod native;
#[cfg(windows)]
#[path = "shortcuts/windows.rs"]
mod native;
#[cfg(windows)]
pub(crate) use native::install;

#[cfg(not(any(windows, target_os = "linux")))]
mod native {
    #[derive(Default)]
    pub struct Reader;
    impl Reader {
        pub fn pause(&mut self) {}
        pub fn scan(&mut self) -> Vec<String> {
            vec![]
        }
        pub fn poll(&mut self, _: &mut Vec<super::Stroke>) -> Vec<String> {
            vec![]
        }
    }
}

type Stroke = (String, Key, bool);
const GENERIC: &str = "Keyboard";
const PREFIX: &str = "키보드 · ";
// Linux KEY_*와 Windows Set 1의 공통 물리 키. 언어 및 한영 전환과 무관하다.
fn key_name(scan: u16) -> Option<Key> {
    use Key::*;
    Some(match scan {
        1 => Escape,
        12 => Minus,
        13 => Equals,
        14 => Backspace,
        15 => Tab,
        26 => OpenBracket,
        27 => CloseBracket,
        28 | 96 => Enter,
        39 => Semicolon,
        40 => Quote,
        41 => Backtick,
        43 => Backslash,
        51 => Comma,
        52 => Period,
        53 | 98 => Slash,
        74 => Minus,
        78 => Plus,
        83 => Period,
        71..=73 => [Num7, Num8, Num9][scan as usize - 71],
        75..=77 => [Num4, Num5, Num6][scan as usize - 75],
        79..=81 => [Num1, Num2, Num3][scan as usize - 79],
        82 => Num0,
        102 => Home,
        103 => ArrowUp,
        104 => PageUp,
        105 => ArrowLeft,
        106 => ArrowRight,
        107 => End,
        108 => ArrowDown,
        109 => PageDown,
        110 => Insert,
        111 => Delete,
        2..=11 => [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0][scan as usize - 2],
        16..=25 => [Q, W, E, R, T, Y, U, I, O, P][scan as usize - 16],
        30..=38 => [A, S, D, F, G, H, J, K, L][scan as usize - 30],
        44..=50 => [Z, X, C, V, B, N, M][scan as usize - 44],
        57 => Space,
        59..=68 => [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10][scan as usize - 59],
        87 => F11,
        88 => F12,
        183..=194 => {
            [F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24][scan as usize - 183]
        }
        _ => return None,
    })
}
fn device_id(label: &str, path: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(path.as_bytes());
    format!(
        "{PREFIX}{} · {:02X}{:02X}{:02X}{:02X}",
        label, digest[0], digest[1], digest[2], digest[3]
    )
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
enum Binding {
    #[default]
    Default,
    Disabled,
    Note(u8),
    Play,
    Stop,
    Record,
    Click,
    Undo,
    Redo,
    Previous,
    Next,
}
impl Binding {
    fn label(self) -> &'static str {
        match self {
            Self::Default => "기본값",
            Self::Disabled => "사용 안 함",
            Self::Note(_) => "음표",
            Self::Play => "재생 / 정지",
            Self::Stop => "정지",
            Self::Record => "녹음 / 정지",
            Self::Click => "메트로놈",
            Self::Undo => "실행 취소",
            Self::Redo => "다시 실행",
            Self::Previous => "이전 채널",
            Self::Next => "다음 채널",
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Profile {
    midi: midi::Map,
    axis: Option<String>,
    octave: Option<u8>,
    bindings: BTreeMap<String, Binding>,
}
impl Profile {
    fn resolve(&self, key: &str, map: &Mapping, octave: Option<u8>) -> Binding {
        match self.bindings.get(key).copied().unwrap_or_default() {
            Binding::Default => map
                .keyboard_pitch(key, self.octave.or(octave))
                .map_or(Binding::Disabled, Binding::Note),
            Binding::Note(128..) => Binding::Disabled,
            binding => binding,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    commands: commands::Book,
    separate: bool,
    latency_ms: BTreeMap<String, u16>,
    aliases: BTreeMap<String, String>,
    slots: BTreeMap<String, u64>,
    presets: BTreeMap<String, editor::Preset>,
    devices: BTreeMap<String, Profile>,
}
impl Config {
    fn save(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(settings())?;
        let mut f = tempfile::NamedTempFile::new_in(settings())?;
        serde_json::to_writer_pretty(f.as_file_mut(), self)?;
        f.persist(settings().join("shortcuts.json5"))?;
        Ok(())
    }
}
#[derive(Default)]
pub(crate) struct Shortcuts {
    commands: commands::State,
    config: Config,
    reader: native::Reader,
    devices: Vec<String>,
    pressed: HashSet<(String, Key)>,
    listening: bool,
    scanned: Option<std::time::Instant>,
    lost: BTreeMap<Device, std::time::Instant>,
    // 장치별 마지막 수신음과 첫 배정 결과. 곡이나 설정 파일에는 저장하지 않는다.
    phone_input: BTreeMap<Device, (u8, Option<(usize, u8)>)>,
    // 배정 번호가 바뀌어도 기기를 따라간다. 곡 전환과 무관하게 연결이 끝날 때까지 보관한다.
    phone_surfaces: BTreeMap<String, crate::instrument_surface::Surface>,
    pedals: BTreeMap<(String, u8), HashSet<usize>>,
    midi: midi::State,
    pub(crate) repeat: bool,

    pub open: bool,
    device: String,
    key: Option<Key>,
    note: u8,
    single: bool,
    // 연주 모드의 선택 보기는 녹음 대상이나 악기 모드의 미리듣기 설정을 바꾸지 않는다.
    single_performance: bool,
    identify: bool,
    recent: Option<(Device, String, u8, std::time::Instant)>,
    axes: BTreeMap<(String, String), f32>,
    pad_keys: BTreeMap<String, std::collections::BTreeSet<String>>,
    button: String,
    editor: Option<editor::Editor>,
    forget_phone: Option<(Device, String)>,
}
impl Shortcuts {
    pub fn load() -> Self {
        let mut config: Config = std::fs::read_to_string(settings().join("shortcuts.json5"))
            .ok()
            .and_then(|s| json5::from_str(&s).ok())
            .unwrap_or_default();
        config.commands.add_navigation_defaults();
        Self {
            config,
            device: GENERIC.into(),
            ..Default::default()
        }
    }
    pub(super) fn reset_project(&mut self) {
        self.phone_input.clear();
        self.editor = None;
        self.forget_phone = None;
        self.single = false;
        self.single_performance = false;
        self.identify = false;
        self.pedals.clear();
        self.midi.reset();
        self.commands = Default::default();
        self.repeat = false;
    }
    fn separate(&self) -> bool {
        self.config.separate && !self.devices.is_empty()
    }
    fn midi_binding(&self, device: &str, note: u8) -> Binding {
        let binding = self
            .config
            .devices
            .get(device)
            .and_then(|p| p.bindings.get(&note.to_string()))
            .copied()
            .unwrap_or_default();
        match binding {
            Binding::Default => Binding::Note(note),
            Binding::Note(128..) => Binding::Disabled,
            other => other,
        }
    }
}
impl Studio {
    pub(crate) fn open_shortcuts(&mut self) {
        self.pause_keys();
        self.shortcuts.open = true;
    }
    fn refresh_keys(&mut self) {
        let state = &mut self.shortcuts;
        let devices = if state.config.separate {
            state.reader.scan()
        } else {
            state.reader.pause();
            vec![]
        };
        state.scanned = Some(std::time::Instant::now());
        state.listening = true;
        if state.open || state.editor.is_some() {
            state.reader.pause();
            state.listening = false;
        }
        if state.devices.is_empty() && !devices.is_empty() {
            self.live(Event::Gone(GENERIC.into()));
        }
        let old = std::mem::replace(&mut self.shortcuts.devices, devices.clone());
        for name in old {
            if !devices.contains(&name) {
                self.live(Event::Gone(name));
            }
        }
        for name in devices {
            self.connect_device(name);
        }
    }
    pub(super) fn pause_keys(&mut self) {
        let state = &mut self.shortcuts;
        state.reader.pause();
        state.commands.cancel_repeat();
        state.listening = false;
        let keys = std::mem::take(&mut state.pressed);
        for (device, key) in keys {
            self.live(Event::Up(device, key as u32));
        }
    }
    fn accepts_shortcuts(&self, ui: &egui::Ui) -> bool {
        self.mode != layout::SONG_MODE && self.accepts_commands(ui)
    }

    // 곡 정보에서도 모드 전환은 허용하되 글을 입력하는 동안에는 키를 가로채지 않는다.
    fn accepts_commands(&self, ui: &egui::Ui) -> bool {
        !self.shortcuts.open
            && !self.shortcuts.midi.open()
            && self.shortcuts.editor.is_none()
            && ui.input(|i| i.focused)
            && !ui.ctx().text_edit_focused()
            && ui.ctx().memory(|m| m.top_modal_layer().is_none())
            && !self.layout_edit
    }
    pub(super) fn poll_keys(&mut self, ui: &egui::Ui) -> bool {
        let ctx = ui.ctx();
        let learning = self.shortcuts.commands.listening();
        let commands = self.accepts_commands(ui);
        let ready = commands && self.mode != layout::SONG_MODE;
        if !commands && !(learning && ui.input(|i| i.focused)) {
            self.pause_keys();
            return false;
        }
        if self.shortcuts.config.separate {
            let rescan = !self.shortcuts.listening
                || self
                    .shortcuts
                    .scanned
                    .is_none_or(|at| at.elapsed() >= Duration::from_millis(1250));
            #[cfg(windows)]
            let rescan = rescan || self.shortcuts.reader.changed();
            if rescan {
                self.refresh_keys();
            }
        }
        if self.shortcuts.separate() {
            let mut strokes = vec![];
            let lost = self.shortcuts.reader.poll(&mut strokes);
            let mods = ui.input(|i| i.modifiers);
            for (device, key, pressed) in strokes {
                // Windows Raw Input은 키를 계속 누르는 동안 반복 신호도 보낸다.
                if pressed
                    && (self.shortcuts.pressed.contains(&(device.clone(), key))
                        || self.key_command(ui, &device, key, mods))
                {
                    self.shortcuts.pressed.insert((device, key));
                    consume_command(ui, key);
                    continue;
                }
                if !pressed || (ready && !(mods.command || mods.alt)) {
                    self.keyboard_event(device, key, pressed);
                }
            }
            if !lost.is_empty() {
                for device in lost {
                    self.live(Event::Gone(device));
                }
                self.refresh_keys();
            }
            ctx.request_repaint_after(Duration::from_millis(6));
        }
        // 일반 키보드와 장치별 원시 입력을 동시에 처리하면 같은 명령이 두 번 실행된다.
        if !self.shortcuts.separate() {
            let keys = ui.input(|i| {
                let mut keys = Vec::new();
                for e in &i.events {
                    if matches!(e, egui::Event::Key { repeat: true, .. }) {
                        continue;
                    }
                    if let Some((key, mut mods)) = command_key(e) {
                        // 운영체제가 키와 편집 이벤트를 함께 보낸 경우에도 한 번만 호출한다.
                        mods.ctrl |= mods.command;
                        mods.command = false;
                        if !keys.contains(&(key, mods)) {
                            keys.push((key, mods));
                        }
                    }
                }
                keys
            });
            for (key, mods) in keys {
                if self.key_command(ui, GENERIC, key, mods) {
                    consume_command(ui, key);
                }
            }
        }
        self.repeat_arrow(ui);
        ready
    }
    pub(super) fn merged_keys(&self) -> bool {
        !self.shortcuts.separate()
    }
    pub(super) fn keyboard_event(&mut self, device: String, key: Key, pressed: bool) {
        if !pressed {
            self.shortcuts.pressed.remove(&(device.clone(), key));
            self.live(Event::Up(device, key as u32));
            return;
        }
        if !self.shortcuts.pressed.insert((device.clone(), key)) {
            return;
        }
        self.stroke(
            device,
            key as u32,
            format!("{key:?}"),
            None,
            self.audition_strength,
            true,
        );
    }
    // 눌렀을 때 확정된 모든 레이어를 원래 장치와 키 ID로 함께 놓는다.
    pub(super) fn hardware_event(&mut self, ui: &egui::Ui, event: Event) {
        if self.hardware_command(ui, &event) {
            return;
        }
        match event {
            Event::Control(ref name, ..) | Event::Down(ref name, ..)
                if name.starts_with("Phone ") && !self.routes.contains_key(name) => {}
            Event::Gone(ref name) if name.starts_with("Gamepad ") => {
                self.shortcuts.axes.retain(|(device, _), _| device != name);
                self.live(event);
            }
            Event::Down(name, id, n, v) => self.stroke(
                name,
                id,
                n.to_string(),
                Some(n),
                v,
                self.accepts_shortcuts(ui),
            ),
            Event::Axis(name, axis, v) => {
                self.shortcuts.axes.insert((name, axis), v.abs().min(1.));
            }
            Event::Pad(name, id, key) => {
                self.shortcuts
                    .pad_keys
                    .entry(name.clone())
                    .or_default()
                    .insert(key.clone());
                let axis = self
                    .shortcuts
                    .config
                    .devices
                    .get(&name)
                    .and_then(|p| p.axis.as_ref())
                    .or(self.map.strength_axis.as_ref());
                let v = axis
                    .and_then(|a| self.shortcuts.axes.get(&(name.clone(), a.clone())))
                    .copied()
                    .unwrap_or(self.audition_strength);
                self.stroke(name, id, key, None, v, self.accepts_shortcuts(ui));
            }
            other => self.live(other),
        }
    }
    fn shortcut_action(&mut self, action: Binding) {
        match action {
            Binding::Play | Binding::Record if self.tr.playing => self.stop(),
            Binding::Play => self.start(false),
            Binding::Record if self.mode == 1 || self.mode == crate::layout::LIVE_MODE => {
                self.start(true)
            }
            Binding::Stop => self.stop(),
            Binding::Click => {
                self.rhythm.audible = !self.rhythm.audible;
                self.configure_click();
            }
            Binding::Undo | Binding::Redo if self.idle() => {
                self.history_step(action == Binding::Redo)
            }
            Binding::Previous if !self.tr.record => self.select_track(self.track.saturating_sub(1)),
            Binding::Next if !self.tr.record => {
                self.select_track((self.track + 1).min(self.p.tracks.len() - 1))
            }
            _ => {}
        }
    }
    pub(super) fn shortcut_dialog(&mut self, ctx: &egui::Context) {
        if !self.shortcuts.open {
            return;
        }
        let mut refresh = false;
        let mut close = false;
        let mut changed = false;
        let s = &mut self.shortcuts;
        let dismiss = crate::dialogs::modal(ctx, "device-shortcuts", |ui| {
            ui.set_width(391.);
            ui.heading(crate::i18n::tr("장치별 단축키"));
            ui.horizontal(|ui| {
                if ui
                    .checkbox(&mut s.config.separate, crate::i18n::tr("키보드 구분"))
                    .changed()
                {
                    refresh = true;
                    changed = true;
                }
                refresh |= ui.button(crate::i18n::tr("다시 검색")).clicked();
            });
            if s.config.separate && s.devices.is_empty() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "읽을 수 있는 키보드가 없어 기본 입력을 사용합니다.",
                );
                #[cfg(target_os = "linux")]
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "연결 상태와 /dev/input 키보드 장치의 읽기 권한을 확인하세요.",
                ));
            } else {
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "창이 활성화된 동안 연주에 사용합니다. 장치별 트랙은 입력 장치에서 선택하세요.",
                ));
            }
            let mut devices = s.devices.clone();
            if devices.is_empty() {
                devices.push(GENERIC.into());
            }
            devices.extend(
                self.routes
                    .keys()
                    .filter(|name| name.starts_with("MIDI ") || name.starts_with("Gamepad "))
                    .cloned(),
            );
            if !devices.contains(&s.device) {
                s.device = devices[0].clone();
            }
            let label = |device: &str| {
                self.routes.get(device).map_or_else(
                    || display(device).to_owned(),
                    |&d| format!("{} · {}", zones::label(d), display(device)),
                )
            };
            egui::ComboBox::from_id_salt("device")
                .width(380.)
                .truncate()
                .selected_text(label(&s.device))
                .show_ui(ui, |ui| {
                    for name in devices {
                        ui.selectable_value(&mut s.device, name.clone(), label(&name));
                    }
                });
            ui.separator();
            let midi = s.device.starts_with("MIDI ");
            let pad = s.device.starts_with("Gamepad ");
            let mut buttons: Vec<_> = zones::PAD.iter().map(|s| s.to_string()).collect();
            if pad {
                if let Some(known) = s.pad_keys.get(&s.device) {
                    buttons.extend(
                        known
                            .iter()
                            .filter(|k| !zones::PAD.contains(&k.as_str()))
                            .cloned(),
                    );
                }
                if !buttons.contains(&s.button) {
                    s.button = buttons[0].clone();
                }
            }
            let profile = s.config.devices.entry(s.device.clone()).or_default();
            egui::Grid::new("key-mapping")
                .spacing([15., 10.])
                .show(ui, |ui| {
                    if !midi && !pad {
                        ui.label(crate::i18n::tr("기준 도"));
                        egui::ComboBox::from_id_salt("base")
                            .selected_text(
                                profile
                                    .octave
                                    .map_or("악기 설정".into(), |o| format!("Q = C{o}")),
                            )
                            .show_ui(ui, |ui| {
                                changed |= ui
                                    .selectable_value(&mut profile.octave, None, "악기 설정")
                                    .changed();
                                for o in crate::input::Q_OCTAVES {
                                    changed |= ui
                                        .selectable_value(
                                            &mut profile.octave,
                                            Some(o),
                                            format!("Q = C{o}"),
                                        )
                                        .changed();
                                }
                            });
                        ui.end_row();
                    }
                    if pad {
                        ui.label(crate::i18n::tr("세기 축"));
                        egui::ComboBox::from_id_salt("strength-axis")
                            .selected_text(
                                profile
                                    .axis
                                    .as_deref()
                                    .unwrap_or_else(|| crate::i18n::tr("기본값")),
                            )
                            .show_ui(ui, |ui| {
                                changed |= ui
                                    .selectable_value(
                                        &mut profile.axis,
                                        None,
                                        crate::i18n::tr("기본값"),
                                    )
                                    .changed();
                                for axis in zones::AXES.iter().copied().chain(
                                    s.axes
                                        .keys()
                                        .filter(|(d, a)| d == &s.device && a.starts_with("Axis "))
                                        .map(|(_, a)| a.as_str()),
                                ) {
                                    changed |= ui
                                        .selectable_value(
                                            &mut profile.axis,
                                            Some(axis.into()),
                                            axis,
                                        )
                                        .changed();
                                }
                            });
                        ui.end_row();
                    }
                    ui.label(crate::i18n::tr("입력"));
                    let key = if midi {
                        note_picker(ui, &mut s.note);
                        s.note.to_string()
                    } else if pad {
                        egui::ComboBox::from_id_salt("pad-key")
                            .selected_text(&s.button)
                            .show_ui(ui, |ui| {
                                for k in buttons {
                                    ui.selectable_value(&mut s.button, k.clone(), k);
                                }
                            });
                        s.button.clone()
                    } else {
                        let k = s.key.get_or_insert(Key::Q);
                        egui::ComboBox::from_id_salt("physical-key")
                            .selected_text(k.name())
                            .show_ui(ui, |ui| {
                                for key in (2..=194).filter_map(key_name) {
                                    ui.selectable_value(k, key, key.name());
                                }
                            });
                        format!("{k:?}")
                    };
                    ui.end_row();
                    let mut binding = profile.bindings.get(&key).copied().unwrap_or_default();
                    let before = binding;
                    ui.label(crate::i18n::tr("기능"));
                    egui::ComboBox::from_id_salt("function")
                        .selected_text(crate::i18n::tr(binding.label()))
                        .show_ui(ui, |ui| {
                            for b in [
                                Binding::Default,
                                Binding::Note(if midi { s.note } else { 60 }),
                                Binding::Disabled,
                                Binding::Play,
                                Binding::Stop,
                                Binding::Record,
                                Binding::Click,
                                Binding::Undo,
                                Binding::Redo,
                                Binding::Previous,
                                Binding::Next,
                            ] {
                                if ui
                                    .selectable_label(
                                        binding.label() == b.label(),
                                        crate::i18n::tr(b.label()),
                                    )
                                    .clicked()
                                    && binding.label() != b.label()
                                {
                                    binding = b;
                                }
                            }
                        });
                    ui.end_row();
                    if let Binding::Note(ref mut note) = binding {
                        ui.label(crate::i18n::tr("출력 음표"));
                        note_picker(ui, note);
                        ui.end_row();
                    }
                    if binding != before {
                        if binding == Binding::Default {
                            profile.bindings.remove(&key);
                        } else {
                            profile.bindings.insert(key, binding);
                        }
                        changed = true;
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("이 장치 초기화")).clicked() {
                    *profile = Profile::default();
                    changed = true;
                }
                if ui.button(crate::i18n::tr("닫기")).clicked() {
                    close = true;
                }
            });
        });
        if changed && let Err(e) = s.config.save() {
            self.status = Status::Error(format!("단축키 저장 실패 · {e}"));
        }
        if close || dismiss {
            s.open = false;
        }
        if refresh {
            self.refresh_keys();
        }
    }
}
// 데스크톱 백엔드는 복사·잘라내기·붙여넣기를 Key 대신 별도 이벤트로 보낼 수 있다.
// 텍스트 편집 중에는 이 경로에 진입하지 않는다. 배정하지 않은 입력은 기록 편집기에 남긴다.
fn command_key(event: &egui::Event) -> Option<(Key, egui::Modifiers)> {
    match event {
        egui::Event::Key {
            key,
            physical_key,
            pressed: true,
            modifiers,
            ..
        } => Some((physical_key.unwrap_or(*key), *modifiers)),
        egui::Event::Copy => Some((Key::C, egui::Modifiers::CTRL)),
        egui::Event::Cut => Some((Key::X, egui::Modifiers::CTRL)),
        egui::Event::Paste(_) => Some((Key::V, egui::Modifiers::CTRL)),
        _ => None,
    }
}
fn consume_command(ui: &egui::Ui, key: Key) {
    ui.input_mut(|i| {
        i.events
            .retain(|e| !command_key(e).is_some_and(|(k, _)| k == key))
    });
}
fn display(name: &str) -> &str {
    if name == GENERIC {
        "기본 키보드"
    } else if name.starts_with("Phone ") {
        name.split_once(" · ").map_or(name, |(session, _)| session)
    } else if let Some(pad) = name.strip_prefix("Gamepad · ") {
        pad.split_once(" · ").map_or(pad, |(model, _)| model)
    } else {
        name.strip_prefix("MIDI · ").unwrap_or(name)
    }
}
fn note_picker(ui: &mut egui::Ui, note: &mut u8) {
    ui.horizontal(|ui| {
        ui.add(Number::new(note).range(0..=127));
        ui.label(note_name(*note));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_events_can_be_learned_without_reading_clipboard_contents() {
        for (event, k) in [
            (egui::Event::Copy, Key::C),
            (egui::Event::Cut, Key::X),
            (egui::Event::Paste(String::new()), Key::V),
        ] {
            assert_eq!(command_key(&event), Some((k, egui::Modifiers::CTRL)));
        }
    }
    #[test]
    fn two_keyboards_keep_separate_q_and_release_identity() {
        let mut config = Config {
            separate: true,
            ..Default::default()
        };
        let a = device_id("keyboard", "port-1");
        let b = device_id("keyboard", "port-2");
        config.devices.entry(a.clone()).or_default().octave = Some(4);
        let profile = config.devices.entry(b.clone()).or_default();
        profile.octave = Some(6);
        profile.bindings.insert("F1".into(), Binding::Play);
        profile.bindings.insert("Num2".into(), Binding::Note(80));
        let config: Config = json5::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        let map = Mapping::default();
        let key = key_name(16).unwrap();
        assert_eq!(key, Key::Q);
        assert_eq!(
            config.devices[&a].resolve("Q", &map, None),
            Binding::Note(60)
        );
        assert_eq!(
            config.devices[&b].resolve("Q", &map, None),
            Binding::Note(84)
        );
        assert_eq!(
            config.devices[&b].resolve("Num2", &map, None),
            Binding::Note(80)
        );
        assert_eq!(config.devices[&b].resolve("F1", &map, None), Binding::Play);
        let mut state = Shortcuts::default();
        assert!(state.pressed.insert((a.clone(), key)));
        assert!(!state.pressed.insert((a.clone(), key)));
        assert!(state.pressed.insert((b.clone(), key)));
        state.pressed.remove(&(a, key));
        assert!(state.pressed.contains(&(b, key)));
    }
    #[test]
    fn independent_midi_ports_can_remap_the_same_note() {
        let mut state = Shortcuts::default();
        state
            .config
            .devices
            .entry("MIDI 1 · Synth".into())
            .or_default()
            .bindings
            .insert("60".into(), Binding::Note(84));
        state
            .config
            .devices
            .get_mut("MIDI 1 · Synth")
            .unwrap()
            .bindings
            .insert("61".into(), Binding::Record);
        assert_eq!(state.midi_binding("MIDI 0 · Synth", 60), Binding::Note(60));
        assert_eq!(state.midi_binding("MIDI 1 · Synth", 60), Binding::Note(84));
        assert_eq!(state.midi_binding("MIDI 0 · Synth", 61), Binding::Note(61));
        assert_eq!(state.midi_binding("MIDI 1 · Synth", 61), Binding::Record);
    }
}
