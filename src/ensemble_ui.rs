//! 악기와 채널은 적용 전까지 초안만 편집한다. 곡 제어도 같은 설정을 쓴다.
use crate::app::Studio;
use crate::formula_input::Number;
use amm_runtime::ensemble::{MAX_PLAYERS, Settings, Sum};
use eframe::egui::{self, Button, ComboBox, Ui};

#[derive(Clone, Copy)]
pub(crate) enum Target {
    Instrument(usize),
    Track(usize),
}
pub(crate) struct Editor {
    target: Target,
    custom: bool,
    draft: Settings,
}

pub(crate) fn label(s: Sum) -> &'static str {
    match s {
        Sum::Raw => "기본 합산",
        Sum::Natural => "자연 합산",
        Sum::Matched => "음량 유지",
    }
}

pub(crate) fn settings(ui: &mut Ui, s: &mut Settings) {
    ui.horizontal_wrapped(|ui| {
        if ui.button(crate::i18n::tr("독주")).clicked() {
            *s = Settings::solo();
        }
        if ui.button(crate::i18n::tr("4인 합주")).clicked() {
            *s = Settings::default();
        }
        if ui
            .button(crate::i18n::tr("섹션 더블링"))
            .on_hover_text(crate::i18n::tr(
                "이미 합주를 녹음한 음원에 작은 편차만 더합니다.",
            ))
            .clicked()
        {
            *s = Settings {
                players: 2,
                detune_cents: 2.,
                delay_ms: 8.,
                level_percent: 3.,
                vibrato_cents: 0.,
                spread: 0.32,
                sum: Sum::Matched,
                ..Default::default()
            };
        }
    });
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = (ui.available_width() - 183.).clamp(65., 165.);
        egui::Grid::new(ui.id().with("members"))
            .num_columns(2)
            .spacing([9., 5.])
            .show(ui, |ui| {
                ui.label(crate::i18n::tr("연주자"));
                ui.add(
                    Number::slider(&mut s.players, 1..=MAX_PLAYERS).suffix(crate::i18n::tr(" 명")),
                );
                ui.end_row();
                for (name, v, max, unit, tip) in [
                    (
                        "음정 편차",
                        &mut s.detune_cents,
                        50.,
                        " cent",
                        "시작음 기준 양방향 편차",
                    ),
                    (
                        "시작 지연",
                        &mut s.delay_ms,
                        80.,
                        " ms",
                        "첫 연주자는 정박에 시작하고 나머지는 이 범위 안에서 늦게 시작합니다.",
                    ),
                    (
                        "강약 편차",
                        &mut s.level_percent,
                        50.,
                        " %",
                        "각 연주자의 음량을 서로 다르게 설정합니다.",
                    ),
                    (
                        "비브라토",
                        &mut s.vibrato_cents,
                        30.,
                        " cent",
                        "연주자별로 속도와 위상이 다른 비브라토를 추가합니다.",
                    ),
                    (
                        "공간 분산",
                        &mut s.spread,
                        1.,
                        "",
                        "채널의 현재 위치를 따라 좌우와 깊이 방향으로 퍼집니다.",
                    ),
                ] {
                    ui.label(name).on_hover_text(tip);
                    ui.add_enabled(
                        s.players > 1,
                        Number::slider(v, 0. ..=max).suffix(unit).max_decimals(2),
                    );
                    ui.end_row();
                }
                ui.label(crate::i18n::tr("합산 방식"));
                let parent = ui.layer_id();
                ComboBox::from_id_salt("sum")
                    .selected_text(label(s.sum))
                    .show_ui(ui, |ui| {
                        if ui.layer_id().order == parent.order {
                            ui.ctx().set_sublayer(parent, ui.layer_id());
                        }
                        for mode in [Sum::Raw, Sum::Natural, Sum::Matched] {
                            ui.selectable_value(&mut s.sum, mode, label(mode));
                        }
                    });
                ui.end_row();
            });
    });
    ui.weak(match s.sum {
        Sum::Raw => "각 연주자의 소리를 그대로 더합니다.",
        Sum::Natural => "비슷한 파형이 겹칠 때 과도한 음량 증가를 줄입니다.",
        Sum::Matched => "자연 합산 후 한 명의 음량에 가깝게 낮춥니다.",
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut s.alternate, crate::i18n::tr("다른 샘플 우선"))
            .on_hover_text(crate::i18n::tr(
                "같은 음역·강약·주법의 순환 샘플이 있으면 연주자별로 순번을 나눕니다.",
            ));
        ui.checkbox(&mut s.stable, crate::i18n::tr("연주자 특성 유지"))
            .on_hover_text(crate::i18n::tr(
                "끄면 음표마다 편차가 달라집니다. 같은 곡을 다시 재생하면 같은 결과가 나옵니다.",
            ));
    });
}

impl Studio {
    fn ensemble_base(&self, target: Target) -> (Option<Settings>, Option<Settings>) {
        match target {
            Target::Instrument(i) => (self.p.patches[i].ensemble, None),
            Target::Track(i) => {
                let t = &self.p.tracks[i];
                (t.ensemble, self.p.patches[t.patch].ensemble)
            }
        }
    }
    pub(crate) fn ensemble_button(&mut self, ui: &mut Ui, target: Target) {
        let (local, inherited) = self.ensemble_base(target);
        let current = local.or(inherited);
        let title = current.map_or_else(
            || crate::i18n::tr("앙상블…").to_string(),
            |s| format!("앙상블 · {}명", s.players),
        );
        if ui
            .add_enabled(self.idle() && !self.layout_edit, Button::new(title))
            .on_hover_text(match target {
                Target::Track(_) if local.is_none() => "악기별 기본값 사용",
                Target::Track(_) => "채널 앙상블 설정",
                Target::Instrument(_) => "악기 앙상블 설정",
            })
            .clicked()
        {
            self.ensemble_editor = Some(Editor {
                target,
                custom: local.is_some(),
                draft: current.unwrap_or_default(),
            });
        }
    }
    pub(crate) fn ensemble_dialog(&mut self, ui: &Ui) {
        let Some(editor) = &mut self.ensemble_editor else {
            return;
        };
        let mut apply = false;
        let mut close = false;
        let dismiss = crate::dialogs::modal(ui.ctx(), "ensemble-settings", |ui| {
            ui.set_width(366.);
            let (title, name, check) = match editor.target {
                Target::Instrument(i) => ("악기 앙상블", &self.p.patches[i].name, "앙상블 사용"),
                Target::Track(i) => (
                    "채널 앙상블",
                    &self.p.tracks[i].name,
                    "악기 대신 채널 설정 사용",
                ),
            };
            ui.heading(title);
            ui.label(name);
            ui.checkbox(&mut editor.custom, check);
            ui.separator();
            ui.add_enabled_ui(editor.custom, |ui| settings(ui, &mut editor.draft));
            ui.separator();
            ui.horizontal(|ui| {
                apply = ui.button(crate::i18n::tr("적용")).clicked();
                close = ui.button(crate::i18n::tr("취소")).clicked();
            });
        });
        if apply {
            let next = editor.custom.then_some(editor.draft);
            let changed = match editor.target {
                Target::Track(i) if self.p.tracks[i].ensemble != next => {
                    self.p.tracks[i].ensemble = next;
                    self.history.mark("채널 앙상블 설정", None);
                    true
                }
                Target::Instrument(i) if self.p.patches[i].ensemble != next => {
                    self.p.patches[i].ensemble = next;
                    self.history.mark_assets("악기 앙상블 설정");
                    true
                }
                _ => false,
            };
            self.dirty |= changed;
        }
        if apply || close || dismiss {
            self.ensemble_editor = None;
        }
    }
}
