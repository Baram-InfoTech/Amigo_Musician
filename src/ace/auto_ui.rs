//! Region recommendations stay editable until the normal save action.
use super::{Monitor, Outcome, Panel, Studio, part::choice::auto_regions, repeat::Repeat};
use eframe::egui::{self, Ui};

impl Panel {
    pub(super) fn suggest_controls(&mut self, ui: &mut Ui, app: &mut Studio) -> bool {
        let Some(album) = &self.album else {
            return false;
        };
        if album.decisions.is_empty() {
            return false;
        }
        let ready = self.audition.is_some();
        let mut run = false;
        let mut save = false;
        let rendered = album
            .manual
            .as_ref()
            .is_some_and(|m| m.selection == self.selection);
        let mut undo = false;
        ui.horizontal_wrapped(|ui| {
            run = ui.add_enabled(ready, egui::Button::new(crate::i18n::tr("구간 자동 선택")))
                .on_hover_text(crate::i18n::tr("작곡 범위 전체를 나눠 반주와 선율, 음역, 밀도, 구간 연결을 평가합니다. 저장 전에도 수정할 수 있습니다."))
                .clicked();
            for beats in [4,8,16] {
                ui.selectable_value(&mut self.auto_beats,beats,format!("{beats}박"));
            }
            if self.selection.analysis.is_some() && !self.selection.regions.is_empty() && !rendered {
                save = ui.button(crate::i18n::tr("구간 조합 저장")).on_hover_text(crate::i18n::tr("비교용 AMM, FLAC, 구간별 평가와 선택을 임시 저장합니다. 확정 후 삭제됩니다.")).clicked();
            }
            if self.before_auto.is_some() {
                undo = ui.button(crate::i18n::tr("선택 전으로")).clicked();
            }
        });
        if save {
            self.save_mix(app);
            return true;
        }
        if run {
            let dir = album.dir.clone();
            let count = album.decisions.len();
            let length = album.common_length();
            let beats = self.auto_beats;
            self.stop(app);
            self.start("구간별 Flash와 Lego 선율 평가 중", move || {
                Ok(Outcome::Suggested(auto_regions::suggest(
                    &dir, count, length, beats,
                )?))
            });
            return true;
        }
        if undo && let Some(plan) = self.before_auto.take() {
            self.preview_plan(plan, app);
            return true;
        }
        let Some(report) = &self.selection.analysis else {
            return false;
        };
        let pos = if self.region_edit && self.repeat.enabled {
            self.repeat.start
        } else {
            self.position
        };
        let count = report.windows.len();
        let current = report.index_at(pos);
        let window = &report.windows[current];
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} · {}박", self.selection.label(), report.beats));
            if ui
                .add_enabled(
                    ready && current > 0,
                    egui::Button::new(crate::i18n::tr("이전 구간")),
                )
                .clicked()
            {
                jump = Some(current - 1);
            }
            if ui
                .add_enabled(
                    ready,
                    egui::Button::new(format!(
                        "{}/{} · {:.2}–{:.2}초",
                        current + 1,
                        count,
                        window.start,
                        window.end
                    )),
                )
                .on_hover_text(crate::i18n::tr(
                    "이 구간을 반복하고 파트별 선택을 수정합니다.",
                ))
                .clicked()
            {
                jump = Some(current);
            }
            if ui
                .add_enabled(
                    ready && current + 1 < count,
                    egui::Button::new(crate::i18n::tr("다음 구간")),
                )
                .clicked()
            {
                jump = Some(current + 1);
            }
        });
        if let Some(index) = jump {
            let w = &report.windows[index];
            self.repeat = Repeat {
                enabled: true,
                start: w.start,
                end: w.end,
            };
            self.position = w.start;
            self.region_edit = true;
            self.alternation = None;
            if self.monitor == Monitor::Recording {
                self.monitor = Monitor::Ensemble;
            }
            self.play(app);
            return true;
        }
        false
    }

    pub(super) fn preview_plan(&mut self, plan: super::Selection, app: &mut Studio) {
        self.auto_beats = plan.analysis.as_ref().map_or(8, |r| r.beats);
        self.position = plan.analysis.as_ref().map_or(0., |r| r.windows[0].start);
        self.index = if self
            .album
            .as_ref()
            .and_then(|a| a.manual.as_ref())
            .is_some_and(|m| m.selection == plan)
        {
            super::MANUAL
        } else {
            1
        };
        self.selection = plan;
        self.region_edit = false;
        self.repeat.enabled = false;
        self.monitor = Monitor::Ensemble;
        self.alternation = None;
        if self.visible && self.page == super::Page::Listen {
            self.play(app);
        }
    }
}
