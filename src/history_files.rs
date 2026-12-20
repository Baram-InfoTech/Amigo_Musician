//! 악보 파일과 선택적 AMR 기록의 열기·저장 및 불일치 확인.
use super::{Status, Studio};
use crate::edit_history::{Companion, History};
use eframe::egui::Ui;
use std::path::PathBuf;

impl Studio {
    pub fn load(&mut self, path: PathBuf) {
        let label = format!(
            "곡을 여는 중 · {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        self.read_file(
            label,
            move || -> anyhow::Result<_> {
                let project = crate::import::file(&path)?;
                let (history, conflict, status) = match History::read_companion(&path, &project) {
                    Ok(Companion::Absent) => (History::new(&project), None, Ok("곡 열림")),
                    Ok(Companion::Matched(history)) => {
                        (history, None, Ok("곡과 악보 편집 기록 열림"))
                    }
                    Ok(Companion::Different(history)) => {
                        (History::new(&project), Some(history), Ok("편집 기록 확인"))
                    }
                    Err(e) => (History::new(&project), None, Err(e)),
                };
                Ok((project, path, history, conflict, status))
            },
            |studio, result| match result {
                Ok((project, path, history, conflict, status)) => {
                    let status = match status {
                        Ok(message) => message.into(),
                        Err(e) if studio.format_notice.capture(&e) => Status::Error(format!(
                            "AMM ✓ · AMR · {}",
                            crate::i18n::tr(amm_runtime::archive::UPDATE_MESSAGE)
                        )),
                        Err(e) => Status::Error(format!(
                            "AMM을 열었지만 편집 기록을 읽지 못했습니다 · {e}"
                        )),
                    };
                    studio.install_project(project, Some(path.clone()), history);
                    studio.record_conflict = conflict;
                    studio.status = if super::recovery::is_copy(&path) {
                        "자동 복구본을 열었습니다. 새 파일로 저장하세요.".into()
                    } else {
                        status
                    };
                }
                Err(e) if studio.format_notice.capture(&e) => {
                    studio.status =
                        Status::Error(crate::i18n::tr(amm_runtime::archive::UPDATE_MESSAGE).into());
                }
                Err(e) => studio.status = Status::Error(format!("열기 실패 · {e}")),
            },
        );
    }
    pub(super) fn save_embedded_copy(&mut self) {
        if !self.can_save_song_info() {
            return;
        }
        let Some(mut path) = self
            .file_dialog
            .clone()
            .add_filter("AMM", &["amm"])
            .set_file_name(format!("{}-embedded.amm", self.p.title))
            .save_file()
        else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("amm");
        }
        if !crate::project::is_project_path(&path)
            || self.path.as_ref().is_some_and(|p| {
                p == &path
                    || p.canonicalize()
                        .is_ok_and(|v| Some(v) == path.canonicalize().ok())
            })
        {
            self.status = Status::Error("원본과 다른 AMM 경로를 선택하세요.".into());
            return;
        }
        let mut p = self.p.clone();
        p.linked_banks.clear();
        self.read_file(
            "음원 내장 사본 저장 중".into(),
            move || p.save(&path),
            |app, r| {
                app.status = match r {
                    Ok(()) => "사본 저장 완료 · 현재 곡의 연결은 유지됩니다.".into(),
                    Err(e) => Status::Error(e.to_string()),
                };
            },
        );
    }
    pub(super) fn save_record_file(&mut self) {
        if !self.can_save_song_info() {
            return;
        }
        let suggested = self
            .path
            .as_ref()
            .map(|p| p.with_extension("amr"))
            .unwrap_or_else(|| PathBuf::from(format!("{}.amr", self.p.title)));
        let mut dialog = self
            .file_dialog
            .clone()
            .add_filter("악보 편집 기록", &["amr"])
            .set_file_name(suggested.file_name().unwrap_or_default().to_string_lossy());
        if let Some(dir) = suggested.parent().filter(|p| !p.as_os_str().is_empty()) {
            dialog = dialog.set_directory(dir);
        }
        let Some(mut path) = dialog.save_file() else {
            return;
        };
        if path.extension().is_none() {
            path.set_extension("amr");
        }
        if !path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("amr"))
        {
            self.status = Status::Error("편집 기록의 확장자는 .amr로 지정하세요.".into());
            return;
        }
        self.finish_edits();
        self.history.mark("현재 악보 반영", None);
        self.finish_edits();
        let archive = self.history.record_file();
        self.read_file(
            "악보 편집 기록을 저장하는 중".into(),
            move || archive.save(&path).map(|()| path),
            |studio, result| {
                studio.status = match result {
                    Ok(path) => {
                        Status::Message(format!("악보 편집 기록 저장됨 · {}", path.display()))
                    }
                    Err(err) if studio.format_notice.capture(&err) => {
                        Status::Error(crate::i18n::tr(amm_runtime::archive::UPDATE_MESSAGE).into())
                    }
                    Err(err) => Status::Error(format!("편집 기록 저장 실패 · {err}")),
                }
            },
        );
    }
    pub(super) fn record_conflict_dialog(&mut self, ui: &mut Ui) {
        let mut choice = None;
        let dismiss = crate::dialogs::modal(ui.ctx(), "score-history-conflict", |ui| {
            ui.heading(crate::i18n::tr("악보와 편집 기록이 다릅니다"));
            let file = self
                .path
                .as_deref()
                .map(|p| p.with_extension("amr"))
                .unwrap_or_default();
            ui.label(format!(
                "{}에 저장한 시점과 현재 AMM의 악보가 다릅니다.",
                file.file_name().unwrap_or_default().to_string_lossy()
            ));
            ui.label(crate::i18n::paragraph(
                ui,
                "차이를 한 번의 편집으로 추가하면 현재 악보에서 이전 기록을 오갈 수 있습니다.",
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::tr("AMM만 열기")).clicked() {
                    choice = Some(false);
                }
                if ui.button(crate::i18n::tr("차이를 기록에 추가")).clicked() {
                    choice = Some(true);
                }
            });
        });
        if let Some(accept) = choice.or(dismiss.then_some(false))
            && let Some(mut history) = self.record_conflict.take()
        {
            if accept {
                history.reconcile(&self.p);
                self.ai = None;
                self.history = history;
                self.status = "현재 악보와의 차이를 편집 기록에 추가했습니다.".into();
            } else {
                self.status = "AMM 악보만 열었습니다.".into();
            }
        }
    }
}
