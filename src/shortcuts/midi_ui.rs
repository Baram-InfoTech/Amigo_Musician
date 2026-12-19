//! 편집 중인 배정표와 실제 입력에 쓰는 배정표를 분리해 취소와 저장 실패를 안전하게 처리한다.
use super::*;
use crate::formula_input::Number;
use egui::{ComboBox, Ui};
use std::collections::BTreeSet;

pub(super) struct Editor {
    pub(super) device: String,
    draft: Map,
    entry: Assignment,
    pub(super) listening: bool,
    pending: bool,
    last_input: String,
    message: String,
}
impl Editor {
    fn new(target: Option<(Action, usize)>) -> Self {
        let (action, track) = target.unwrap_or((Action::Volume, 0));
        Self {
            device: String::new(),
            draft: Map::default(),
            entry: Assignment {
                source: Source {
                    channel: 1,
                    signal: Signal::Cc(7),
                },
                action,
                track,
                mode: action.default_mode(),
            },
            listening: target.is_some(),
            pending: false,
            last_input: String::new(),
            message: String::new(),
        }
    }
    fn select(&mut self, name: &str, config: &Config) {
        self.device = name.to_owned();
        self.last_input.clear();
        self.draft = config
            .devices
            .get(name)
            .map(|p| p.midi.clone())
            .unwrap_or_default();
        if self.draft.name.is_empty() {
            self.draft.name = "Generic MIDI Keyboard".into();
        }
        self.pending = false;
        self.message.clear();
    }
    pub(super) fn receive(&mut self, name: &str, source: Source, raw: u8) {
        if name != self.device {
            return;
        }
        self.last_input = format!("{} · {} {raw}", source.label(), crate::i18n::tr("입력값"));
        if !self.listening {
            return;
        }
        if self.entry.action.continuous() && matches!(source.signal, Signal::Note(_)) {
            self.message = "연속 조절에는 CC를 보내는 노브나 페이더를 움직이세요.".into();
            return;
        }
        self.entry.source = source;
        if matches!(source.signal, Signal::Note(_)) {
            self.entry.mode = Mode::Press;
        }
        self.pending = true;
        self.listening = false;
        self.message = "입력을 확인한 후 배정하세요.".into();
    }
    fn assign(&mut self) {
        self.draft.set(self.entry);
        self.message = format!("{} → {}", self.entry.source.label(), self.entry.label());
        self.pending = false;
        self.listening = false;
    }
    fn file(&mut self, save: bool) -> anyhow::Result<()> {
        let dialog = rfd::FileDialog::new().add_filter("MIDI 프로필", &["json5", "json"]);
        if save {
            if let Some(path) = dialog.set_file_name("amigo-midi.json5").save_file() {
                std::fs::write(path, serde_json::to_string_pretty(&self.draft)?)?;
                self.message = "프로필을 내보냈습니다.".into();
            }
        } else if let Some(path) = dialog.pick_file() {
            let map: Map = json5::from_str(&std::fs::read_to_string(path)?)?;
            anyhow::ensure!(map.valid(), "중복 또는 잘못된 MIDI 배정이 있습니다.");
            self.draft = map;
            self.pending = false;
            self.listening = false;
            self.message = "프로필을 불러왔습니다. 적용 전까지 원래 설정을 유지합니다.".into();
        }
        Ok(())
    }

    fn profiles(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut preset = None;
            ComboBox::from_id_salt("midi-preset")
                .selected_text("기본 프로필")
                .show_ui(ui, |ui| {
                    if ui.button("Generic MIDI Keyboard").clicked() {
                        preset = Some(Map {
                            name: "Generic MIDI Keyboard".into(),
                            bindings: vec![],
                        });
                    }
                    for model in ["LX25", "LX49", "LX61", "LX88"] {
                        for first in [1, 9] {
                            let map = Map::mixer(model, first);
                            if ui.button(&map.name).clicked() {
                                preset = Some(map);
                            }
                        }
                    }
                });
            if let Some(map) = preset {
                self.draft = map;
                self.pending = false;
                self.listening = false;
                self.message =
                    "기본 프로필을 불러왔습니다. 적용하면 기존 배정표를 교체합니다.".into();
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.draft.name)
                    .hint_text(crate::i18n::tr("프로필 이름"))
                    .desired_width(269.),
            );
            for (save, label) in [(false, "가져오기…"), (true, "내보내기…")] {
                if ui
                    .add_enabled(!self.pending, egui::Button::new(crate::i18n::tr(label)))
                    .clicked()
                    && let Err(err) = self.file(save)
                {
                    self.message = err.to_string();
                }
            }
        });
        if self.draft.name.contains("GM Mixer") {
            ui.weak(crate::i18n::paragraph(
                ui,
                "장치 User Preset 2 = 1–8, 3 = 9–16 · 페이더와 노브는 현재 값을 지나면 연결됩니다.",
            ));
        }
    }

    fn fields(&mut self, ui: &mut Ui, tracks: &[crate::project::Track], connected: bool) {
        let a = &mut self.entry;
        let before = *a;
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("기능"));
            ComboBox::from_id_salt("midi-action")
                .selected_text(a.action.label())
                .show_ui(ui, |ui| {
                    for &item in Action::ALL {
                        if ui
                            .selectable_value(&mut a.action, item, item.label())
                            .changed()
                        {
                            a.mode = item.default_mode();
                            if !item.channel() {
                                a.track = 0;
                            }
                            if item.continuous() && matches!(a.source.signal, Signal::Note(_)) {
                                a.source.signal = Signal::Cc(7);
                            }
                        }
                    }
                });
            if a.action.channel() {
                let label = if a.track == 0 {
                    crate::i18n::tr("현재 선택").into()
                } else {
                    format!("{} {:02}", crate::i18n::tr("채널"), a.track)
                };
                ComboBox::from_id_salt("midi-dest")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut a.track, 0, crate::i18n::tr("현재 선택"));
                        for i in 0..tracks.len().max(16) {
                            let name = tracks.get(i).map_or("—", |t| t.name.as_str());
                            ui.selectable_value(
                                &mut a.track,
                                i + 1,
                                format!("{:02} · {name}", i + 1),
                            );
                        }
                    });
            }
            ComboBox::from_id_salt("midi-mode")
                .selected_text(a.mode.label())
                .show_ui(ui, |ui| {
                    for &m in Mode::ALL {
                        if a.action.accepts(m)
                            && (matches!(a.source.signal, Signal::Cc(_)) || m == Mode::Press)
                        {
                            ui.selectable_value(&mut a.mode, m, m.label());
                        }
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("MIDI 채널"));
            ui.add(Number::new(&mut a.source.channel).range(1..=16));
            let mut note = matches!(a.source.signal, Signal::Note(_));
            let mut n = match a.source.signal {
                Signal::Note(v) | Signal::Cc(v) => v,
            };
            ui.selectable_value(&mut note, false, "CC");
            if !a.action.continuous() {
                ui.selectable_value(&mut note, true, "Note");
            }
            ui.add(Number::new(&mut n).range(0..=if note { 127 } else { 119 }));
            a.source.signal = if note {
                a.mode = Mode::Press;
                Signal::Note(n)
            } else {
                Signal::Cc(n)
            };
            if before != *a {
                self.pending = true;
                self.message.clear();
            }
            if ui
                .add_enabled(
                    connected,
                    egui::Button::new(if self.listening {
                        "학습 중지"
                    } else {
                        "MIDI Learn"
                    }),
                )
                .clicked()
            {
                self.listening = !self.listening;
                self.message.clear();
            }
        });
        if self.listening && connected {
            ui.strong(if a.action.continuous() {
                "장치의 노브나 페이더를 움직이세요."
            } else {
                "장치의 버튼이나 패드를 누르세요."
            });
        }
        if let Some(old) = self.draft.bindings.iter().find(|b| b.source == a.source)
            && old != a
            && self.pending
        {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "{} · 기존 ‘{}’ 배정을 교체합니다.",
                    old.source.label(),
                    old.label()
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !self.listening && self.entry.valid(),
                    egui::Button::new(crate::i18n::tr("배정 추가 / 갱신")),
                )
                .clicked()
            {
                self.assign();
            }
            ui.label(&self.message);
        });
    }
    fn list(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.strong(format!("배정 목록 · {}개", self.draft.bindings.len()));
        if self.draft.bindings.is_empty() {
            ui.weak(crate::i18n::paragraph(
                ui,
                "배정하지 않은 건반과 CC는 연주 영역으로 전달됩니다.",
            ));
        }
        let mut delete = None;
        egui::Grid::new("midi-map").striped(true).show(ui, |ui| {
            for (i, b) in self.draft.bindings.iter().enumerate() {
                if ui
                    .button(b.source.label())
                    .on_hover_text(crate::i18n::tr("이 배정 편집"))
                    .clicked()
                {
                    self.entry = *b;
                    self.pending = false;
                    self.listening = false;
                    self.message.clear();
                }
                ui.label(b.label());
                ui.weak(b.mode.label());
                if ui.small_button(crate::i18n::tr("삭제")).clicked() {
                    delete = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = delete {
            self.draft.bindings.remove(i);
        }
    }
}

impl Shortcuts {
    pub(crate) fn open_midi(&mut self, target: Option<(Action, usize)>) {
        self.identify = false;
        self.midi.editor = Some(Editor::new(target));
    }
    pub(crate) fn learn_menu(&mut self, response: &egui::Response, action: Action, track: usize) {
        // egui 슬라이더는 드래그만 감지한다. 클릭 감지를 추가하면 왼쪽
        // 드래그가 지연되므로, 같은 영역의 보조 버튼만 별도로 확인한다.
        let mut menu = egui::Popup::context_menu(response);
        if response.enabled()
            && response.contains_pointer()
            && response.ctx.input(|i| i.pointer.secondary_clicked())
        {
            menu = menu.open_memory(Some(true.into()));
        }
        let actions: &[Action] = match action {
            Action::Volume => &[Action::Volume, Action::Quieter, Action::Louder],
            Action::Master => &[Action::Master, Action::MasterDown, Action::MasterUp],
            _ => std::slice::from_ref(&action),
        };
        self.tell(response, actions, track);
        menu.show(|ui| {
            if ui.button(crate::i18n::tr("단축키·매크로…")).clicked() {
                self.open_commands(action, track);
                ui.close();
            }
            if ui
                .button(format!("MIDI Learn · {}", action.label()))
                .clicked()
            {
                self.open_midi(Some((action, track)));
                ui.close();
            }
        });
    }
}
impl Studio {
    pub(crate) fn midi_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut e) = self.shortcuts.midi.editor.take() else {
            return;
        };
        let config = &self.shortcuts.config;
        let devices: BTreeSet<_> = self
            .routes
            .keys()
            .chain(config.devices.keys())
            .filter(|n| n.starts_with("MIDI "))
            .collect();
        if e.device.is_empty() {
            if let Some(name) = devices
                .iter()
                .filter(|d| self.routes.contains_key(**d))
                // ALSA의 가상 전달 포트보다 실제 장치, 이미 배정한 포트를 우선한다.
                .min_by_key(|d| {
                    (
                        d.starts_with("MIDI · Midi Through"),
                        !config
                            .devices
                            .get(**d)
                            .is_some_and(|p| !p.midi.bindings.is_empty()),
                    )
                })
                .or_else(|| devices.first())
            {
                e.select(name, config);
            } else if e.draft.name.is_empty() {
                e.draft.name = "Generic MIDI Keyboard".into();
            }
        }
        let mut close = false;
        let mut apply = false;
        let dismiss = crate::dialogs::modal(ctx, "midi-mapping", |ui| {
            ui.set_width((ctx.content_rect().width() - 52.).clamp(260., 555.));
            ui.heading(crate::i18n::tr("MIDI 매핑"));
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::tr("입력 포트"));
                ComboBox::from_id_salt("midi-device")
                    .width((ui.available_width() - 145.).max(100.))
                    .truncate()
                    .selected_text(if e.device.is_empty() {
                        "장치 없음"
                    } else {
                        display(&e.device)
                    })
                    .show_ui(ui, |ui| {
                        for &name in &devices {
                            if ui
                                .selectable_label(e.device == *name, display(name))
                                .clicked()
                                && e.device != *name
                            {
                                e.select(name, config);
                            }
                        }
                    });
                ui.label(if self.routes.contains_key(&e.device) {
                    "연결됨"
                } else {
                    "오프라인"
                });
            });
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 180.).clamp(130., 420.))
                .show(ui, |ui| {
                    e.profiles(ui);
                    ui.separator();
                    e.fields(ui, &self.p.tracks, self.routes.contains_key(&e.device));
                    e.list(ui);
                    if e.draft
                        .assignments()
                        .any(|(src, ..)| config.commands.uses_midi(&e.device, src))
                        || (e.pending && config.commands.uses_midi(&e.device, e.entry.source))
                    {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            "적용하면 같은 MIDI 입력에 연결된 단축키나 매크로 배정이 해제됩니다.",
                        );
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                apply = ui
                    .add_enabled(
                        !e.device.is_empty()
                            && !e.listening
                            && e.draft.valid()
                            && (!e.pending || e.entry.valid()),
                        egui::Button::new(if e.pending {
                            crate::i18n::tr("배정 후 적용")
                        } else {
                            crate::i18n::tr("적용")
                        }),
                    )
                    .clicked();
                close = ui.button(crate::i18n::tr("취소")).clicked();
                if e.last_input.is_empty() {
                    ui.weak(crate::i18n::paragraph(ui, "배정은 이 PC에만 저장됩니다."));
                } else {
                    ui.weak(format!(
                        "{} · {}",
                        crate::i18n::tr("최근 입력"),
                        e.last_input
                    ));
                }
            });
        });
        if apply {
            if e.pending {
                e.assign();
            }
            let mut next = config.clone();
            next.commands.reconcile_midi(&e.device, &e.draft);
            next.devices.entry(e.device.clone()).or_default().midi = e.draft.clone();
            match next.save() {
                Ok(()) => {
                    self.shortcuts.midi.motion.remove(&e.device);
                    self.shortcuts.config = next;
                    self.status = Status::Message(format!("MIDI · {} 적용", e.draft.name));
                    return;
                }
                Err(err) => e.message = format!("저장 실패 · {err}"),
            }
        }
        if !close && !dismiss {
            self.shortcuts.midi.editor = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn learn_is_port_scoped_and_preserves_the_target_until_apply() {
        let mut e = Editor::new(Some((Action::Volume, 3)));
        let cfg = Config::default();
        e.select("MIDI · A", &cfg);
        let note = Source {
            channel: 10,
            signal: Signal::Note(36),
        };
        let knob = Source {
            channel: 9,
            signal: Signal::Cc(22),
        };
        e.receive("MIDI · B", knob, 127);
        e.receive("MIDI · A", note, 127);
        assert!(e.listening);
        e.receive("MIDI · A", knob, 64);
        assert!(!e.listening);
        assert!(e.pending);
        assert_eq!(e.entry.source, knob);
        e.assign();
        assert_eq!(e.draft.bindings[0].track, 3);
        assert!(cfg.devices.is_empty());
        let mut e = Editor::new(Some((Action::Play, 0)));
        e.select("MIDI · A", &cfg);
        e.receive("MIDI · A", note, 127);
        e.assign();
        assert_eq!(e.draft.bindings[0].source, note);
        assert!(e.draft.valid());
    }
}
