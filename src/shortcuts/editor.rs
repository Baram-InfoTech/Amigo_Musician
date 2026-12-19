//! 장치의 실제 이름은 로컬에, 악보에서 쓰는 영역은 적용할 때만 프로젝트에 반영한다.
use super::{zones::*, *};
use crate::formula_input::Number;
use crate::instrument_surface::Surface;
use crate::{
    project::{Project, input_zones::*},
    ui_theme::Palette,
};
use egui::{Button, ComboBox, RichText, Ui};
use std::collections::BTreeSet;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Preset {
    zones: Vec<Zone>,
    tracks: Vec<String>,
    patches: Vec<String>,
}
impl Preset {
    fn capture(p: &Project, zones: &[Zone]) -> Self {
        Self {
            zones: zones.to_vec(),
            tracks: p.tracks.iter().map(|t| t.name.clone()).collect(),
            patches: p.patches.iter().map(|p| p.name.clone()).collect(),
        }
    }
    fn restore(&self, p: &Project) -> (Vec<Zone>, usize) {
        let mut zones = self.zones.clone();
        let mut missing = 0;
        for t in zones.iter_mut().flat_map(|z| &mut z.targets) {
            // 다른 곡에서는 같은 번호의 무관한 악기 대신 이름이 일치하는 대상을 찾는다.
            let dest = match *t {
                Target::Selected => continue,
                Target::Track(i) => self
                    .tracks
                    .get(i)
                    .and_then(|name| {
                        p.tracks
                            .get(i)
                            .filter(|s| &s.name == name)
                            .map(|_| i)
                            .or_else(|| p.tracks.iter().position(|s| &s.name == name))
                    })
                    .map(Target::Track),
                Target::Patch(i) => self
                    .patches
                    .get(i)
                    .and_then(|name| {
                        p.patches
                            .get(i)
                            .filter(|s| &s.name == name)
                            .map(|_| i)
                            .or_else(|| p.patches.iter().position(|s| &s.name == name))
                    })
                    .map(Target::Patch),
            };
            if dest.is_none() {
                missing += 1;
            }
            *t = dest.unwrap_or(Target::Selected);
        }
        (zones, missing)
    }
}
#[derive(Default)]
pub(super) struct Editor {
    zones: Vec<Zone>,
    device: Device,
    index: usize,
    key: String,
    preset: String,
    message: String,
    drag: Option<(String, bool)>,
    slots: BTreeMap<String, u64>,
    aliases: BTreeMap<String, String>,
    latency_ms: BTreeMap<String, u16>,
}
fn target_name(p: &Project, t: Target) -> String {
    match t {
        Target::Selected => crate::i18n::tr("대표 · 현재 선택").into(),
        Target::Track(i) => format!(
            "{:02} · {}  /  {}",
            i + 1,
            p.tracks[i].name,
            p.patches[p.tracks[i].patch].name
        ),
        Target::Patch(i) => format!("{} · {}", crate::i18n::tr("악기"), p.patches[i].name),
    }
}
fn target_picker(ui: &mut Ui, p: &Project, t: &mut Target) {
    let dialog = ui.layer_id();
    ComboBox::from_id_salt("target")
        .width(ui.available_width().clamp(110., 300.))
        .truncate()
        .selected_text(target_name(p, *t))
        .height(190.)
        .show_ui(ui, |ui| {
            ui.ctx().set_sublayer(dialog, ui.layer_id());
            ui.selectable_value(t, Target::Selected, crate::i18n::tr("대표 · 현재 선택"));
            ui.separator();
            for i in 0..p.tracks.len() {
                ui.selectable_value(t, Target::Track(i), target_name(p, Target::Track(i)));
            }
            ui.separator();
            for (i, patch) in p.patches.iter().enumerate().filter(|(_, p)| !p.auxiliary) {
                ui.selectable_value(
                    t,
                    Target::Patch(i),
                    format!("{} · {}", crate::i18n::tr("악기"), patch.name),
                );
            }
        });
}
fn layout_name(layout: Layout) -> &'static str {
    crate::i18n::tr(match layout {
        Layout::Piano => "피아노",
        Layout::Drums => "드럼 패드",
        Layout::Chromatic => "반음계",
        Layout::Custom => "사용자 지정",
        Layout::Shortcuts => "기능 전용",
    })
}
fn surface_name(surface: &Surface) -> &'static str {
    crate::i18n::tr(match surface {
        Surface::Keys => "피아노",
        Surface::Drums(_) => "드럼 패드",
        Surface::Strings => "현악기",
        Surface::Wind => "관악기",
        Surface::Keypad => "키패드",
        Surface::Gallery => "보관함",
    })
}
fn key_label(key: &str) -> &str {
    key.strip_prefix("Num").unwrap_or(key)
}
fn zone_color(i: usize, dark: bool) -> egui::Color32 {
    let rgb = egui::Color32::from_rgb;
    if dark {
        [
            rgb(37, 104, 107),
            rgb(69, 86, 148),
            rgb(126, 75, 47),
            rgb(109, 69, 130),
        ][i % 4]
    } else {
        [
            rgb(173, 227, 217),
            rgb(191, 209, 251),
            rgb(251, 209, 173),
            rgb(227, 200, 244),
        ][i % 4]
    }
}

impl Editor {
    pub(super) fn sync_devices(&mut self, config: &Config) {
        // 편집 중 추가된 장치만 합치고 사용자가 바꾼 번호는 유지한다.
        self.slots.retain(|id, _| config.slots.contains_key(id));
        for (id, &slot) in &config.slots {
            if self.slots.contains_key(id) {
                continue;
            }
            let free = |n| {
                !self
                    .slots
                    .iter()
                    .any(|(key, &v)| kind(key) == kind(id) && v == n)
            };
            let number = if free(slot) {
                slot
            } else {
                (1..=u64::MAX).find(|&n| free(n)).unwrap_or(slot)
            };
            self.slots.insert(id.clone(), number);
        }
        for (key, delay) in &config.latency_ms {
            self.latency_ms.entry(key.clone()).or_insert(*delay);
        }
        for (key, label) in &config.aliases {
            self.aliases
                .entry(key.clone())
                .or_insert_with(|| label.clone());
        }
    }
    fn select(&mut self, d: Device) {
        self.device = d;
        self.index = self
            .zones
            .iter()
            .position(|z| z.device == d)
            .unwrap_or(self.zones.len());
        self.key.clear();
    }
    fn add(&mut self, mut zone: Zone) {
        if self
            .zones
            .iter()
            .any(|z| z.device == zone.device && z.name == zone.name)
        {
            zone.name = format!(
                "영역 {}",
                self.zones
                    .iter()
                    .filter(|z| z.device == zone.device)
                    .count()
                    + 1
            );
        }
        self.index = self.zones.len();
        self.key.clear();
        self.zones.push(zone);
    }
    fn picker(&mut self, ui: &mut Ui, devices: &BTreeMap<Device, String>) {
        let mut choices: BTreeSet<_> = devices
            .keys()
            .copied()
            .chain(self.zones.iter().map(|z| z.device))
            .collect();
        choices.insert(self.device);
        for kind in [
            DeviceKind::Keyboard,
            DeviceKind::Midi,
            DeviceKind::Gamepad,
            DeviceKind::Phone,
        ] {
            let next = (1..=u64::MAX)
                .find(|&number| !choices.contains(&Device { kind, number }))
                .unwrap_or(1);
            choices.insert(Device { kind, number: next });
        }
        ui.horizontal_wrapped(|ui| {
            let mut next = self.device;
            ComboBox::from_id_salt("slot")
                .width(175.)
                .height(220.)
                .selected_text(label(self.device))
                .show_ui(ui, |ui| {
                    for d in choices {
                        let marker = if devices.contains_key(&d) {
                            "●"
                        } else {
                            "○"
                        };
                        ui.selectable_value(&mut next, d, format!("{marker}  {}", label(d)));
                    }
                });
            if next != self.device {
                self.select(next);
            }
            if let Some(name) = devices.get(&self.device) {
                let key = physical(name).to_owned();
                ui.label(crate::i18n::tr("별명"));
                ui.add(
                    egui::TextEdit::singleline(self.aliases.entry(key.clone()).or_default())
                        .desired_width(108.)
                        .hint_text(crate::i18n::tr("장치 별명")),
                );
                if name == GENERIC {
                    ui.weak(crate::i18n::tr("기본 입력"));
                    return;
                }
                ui.label(crate::i18n::tr("번호"));
                let mut num = self.device.number;
                if ui.add(Number::new(&mut num).range(1..=u64::MAX)).changed() {
                    let old = self.device;
                    for (id, slot) in &mut self.slots {
                        if kind(id) == old.kind && *slot == num {
                            *slot = old.number;
                        }
                    }
                    self.slots.insert(key, num);
                    self.select(Device {
                        kind: old.kind,
                        number: num,
                    });
                }
            } else {
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "미연결 · 연결 전에 미리 설정할 수 있습니다.",
                ));
            }
        });
        if let Some(name) = devices.get(&self.device) {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::tr("녹음 지연 보정"));
                let delay = self
                    .latency_ms
                    .entry(physical(name).to_owned())
                    .or_default();
                ui.add(Number::new(delay).range(0..=500).suffix(" ms"))
                    .on_hover_text(crate::i18n::tr("음표와 제어 명령을 앞당겨 기록합니다."));
                let text = RichText::new(display(name)).small().weak();
                ui.add(egui::Label::new(text).truncate())
                    .on_hover_text(display(name));
            });
        }
    }
    fn zone_tabs(&mut self, ui: &mut Ui, p: &Project) {
        let d = self.device;
        ui.horizontal_wrapped(|ui| {
            for (i, z) in self.zones.iter().enumerate().filter(|(_, z)| z.device == d) {
                let selected = i == self.index;
                let mut b = Button::new(&z.name);
                if selected {
                    b = b.fill(zone_color(i, ui.visuals().dark_mode));
                }
                if ui.add(b).clicked() {
                    self.index = i;
                    self.key.clear();
                }
            }
            if d.kind == DeviceKind::Keyboard {
                for (name, lower) in [("+ Q줄", false), ("+ Z줄", true)] {
                    if ui.button(name).clicked() {
                        self.add(default_zone(d, lower));
                    }
                }
            }
            if d.kind == DeviceKind::Midi
                && !self.zones.iter().any(|z| z.device == d)
                && ui
                    .button(crate::i18n::tr("건반 1 + 패드 10"))
                    .on_hover_text(crate::i18n::tr(
                        "장치에서도 건반은 MIDI 1번, 패드는 10번으로 설정하세요.",
                    ))
                    .clicked()
            {
                self.add_midi_split(p);
            }
            if ui.button(crate::i18n::tr("+ 영역")).clicked() {
                let mut zone = default_zone(d, false);
                zone.name = format!(
                    "영역 {}",
                    self.zones.iter().filter(|z| z.device == d).count() + 1
                );
                if d.kind == DeviceKind::Keyboard {
                    zone.keys.clear();
                    zone.layout = Layout::Chromatic;
                }
                self.add(zone);
            }
        });
    }

    fn add_midi_split(&mut self, p: &Project) {
        let d = self.device;
        let mut keys = default_zone(d, false);
        keys.name = "건반".into();
        keys.midi_channel = Some(1);
        let mut pads = default_zone(d, false);
        pads.name = "패드".into();
        pads.midi_channel = Some(10);
        pads.layout = Layout::Drums;
        pads.range = [36, 43];
        // 곡에 해당 음색이 없으면 현재 선택을 유지하고 사용자가 대상을 고르게 한다.
        for (zone, name) in [(&mut keys, "Studio Piano"), (&mut pads, "Studio Kit")] {
            if let Some(i) = p.tracks.iter().position(|t| {
                p.patches
                    .get(t.patch)
                    .is_some_and(|patch| patch.name == name)
            }) {
                zone.targets = vec![Target::Track(i)];
            }
        }
        self.add(keys);
        self.add(pads);
        self.message =
            "장치 전송 채널을 건반 1, 패드 10으로 맞추고 두 영역의 연주 대상을 확인하세요.".into();
    }
    fn key_grid(&mut self, ui: &mut Ui, extra: Option<&BTreeSet<String>>) {
        let pad = self.device.kind == DeviceKind::Gamepad;
        let mut rows = if pad {
            let mut buttons = PAD.iter().map(|k| k.to_string()).collect::<Vec<_>>();
            if let Some(extra) = extra {
                buttons.extend(extra.iter().filter(|k| !PAD.contains(&k.as_str())).cloned());
            }
            buttons.chunks(5).map(|v| v.to_vec()).collect()
        } else {
            let keys: Vec<_> = (2..=194)
                .filter_map(key_name)
                .map(|k| format!("{k:?}"))
                .collect();
            let mut rows: Vec<_> = keys[37..].chunks(12).map(|v| v.to_vec()).collect();
            for (a, b) in [(0, 10), (10, 20), (20, 29), (29, 36), (36, 37)] {
                rows.push(keys[a..b].to_vec());
            }
            rows
        };
        let width = ui.available_width();
        let cell = (width - 3.) / if pad { 5. } else { 12. };
        let mut changed = None;
        let active = self.index;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(3., 3.);
            for (j, row) in rows.drain(..).enumerate() {
                ui.horizontal(|ui| {
                    if !pad && j >= 2 {
                        ui.add_space(cell * (j - 2) as f32 * 0.4);
                    }
                    for key in row {
                        let chosen = self.zones[active].keys.contains(&key);
                        let other = self
                            .zones
                            .iter()
                            .position(|z| z.device == self.device && z.keys.contains(&key));
                        let mut b = Button::new(RichText::new(key_label(&key)).small())
                            .truncate()
                            .sense(egui::Sense::click_and_drag());
                        if let Some(i) = if chosen { Some(active) } else { other } {
                            b = b.fill(zone_color(i, ui.visuals().dark_mode));
                        }
                        if key == self.key {
                            b = b.stroke((1.5, Palette::of(ui).accent));
                        }
                        let w = if key == "Space" { cell * 7. } else { cell };
                        let response = ui.add_sized([w - 3., 23.], b);
                        if response.clicked() || response.drag_started() {
                            self.drag = Some((key.clone(), !chosen));
                            changed = Some((key.clone(), !chosen));
                        } else if ui.input(|i| i.pointer.primary_down())
                            && response.contains_pointer()
                            && let Some((last, value)) = &mut self.drag
                            && *last != key
                        {
                            *last = key.clone();
                            changed = Some((key.clone(), *value));
                        }
                    }
                });
            }
        });
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }
        if let Some((key, add)) = changed {
            self.key = key.clone();
            let z = &mut self.zones[active];
            if add && !z.keys.contains(&key) {
                z.keys.push(key.clone());
            }
            if !add {
                z.keys.retain(|k| k != &key);
                z.notes.remove(&key);
            }
        }
        ui.weak(crate::i18n::paragraph(
            ui,
            "클릭 또는 드래그로 키를 추가·제외합니다. 영역을 겹치면 함께 울립니다.",
        ));
    }
    fn fields(
        &mut self,
        ui: &mut Ui,
        p: &Project,
        extra: Option<&BTreeSet<String>>,
        surface: Option<&Surface>,
    ) {
        if self
            .zones
            .get(self.index)
            .is_none_or(|z| z.device != self.device)
        {
            ui.label(crate::i18n::paragraph(
                ui,
                "영역이 없으면 현재 선택한 악기나 채널을 연주합니다.",
            ));
            return;
        }
        let i = self.index;
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("영역 이름"));
            ui.add(egui::TextEdit::singleline(&mut self.zones[i].name).desired_width(156.));
            if ui.button(crate::i18n::tr("영역 삭제")).clicked() {
                self.zones.remove(i);
                self.select(self.device);
            }
        });
        if i != self.index || i >= self.zones.len() {
            return;
        }
        let z = &mut self.zones[i];
        let mut remove = None;
        for (j, t) in z.targets.iter_mut().enumerate() {
            ui.push_id(j, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::i18n::tr(if j == 0 {
                        "연주 대상"
                    } else {
                        "선택 층"
                    }));
                    let previous = *t;
                    target_picker(ui, p, t);
                    if j == 0
                        && *t != previous
                        && z.device.kind == DeviceKind::Keyboard
                        && z.layout == Layout::Piano
                        && let Some((_, patch)) = target(p, *t, 0, None)
                        && *t != Target::Selected
                        && p.patches[patch].family == crate::project::Family::Drums
                    {
                        z.layout = Layout::Drums;
                    }
                    if j > 0 && ui.small_button(crate::i18n::tr("제거")).clicked() {
                        remove = Some(j);
                    }
                    if j == 0 && ui.small_button(crate::i18n::tr("+ 레이어")).clicked() {
                        remove = Some(usize::MAX);
                    }
                })
            });
        }
        if z.targets
            .iter()
            .any(|t| matches!(*t,Target::Patch(patch) if !p.tracks.iter().any(|t|t.patch==patch)))
        {
            ui.weak(crate::i18n::paragraph(
                ui,
                "채널이 없는 악기입니다. 녹음하려면 ‘채널 자동 생성 및 적용’을 선택하세요.",
            ));
        }
        if let Some(j) = remove {
            if j == usize::MAX {
                z.targets.push(Target::Selected);
            } else {
                z.targets.remove(j);
            }
        }
        ui.horizontal_wrapped(|ui| {
            if z.device.kind == DeviceKind::Midi {
                ui.label(crate::i18n::tr("MIDI 채널"));
                ComboBox::from_id_salt("midi-channel")
                    .width(60.)
                    .selected_text(
                        z.midi_channel
                            .map_or_else(|| crate::i18n::tr("전체").into(), |n| n.to_string()),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut z.midi_channel, None, crate::i18n::tr("전체"));
                        for n in 1..=16 {
                            ui.selectable_value(&mut z.midi_channel, Some(n), n.to_string());
                        }
                    });
            }
            ui.label(crate::i18n::tr("배치"));
            let before = z.layout;
            let auto = z.follows_surface();
            let selection = if auto {
                format!(
                    "{} · {}",
                    crate::i18n::tr("자동"),
                    surface.map_or("…", surface_name)
                )
            } else {
                layout_name(z.layout).into()
            };
            ComboBox::from_id_salt("layout")
                .selected_text(selection)
                .show_ui(ui, |ui| {
                    if z.device.kind == DeviceKind::Phone {
                        if ui
                            .selectable_label(auto, crate::i18n::tr("자동 · 인스트루먼트"))
                            .clicked()
                        {
                            if !matches!(z.layout, Layout::Piano | Layout::Drums) {
                                z.layout = Layout::Piano;
                            }
                            z.layout_locked = false;
                        }
                        ui.separator();
                    }
                    for kind in [
                        Layout::Piano,
                        Layout::Drums,
                        Layout::Chromatic,
                        Layout::Custom,
                        Layout::Shortcuts,
                    ] {
                        if ui
                            .selectable_label(!auto && z.layout == kind, layout_name(kind))
                            .clicked()
                        {
                            z.layout = kind;
                            z.layout_locked = z.device.kind == DeviceKind::Phone
                                && matches!(kind, Layout::Piano | Layout::Drums);
                        }
                    }
                });
            if before != z.layout
                && z.device.kind == DeviceKind::Midi
                && z.layout == Layout::Drums
                && z.range == [0, 127]
            {
                z.range[0] = 36;
            }
            if before != z.layout && z.layout == Layout::Shortcuts {
                z.notes.clear();
            }
            if z.layout == Layout::Chromatic
                || (z.layout == Layout::Piano && named_keys(z.device.kind))
            {
                ui.label(crate::i18n::tr("첫 음"));
                note_picker(ui, &mut z.base);
            }
            if z.layout != Layout::Shortcuts {
                ui.label(crate::i18n::tr("전조"));
                ui.add(
                    Number::new(&mut z.transpose)
                        .range(-127..=127)
                        .suffix(&format!(" {}", crate::i18n::tr("반음"))),
                );
            }
        });
        if z.layout == Layout::Shortcuts {
            ui.weak(crate::i18n::paragraph(
                ui,
                "이 영역은 연주하지 않습니다. 기능은 이 PC의 단축키 설정에서 지정하세요.",
            ));
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::tr("세기 배율"));
                ui.add(Number::slider(&mut z.strength, 0.0..=1.0).fixed_decimals(2));
                if z.follows_surface() && surface.is_none() {
                    ui.weak(format!(
                        "{} · {}",
                        crate::i18n::tr("악기 선택 전"),
                        layout_name(z.layout)
                    ));
                } else if z.follows_surface() && matches!(surface, Some(Surface::Drums(_))) {
                    ui.weak(crate::i18n::tr("같은 음 우선, 없으면 패드 순서로 배정"));
                } else if z.follows_surface() {
                    ui.weak(crate::i18n::tr("인스트루먼트의 음높이 사용"));
                } else if z.layout == Layout::Drums {
                    ui.weak(if z.device.kind == DeviceKind::Phone {
                        "같은 음 우선, 없으면 순서대로 배정"
                    } else {
                        "사용 가능한 음만 차례로 배정"
                    });
                }
            });
        }
        if named_keys(z.device.kind) {
            if z.keys.is_empty() {
                ui.colored_label(
                    Palette::of(ui).warning,
                    crate::i18n::tr("사용할 키를 선택하세요."),
                );
            }
            self.key_grid(ui, extra);
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::tr("입력 음역"));
                note_picker(ui, &mut z.range[0]);
                ui.label("~");
                note_picker(ui, &mut z.range[1]);
                if z.range[0] > z.range[1] {
                    ui.colored_label(Palette::of(ui).warning, crate::i18n::tr("음역 확인"));
                }
            });
        }
        let z = &mut self.zones[i];
        if z.layout == Layout::Shortcuts {
            return;
        }
        let keys = if named_keys(z.device.kind) {
            z.keys.clone()
        } else {
            (z.range[0]..=z.range[1]).map(|n| n.to_string()).collect()
        };
        if !keys.contains(&self.key) {
            self.key = keys.first().cloned().unwrap_or_default();
        }
        if keys.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("개별 키"));
            ComboBox::from_id_salt("custom-key")
                .selected_text(key_label(&self.key))
                .height(130.)
                .show_ui(ui, |ui| {
                    for k in keys {
                        let mut name = key_label(&k).to_string();
                        if let Some(&n) = z.notes.get(&k) {
                            name.push_str(&format!(" → {}", note_name(n)));
                        }
                        ui.selectable_value(&mut self.key, k, name);
                    }
                });
            let mut override_note = z.notes.contains_key(&self.key);
            if ui
                .checkbox(&mut override_note, crate::i18n::tr("출력 지정"))
                .changed()
            {
                if override_note {
                    z.notes.insert(self.key.clone(), z.base);
                } else {
                    z.notes.remove(&self.key);
                }
            }
            if let Some(note) = z.notes.get_mut(&self.key) {
                note_picker(ui, note);
            }
        });
    }
    fn preset_bar(&mut self, ui: &mut Ui, p: &Project, config: &mut Config) {
        ui.horizontal_wrapped(|ui|{
            ui.add(egui::TextEdit::singleline(&mut self.preset).hint_text(crate::i18n::tr("프리셋 이름")).desired_width(116.));
            if ui.add_enabled(!self.preset.trim().is_empty(),Button::new(if config.presets.contains_key(&self.preset){"덮어쓰기"}else{"프리셋 저장"})).clicked(){
                config.presets.insert(self.preset.clone(),Preset::capture(p,&self.zones));
                self.message=match config.save(){Ok(())=>"이 PC에 프리셋을 저장했습니다.".into(),Err(e)=>e.to_string()};
            }
            ComboBox::from_id_salt("preset").selected_text(crate::i18n::tr("불러오기")).show_ui(ui,|ui|{
                if config.presets.is_empty(){ui.weak(crate::i18n::tr("저장된 프리셋 없음"));}
                for (name,preset) in &config.presets {
                    if ui.selectable_label(false,name).clicked(){
                        let (zones,missing)=preset.restore(p);
                        self.zones=zones;
                        self.preset=name.clone();
                        self.select(self.zones.first().map_or(self.device,|z|z.device));
                        self.message=if missing==0{String::new()}else{format!("일치하는 이름이 없어 {missing}개 대상을 대표 입력으로 변경했습니다.")};
                    }
                }
            });
        });
    }
}
impl Studio {
    fn open_zones(&mut self, device: Device) {
        self.pause_keys();
        let mut editor = Editor {
            zones: self.p.song_info.input_zones.clone(),
            slots: self.shortcuts.config.slots.clone(),
            aliases: self.shortcuts.config.aliases.clone(),
            latency_ms: self.shortcuts.config.latency_ms.clone(),
            ..Default::default()
        };
        for (name, d) in &self.routes {
            editor.slots.insert(physical(name).to_owned(), d.number);
        }
        editor.select(device);
        self.shortcuts.editor = Some(editor);
    }
    pub(crate) fn input_panel(&mut self, ui: &mut Ui) {
        let idle = self.idle();
        let devices = self.input_devices();
        ui.add_enabled_ui(idle, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::tr("영역 편집…")).clicked() {
                    self.open_zones(Device::default());
                }
                if ui.button(crate::i18n::tr("MIDI 매핑…")).clicked() {
                    self.shortcuts.open_midi(None);
                }
                if ui.button(crate::i18n::tr("단축키·매크로…")).clicked() {
                    self.shortcuts.open_commands(midi::Action::Save, 0);
                }
                if ui.button(crate::i18n::tr("장치별 설정…")).clicked() {
                    self.open_shortcuts();
                }
                if ui
                    .selectable_label(self.shortcuts.identify, crate::i18n::tr("장치 식별"))
                    .clicked()
                {
                    self.shortcuts.identify ^= true;
                }
            });
            if self.shortcuts.identify {
                ui.weak(crate::i18n::paragraph(ui, "확인할 키나 버튼을 누르세요."));
            }
        });
        self.zone_mode(ui);
        let mut new = None;
        for (d, name) in devices {
            let recent = self
                .shortcuts
                .recent
                .as_ref()
                .filter(|(dev, _, _, at)| *dev == d && at.elapsed().as_secs_f32() < 1.5);
            ui.separator();
            let title = self.device_title(d, &name);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        idle,
                        Button::new(RichText::new(title).strong())
                            .selected(recent.is_some())
                            .truncate(),
                    )
                    .on_hover_text(display(&name))
                    .clicked()
                {
                    new = Some(d);
                }
                if let Some((_, key, ch, _)) = recent {
                    if *ch == 0 {
                        ui.colored_label(Palette::of(ui).accent, key_label(key));
                    } else {
                        ui.colored_label(Palette::of(ui).accent, format!("CH {ch:02} · {key}"));
                    }
                }
            });
            let delay = self.input_latency(&name);
            ui.horizontal_wrapped(|ui| {
                let state = if name == GENERIC {
                    "기본 입력"
                } else {
                    "● 연결됨"
                };
                ui.colored_label(Palette::of(ui).accent, RichText::new(state).small());
                if delay != 0 {
                    ui.small(format!("보정 {delay} ms"));
                }
            });
            if name != GENERIC {
                ui.add(egui::Label::new(RichText::new(display(&name)).small().weak()).truncate())
                    .on_hover_text(display(&name));
            }
            if let Some(surface) = self.shortcuts.phone_surfaces.get(&name) {
                ui.small(format!(
                    "{} · {}",
                    crate::i18n::tr("악기 연주면"),
                    surface_name(surface)
                ));
            }
            if let Some(&(key, hit)) = self.shortcuts.phone_input.get(&d) {
                let input = format!("수신 {} ({key})", note_name(key));
                if let Some((track, note)) = hit {
                    ui.small(format!("{input} → {:02} · {}", track + 1, note_name(note)));
                } else {
                    ui.colored_label(Palette::of(ui).warning, format!("{input} · 배정된 음 없음"));
                }
            }
            let mut assigned = false;
            for z in self
                .p
                .song_info
                .input_zones
                .iter()
                .filter(|z| z.device == d)
            {
                assigned = true;
                let target = z
                    .targets
                    .iter()
                    .map(|t| target_name(&self.p, *t))
                    .collect::<Vec<_>>()
                    .join(" + ");
                let text = format!(
                    "{}  ›  {}",
                    z.name,
                    if z.layout == Layout::Shortcuts {
                        "기능 전용"
                    } else {
                        &target
                    }
                );
                let text = if let Some(ch) = z.midi_channel {
                    format!("CH {ch:02} · {text}")
                } else {
                    text
                };
                let active = recent.is_some_and(|(_, k, ch, _)| {
                    if !z.accepts_channel(*ch) {
                        return false;
                    }
                    if named_keys(d.kind) {
                        z.keys.contains(k)
                    } else {
                        k.parse::<u8>()
                            .is_ok_and(|n| (z.range[0]..=z.range[1]).contains(&n))
                    }
                });
                ui.add(
                    egui::Label::new(RichText::new(&text).small().color(if active {
                        Palette::of(ui).accent
                    } else {
                        Palette::of(ui).text
                    }))
                    .truncate(),
                )
                .on_hover_text(text);
            }
            if !assigned {
                ui.small(crate::i18n::tr("대표 · 현재 선택"));
            }
            if d.kind == DeviceKind::Phone {
                self.phone_actions(ui, d, physical(&name), true);
            }
        }
        for (d, id) in self.missing_devices() {
            ui.separator();
            let resumable = d.kind == DeviceKind::Phone
                && self
                    .server
                    .as_ref()
                    .is_some_and(|server| server.pairing.can_resume(&id, None));
            let status = match self.shortcuts.lost.get(&d) {
                Some(t) if t.elapsed().as_secs() < 4 => "연결 끊김",
                _ if id.is_empty() => "미연결",
                _ if d.kind == DeviceKind::Phone && self.server.is_none() => "연결 닫힘",
                None if d.kind == DeviceKind::Phone && !resumable => "미연결",
                Some(_) if d.kind == DeviceKind::Phone && !resumable => {
                    "재연결 만료 · 다시 연결하세요"
                }
                _ => "재연결 대기",
            };
            let title = self.device_title(d, &id);
            if ui
                .add_enabled(idle, Button::new(&title).truncate())
                .on_hover_text(&title)
                .clicked()
            {
                new = Some(d);
            }
            ui.colored_label(
                Palette::of(ui).warning,
                RichText::new(format!("○ {status}")).small(),
            );
            if d.kind == DeviceKind::Phone {
                self.phone_actions(ui, d, &id, resumable);
            } else if !id.is_empty() {
                ui.add(egui::Label::new(RichText::new(display(&id)).small().weak()).truncate())
                    .on_hover_text(display(&id));
            }
        }
        if let Some(d) = new {
            self.open_zones(d);
        }
        ui.separator();
    }
    fn phone_actions(&mut self, ui: &mut Ui, device: Device, id: &str, connected: bool) {
        ui.push_id(("phone-actions", device.number, id), |ui| {
            ui.horizontal_wrapped(|ui| {
                if connected
                    && ui
                        .small_button(crate::i18n::tr("연결 끊기"))
                        .on_hover_text(crate::i18n::tr(
                            "이 기기의 연결과 자동 재접속을 중지합니다. 배정은 유지합니다.",
                        ))
                        .clicked()
                {
                    self.disconnect_phone(device, id);
                }
                if ui
                    .add_enabled(
                        self.idle(),
                        Button::new(crate::i18n::tr("설정 제거…")).small(),
                    )
                    .on_disabled_hover_text(crate::i18n::tr(
                        "연주를 정지한 뒤 설정을 제거할 수 있습니다.",
                    ))
                    .clicked()
                {
                    self.shortcuts.forget_phone = Some((device, id.into()));
                }
            });
        });
    }

    pub(crate) fn forget_phone_dialog(&mut self, ctx: &egui::Context) {
        let Some((device, id)) = self.shortcuts.forget_phone.take() else {
            return;
        };
        let mut remove = false;
        let mut cancel = false;
        let dismiss = crate::dialogs::modal(ctx, "forget-phone", |ui| {
            ui.set_width(325f32.min(ctx.content_rect().width() - 42.));
            ui.heading(crate::i18n::tr("인스트루먼트 설정 제거"));
            ui.strong(self.device_title(device, &id));
            ui.label(crate::i18n::paragraph(ui, "이 기기의 연결을 끊고 PC에 저장한 장치 번호, 별명, 지연 보정과 현재 곡의 연주 영역을 제거합니다."));
            ui.weak(crate::i18n::paragraph(
                ui,
                "녹음한 음표와 저장한 프리셋, 기기의 악기는 유지됩니다.",
            ));
            ui.horizontal(|ui| {
                cancel = ui.button(crate::i18n::tr("취소")).clicked();
                remove = ui
                    .add_enabled(self.idle(), Button::new(crate::i18n::tr("설정 제거")))
                    .clicked();
            });
        });
        if remove {
            self.forget_phone(device, &id);
        } else if !dismiss && !cancel {
            self.shortcuts.forget_phone = Some((device, id));
        }
    }

    fn has_surfaces(&self) -> bool {
        !self.p.song_info.input_zones.is_empty() || !self.shortcuts.phone_surfaces.is_empty()
    }
    pub(crate) fn show_assigned_surfaces(&self) -> bool {
        self.has_surfaces()
            && match self.mode {
                0 => !self.shortcuts.single,
                1 => !self.shortcuts.single_performance,
                _ => false,
            }
    }
    pub(crate) fn zone_mode(&mut self, ui: &mut Ui) {
        if !self.has_surfaces() {
            return;
        }
        let single = match self.mode {
            0 => &mut self.shortcuts.single,
            1 => &mut self.shortcuts.single_performance,
            _ => return,
        };
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(single, true, crate::i18n::tr("선택 악기"));
            ui.selectable_value(single, false, crate::i18n::tr("전체 배정 악기"));
        });
    }
    pub(crate) fn zone_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.shortcuts.editor.take() else {
            return;
        };
        let mut apply = false;
        let mut close = false;
        let mut create = false;
        let mut devices = self.input_devices();
        // 배정 초안을 편집할 때는 실제 입력을 바꾸지 않는다.
        devices = devices
            .into_iter()
            .map(|(mut d, name)| {
                if let Some(n) = editor.slots.get(physical(&name)) {
                    d.number = *n;
                }
                (d, name)
            })
            .collect();
        let dismiss = crate::dialogs::modal(ctx, "input-zones", |ui| {
            ui.set_width(560f32.min(ctx.content_rect().width() - 42.));
            ui.heading(crate::i18n::tr("연주 영역"));
            editor.picker(ui, &devices);
            ui.separator();
            editor.zone_tabs(ui, &self.p);
            let extra = devices
                .get(&editor.device)
                .and_then(|name| self.shortcuts.pad_keys.get(name));
            let footer = if editor.message.is_empty() {
                266.
            } else {
                302.
            };
            let max_height = (ctx.content_rect().height() - footer).clamp(108., 470.);
            egui::ScrollArea::vertical()
                .max_height(max_height)
                .id_salt((
                    "zone-body",
                    editor.device.kind as u8,
                    editor.device.number,
                    editor.index,
                ))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let surface = devices
                        .get(&editor.device)
                        .and_then(|name| self.shortcuts.phone_surfaces.get(name));
                    editor.fields(ui, &self.p, extra, surface);
                });
            ui.separator();
            editor.preset_bar(ui, &self.p, &mut self.shortcuts.config);
            if !editor.message.is_empty() {
                ui.colored_label(Palette::of(ui).warning, &editor.message);
            }
            let valid = editor
                .zones
                .iter()
                .all(|z| z.valid(self.p.tracks.len(), self.p.patches.len()));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(valid, Button::new(crate::i18n::tr("적용")))
                    .clicked()
                {
                    apply = true;
                }
                if editor
                    .zones
                    .iter()
                    .any(|z| z.targets.iter().any(|t| matches!(t, Target::Patch(_))))
                    && ui
                        .add_enabled(
                            valid,
                            Button::new(crate::i18n::tr("채널 자동 생성 및 적용")),
                        )
                        .clicked()
                {
                    apply = true;
                    create = true;
                }
                if ui.button(crate::i18n::tr("취소")).clicked() {
                    close = true;
                }
            });
        });
        if apply {
            let old_len = self.p.tracks.len();
            if create {
                make_channels(&mut self.p, &mut editor.zones);
            }
            if old_len != self.p.tracks.len() {
                self.audio.sync_channels(&self.p);
                self.audio.sync_effects(&self.p);
            }
            if self.p.song_info.input_zones != editor.zones || old_len != self.p.tracks.len() {
                self.p.song_info.input_zones = editor.zones;
                self.shortcuts.phone_input.clear();
                self.history.mark("연주 영역 설정", None);
                self.dirty = true;
                self.shortcuts.single = false;
                self.shortcuts.single_performance = false;
            }
            self.shortcuts.config.aliases = editor.aliases;
            self.shortcuts.config.latency_ms = editor.latency_ms;
            self.shortcuts.config.slots = editor.slots;
            for (name, d) in &mut self.routes {
                if let Some(n) = self.shortcuts.config.slots.get(physical(name)) {
                    d.number = *n;
                }
            }
            if let Err(e) = self.shortcuts.config.save() {
                self.status = Status::Error(e.to_string());
            }
        } else if !close && !dismiss {
            self.shortcuts.editor = Some(editor);
        }
    }
}

impl Studio {
    pub(crate) fn surface_input(
        &mut self,
        ui: &Ui,
        response: egui::Response,
        zones: Vec<(egui::Rect, u8)>,
        track: usize,
        instrument: usize,
    ) {
        use egui::PointerButton;
        let slot = response.id.value() as u32;
        let play = |studio: &mut Self, key| {
            if studio.mode == 0 {
                studio.select_track(track);
                studio.patch = instrument;
            }
            studio.play_input(
                "Surface".into(),
                slot,
                vec![(track, instrument, key, studio.audition_strength)],
            );
        };
        let id = response.id.with("held");
        let held = ui.data(|d| d.get_temp::<u8>(id));
        let hit = response.interact_pointer_pos().and_then(|pt| {
            zones
                .iter()
                .rev()
                .find(|(rect, _)| rect.contains(pt))
                .map(|(_, key)| *key)
        });
        let down = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
        let pressed = if down { hit } else { None };
        if held != pressed {
            if held.is_some() {
                self.live(Event::Up("Surface".into(), slot));
            }
            if let Some(key) = pressed {
                play(self, key);
                ui.data_mut(|d| d.insert_temp(id, key));
            } else {
                ui.data_mut(|d| d.remove::<u8>(id));
            }
        } else if held.is_none()
            && response.clicked_by(PointerButton::Primary)
            && let Some(key) = hit
        {
            // 화면을 한 번 그리는 사이에 누르고 뗀 건반도 한 음으로 처리한다.
            play(self, key);
            self.live(Event::Up("Surface".into(), slot));
        }
    }

    pub(crate) fn assigned_surfaces(&mut self, ui: &mut Ui) {
        #[derive(Default)]
        struct Row {
            names: Vec<String>,
            pads: BTreeSet<u8>,
        }
        // 같은 채널을 키보드와 폰 패드에서 함께 연주해도 한쪽 연주면이 사라지지 않게 한다.
        let mut rows = BTreeMap::<(usize, usize, bool), Row>::new();
        for (d, source) in self.input_devices() {
            for (track, patch, name, index) in self.destinations(d) {
                let zone = index.map(|i| &self.p.song_info.input_zones[i]);
                let surface = self
                    .shortcuts
                    .phone_surfaces
                    .get(&source)
                    .filter(|_| zone.is_none_or(Zone::follows_surface));
                let tech = self.tr.performance.technique(track);
                let instrument = &self.p.patches[patch];
                let playable = crate::piano::playable_notes(instrument, instrument.technique(tech));
                let pads = match surface {
                    Some(Surface::Drums(_)) => true,
                    Some(_) => false,
                    None => {
                        instrument.family == crate::project::Family::Drums
                            && playable.clone().nth(8).is_none()
                    }
                };
                let row = rows.entry((track, patch, pads)).or_default();
                row.names.push(format!("{} · {name}", label(d)));
                if let Some(Surface::Drums(keys)) = surface {
                    // 실제 녹음과 같은 음역, 개별 키 지정, 전조를 거친 출력 음을 표시한다.
                    for &key in keys {
                        let output = match zone {
                            Some(z) => zone_note(
                                z,
                                &key.to_string(),
                                Some(key),
                                &self.p,
                                patch,
                                tech,
                                surface,
                            ),
                            None => Some(key),
                        };
                        row.pads.extend(output);
                    }
                } else if pads {
                    row.pads.extend(playable);
                }
            }
        }
        if rows.is_empty() {
            ui.weak(crate::i18n::paragraph(
                ui,
                "연결한 장치의 연주 영역이 없습니다.",
            ));
            return;
        }
        let per_row = ui.available_height() / rows.len() as f32;
        let side = per_row < 112. && ui.available_width() >= 420.;
        let height = (per_row - if side { 8. } else { 39. }).clamp(56., 148.);
        egui::ScrollArea::vertical()
            .id_salt("assigned")
            .scroll_source(egui::scroll_area::ScrollSource {
                drag: egui::scroll_area::DragScroll::Never,
                ..Default::default()
            })
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for ((track, instrument, pads), row) in rows {
                    ui.push_id((track, instrument, pads), |ui| {
                        let layout = if side {
                            egui::Layout::left_to_right(egui::Align::Center)
                        } else {
                            egui::Layout::top_down(egui::Align::Min)
                        };
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), height),
                            layout,
                            |ui| {
                                let mut caption = |ui: &mut Ui| {
                                    let name = &self.p.patches[instrument].name;
                                    let title = if self.mode == 1 {
                                        format!("{:02} · {name}", track + 1)
                                    } else {
                                        name.clone()
                                    };
                                    let selected =
                                        self.current_patch() == instrument && self.track == track;
                                    if ui
                                        .add(Button::selectable(selected, &title).truncate())
                                        .on_hover_text(title)
                                        .clicked()
                                    {
                                        self.select_track(track);
                                        if self.mode == 0 {
                                            self.patch = instrument;
                                        }
                                    }
                                    let sources = row.names.join("  /  ");
                                    ui.add(
                                        egui::Label::new(RichText::new(&sources).small().weak())
                                            .truncate(),
                                    )
                                    .on_hover_text(sources);
                                };
                                if side {
                                    let w = (ui.available_width() * 0.25).clamp(104., 176.);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(w, height),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.set_min_width(w);
                                            caption(ui);
                                        },
                                    );
                                } else {
                                    ui.horizontal(caption);
                                }
                                let patch = &self.p.patches[instrument];
                                let active = self.surface_keys(Some(track), instrument);
                                let tech = patch.technique(self.tr.performance.technique(track));
                                let shortcuts = self.piano_shortcuts(track, instrument);
                                let result = ui
                                    .allocate_ui_with_layout(
                                        egui::vec2(ui.available_width(), height),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            if pads && !row.pads.is_empty() {
                                                crate::piano::pads(
                                                    ui,
                                                    row.pads.into_iter().collect(),
                                                    shortcuts.0,
                                                    &active,
                                                )
                                            } else {
                                                crate::piano::show(
                                                    ui, instrument, patch, tech, shortcuts, &active,
                                                )
                                            }
                                        },
                                    )
                                    .inner;
                                if let Some((response, keys)) = result {
                                    self.surface_input(ui, response, keys, track, instrument);
                                }
                            },
                        );
                    });
                }
            });
    }
}

#[test]
fn preset_uses_original_slot_for_duplicate_names_and_matches_moved_tracks() -> anyhow::Result<()> {
    let mut p = Project::studio();
    p.tracks[0].name = p.tracks[1].name.clone();
    let mut zone = default_zone(Device::default(), false);
    zone.targets = vec![Target::Track(1), Target::Track(2), Target::Patch(3)];
    let mut config = Config::default();
    config
        .presets
        .insert("합주".into(), Preset::capture(&p, &[zone]));
    let loaded: Config = json5::from_str(&serde_json::to_string(&config)?)?;
    p.tracks.swap(2, 3);
    let (zones, missing) = loaded.presets["합주"].restore(&p);
    assert_eq!(missing, 0);
    assert_eq!(
        zones[0].targets,
        [Target::Track(1), Target::Track(3), Target::Patch(3)]
    );
    Ok(())
}

#[test]
fn midi_split_preset_uses_studio_tracks() {
    let mut e = Editor::default();
    e.select(Device {
        kind: DeviceKind::Midi,
        number: 1,
    });
    e.add_midi_split(&Project::studio());
    assert_eq!(e.zones[0].targets, [Target::Track(0)]);
    assert_eq!(e.zones[1].targets, [Target::Track(3)]);
    assert_eq!(e.zones[0].midi_channel, Some(1));
    assert_eq!(e.zones[1].midi_channel, Some(10));
}
