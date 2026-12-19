//! 단축키 변경은 적용할 때 한 번에 저장한다. 입력 대기 중에는 연주나 매크로를 실행하지 않는다.
use super::*;
use crate::formula_input::Number;
use egui::{Button, ComboBox, Ui};

pub(in crate::app::shortcuts) struct Editor {
    draft: Book,
    target: Target,
    pub(super) listening: bool,
    candidate: Option<Trigger>,
    message: String,
}
impl Editor {
    fn new(book: &Book, step: Step) -> Self {
        Self {
            draft: book.clone(),
            target: Target::Function(step),
            listening: false,
            candidate: None,
            message: String::new(),
        }
    }
    pub(super) fn capture(&mut self, id: &str, input: Input, v: f32) {
        // 가운데에서 흔들리는 조이스틱 축이나 이미 누른 키의 해제는 학습하지 않는다.
        if matches!(
            input,
            Input::Axis(_) | Input::Expression(_, MixParameter::Bend)
        ) && (v - 0.5).abs() < 0.3
        {
            return;
        }
        if matches!(input, Input::Pad(_, PadKind::Press)) && v == 0. {
            return;
        }
        self.candidate = Some(Trigger {
            device: id.into(),
            input,
        });
        self.listening = false;
        self.message.clear();
    }
    fn step(ui: &mut Ui, s: &mut Step, macro_step: bool) {
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("function")
                .width(156.)
                .selected_text(s.action.label())
                .show_ui(ui, |ui| {
                    for &a in A::ALL {
                        if ui.selectable_value(&mut s.action, a, a.label()).changed() {
                            *s = Step::new(a);
                        }
                    }
                });
            if s.action.channel() {
                ui.label(crate::i18n::tr("채널"));
                ui.add(Number::new(&mut s.track).range(0..=65535))
                    .on_hover_text(crate::i18n::tr("0은 현재 선택한 채널입니다."));
                if s.track == 0 {
                    ui.weak(crate::i18n::tr("현재 선택"));
                }
            }
            if s.action.continuous() {
                ui.label(crate::i18n::tr(if macro_step { "입력값" } else { "버튼 값" }));
                ui.add(
                    Number::new(&mut s.value)
                        .range(0..=100)
                        .suffix("%"),
                )
                .on_hover_text(
                    crate::i18n::tr("슬라이더 전체 범위에 대한 위치입니다. 음량의 50% 위치는 원래 음량과 같습니다."),
                );
            }
        });
    }
    fn select(&mut self, target: Target) {
        self.target = target;
        self.candidate = None;
        self.listening = false;
        self.message.clear();
    }
    fn create_macro(&mut self) {
        let id = (1..)
            .find(|id| !self.draft.macros.iter().any(|m| m.id == *id))
            .unwrap();
        self.draft.macros.push(Sequence {
            id,
            name: format!("매크로 {id}"),
            steps: vec![],
        });
        self.select(Target::Macro(id));
    }
    fn picker(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(
                    matches!(self.target, Target::Function(_)),
                    crate::i18n::tr("기능별 설정"),
                )
                .clicked()
            {
                self.select(Target::Function(Step::new(A::Save)));
            }
            if !self.draft.macros.is_empty() {
                let mut target = self.target;
                ComboBox::from_id_salt("macro")
                    .width(165.)
                    .truncate()
                    .selected_text(if matches!(target, Target::Macro(_)) {
                        target.label(&self.draft)
                    } else {
                        "매크로 선택".into()
                    })
                    .show_ui(ui, |ui| {
                        for seq in &self.draft.macros {
                            ui.selectable_value(&mut target, Target::Macro(seq.id), &seq.name);
                        }
                    });
                if target != self.target {
                    self.select(target);
                }
            }
            if ui.button(crate::i18n::tr("＋ 새 매크로")).clicked() {
                self.create_macro();
            }
        });
        ui.separator();
        match &mut self.target {
            Target::Function(step) => {
                Self::step(ui, step, false);
                if step.action.continuous() {
                    ui.weak(crate::i18n::paragraph(
                        ui,
                        "페이더·축·CC는 입력값을 그대로 사용합니다. 버튼 값은 슬라이더 위치입니다.",
                    ));
                }
            }
            Target::Macro(id) => {
                let id = *id;
                let seq = self.draft.macros.iter_mut().find(|s| s.id == id).unwrap();
                let mut delete = false;
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::i18n::tr("이름"));
                    ui.text_edit_singleline(&mut seq.name);
                    delete = ui.button(crate::i18n::tr("매크로 삭제")).clicked();
                });
                let count = seq.steps.len();
                let mut change = None;
                for (i, step) in seq.steps.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.monospace(format!("{:02}", i + 1));
                            for (label, delta, enabled) in
                                [("▲", -1, i > 0), ("▼", 1, i + 1 < count), ("삭제", 0, true)]
                            {
                                if ui.add_enabled(enabled, Button::new(label)).clicked() {
                                    change = Some((i, delta));
                                }
                            }
                            Self::step(ui, step, true);
                        })
                    });
                }
                if let Some((i, delta)) = change {
                    if delta == 0 {
                        seq.steps.remove(i);
                    } else {
                        seq.steps.swap(i, i.checked_add_signed(delta).unwrap());
                    }
                }
                if ui.button(crate::i18n::tr("＋ 동작 추가")).clicked() {
                    seq.steps.push(Step::new(A::First));
                }
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "위에서부터 실행합니다. 새 곡·열기·저장은 마지막에만 넣을 수 있습니다.",
                ));
                if delete {
                    self.draft.macros.retain(|m| m.id != id);
                    self.draft.entries_mut().retain(|a| a.target != self.target);
                    self.select(Target::Function(Step::new(A::Save)));
                }
            }
        }
    }
    fn list(&mut self, ui: &mut Ui, config: &Config) {
        ui.separator();
        ui.strong(crate::i18n::tr("연결된 입력"));
        let target = self.target;
        let mut found = false;
        self.draft.entries_mut().retain_mut(|a| {
            let matches = match (a.target, target) {
                (Target::Function(x), Target::Function(y)) => x.action == y.action,
                _ => a.target == target,
            };
            if !matches {
                return true;
            }
            found = true;
            ui.horizontal_wrapped(|ui| {
                let keep = !ui.small_button(crate::i18n::tr("해제")).clicked();
                if let Target::Function(s) = a.target
                    && s.action.channel()
                {
                    if s.track == 0 {
                        ui.weak(crate::i18n::tr("현재 선택"));
                    } else {
                        ui.weak(format!("채널 {:02}", s.track));
                    }
                }
                ui.label(a.trigger.label(config));
                if let Target::Function(s) = &mut a.target
                    && s.action.continuous()
                    && !a.trigger.analog()
                    && !matches!(a.trigger.input, Input::Pad(_, PadKind::Toggle))
                {
                    ui.add(Number::new(&mut s.value).range(0..=100).suffix("%"));
                }
                keep
            })
            .inner
        });
        if !found {
            ui.weak(crate::i18n::tr("등록된 단축키가 없습니다."));
        }
        if ui
            .selectable_label(
                self.listening,
                if self.listening {
                    crate::i18n::tr("입력 대기 취소")
                } else {
                    crate::i18n::tr("＋ 입력 학습")
                },
            )
            .clicked()
        {
            self.listening = !self.listening;
            self.candidate = None;
        }
        if self.listening {
            ui.strong(crate::i18n::tr(
                "키 조합, MIDI, 게임패드 또는 인스트루먼트의 조작부를 사용하세요.",
            ));
        }
        if let Some(t) = &self.candidate {
            ui.label(t.label(config));
            if let Some(k) = t.profile_key()
                && let Some(b) = config
                    .devices
                    .get(&t.device)
                    .and_then(|p| p.bindings.get(&k))
                && !matches!(b, Binding::Default | Binding::Disabled)
            {
                ui.weak(format!(
                    "이 단축키가 장치별 설정 ‘{}’보다 우선합니다.",
                    b.label()
                ));
            }
            let old = self.draft.find(&t.device, &t.input);
            let mut conflict = false;
            if let Some(a) = old {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("기존 배정 · {}", a.target.label(&self.draft)),
                );
                conflict = true;
            }
            if let Input::Midi(src) = t.input
                && let Some(profile) = config.devices.get(&t.device)
                && let Some((_, a, _)) = profile
                    .midi
                    .assignments()
                    .find(|(source, ..)| *source == src)
            {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("MIDI 매핑 ‘{}’을 교체합니다.", a.label()),
                );
                conflict = true;
            }
            ui.horizontal(|ui| {
                if ui.button(if conflict { "교체" } else { "추가" }).clicked() {
                    self.draft.assign(self.candidate.take().unwrap(), target);
                }
                if ui.button(crate::i18n::tr("무시")).clicked() {
                    self.candidate = None;
                }
            });
        }
    }
    fn valid(&self) -> bool {
        self.draft.macros.iter().all(|m| {
            !m.name.trim().is_empty()
                && !m.steps.is_empty()
                && !m.steps[..m.steps.len() - 1]
                    .iter()
                    .any(|s| matches!(s.action, A::New | A::Open | A::Save | A::SaveAs))
        })
    }
}

impl Shortcuts {
    pub(crate) fn open_commands(&mut self, action: A, track: usize) {
        self.identify = false;
        let mut step = Step::new(action);
        step.track = track;
        self.commands.editor = Some(Editor::new(&self.config.commands, step));
    }
}
impl Studio {
    pub(crate) fn command_shortcuts_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.shortcuts.commands.editor.take() else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let dismiss = crate::dialogs::modal(ctx, "function-shortcuts", |ui| {
            ui.set_width((ctx.content_rect().width() - 52.).clamp(260., 575.));
            ui.heading(crate::i18n::tr("단축키·매크로"));
            ui.weak(
                if self.shortcuts.config.separate && !self.shortcuts.separate() {
                    "개별 키보드를 감지하지 못해 공통 키로 학습합니다."
                } else if self.shortcuts.config.separate {
                    "키보드 구분 켜짐 · 입력을 학습할 때 실제 키보드를 선택합니다."
                } else {
                    "모든 키보드 공통 · 장치별 설정에서 키보드 구분을 켤 수 있습니다."
                },
            );
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 184.).clamp(120., 485.))
                .show(ui, |ui| {
                    editor.picker(ui);
                    editor.list(ui, &self.shortcuts.config);
                });
            ui.separator();
            if !editor.valid() {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "모든 매크로의 이름·동작과 파일 명령 순서를 확인하세요.",
                );
            }
            ui.horizontal_wrapped(|ui| {
                apply = ui
                    .add_enabled(
                        !editor.listening && editor.candidate.is_none() && editor.valid(),
                        Button::new(crate::i18n::tr("적용")),
                    )
                    .clicked();
                cancel = ui.button(crate::i18n::tr("취소")).clicked();
                ui.label(&editor.message);
            });
        });
        if apply {
            let mut config = self.shortcuts.config.clone();
            config.commands = editor.draft.clone();
            for a in &config.commands.assignments {
                if let Input::Midi(src) = a.trigger.input
                    && let Some(profile) = config.devices.get_mut(&a.trigger.device)
                {
                    profile.midi.remove_source(src);
                }
            }
            match config.save() {
                Ok(()) => {
                    self.shortcuts.config = config;
                    self.shortcuts.commands.held.clear();
                    self.status = "단축키와 매크로를 저장했습니다.".into();
                    return;
                }
                Err(err) => editor.message = err.to_string(),
            }
        }
        if !cancel && !dismiss {
            self.shortcuts.commands.editor = Some(editor);
        }
    }
}
