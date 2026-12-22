use crate::{
    app::{Status, Studio},
    bank::{Bank, BankCatalog, EXTENSION},
    import,
};
use amm_runtime::performance::{NoteInput, Performance};
use eframe::egui::{self, Ui};

use std::path::PathBuf;

pub enum Catalog {
    Amigo(BankCatalog),
    SoundFont(crate::soundfont::Catalog),
}

impl Catalog {
    fn read_selected(&mut self, checked: &[bool]) -> anyhow::Result<Bank> {
        match self {
            Self::Amigo(c) => c.read_selected(checked),
            Self::SoundFont(c) => c.read_selected(checked),
        }
    }
}

pub enum BankDialog {
    Export(Vec<bool>),
    Import {
        path: PathBuf,
        catalog: Box<Catalog>,
        names: Vec<String>,
        query: String,
        checked: Vec<bool>,
        error: Option<String>,
    },
}

impl Studio {
    pub fn import_instruments(&mut self) {
        let Some(path) = self
            .file_dialog
            .clone()
            .set_title("프로젝트에 악기 추가")
            .add_filter(
                "악기 모음 · 사운드폰트 · 트래커",
                &crate::file_types::extensions(&["bank", "soundfont", "instrument", "tracker"]),
            )
            .pick_file()
        else {
            return;
        };
        self.open_instruments(path);
    }

    pub fn open_instruments(&mut self, path: PathBuf) {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if crate::bank::is_bank_path(&path) || crate::soundfont::is_path(&path) {
            self.read_file(
                format!("악기 목록 읽는 중 · {name}"),
                move || -> anyhow::Result<BankDialog> {
                    let catalog = if crate::bank::is_bank_path(&path) {
                        Catalog::Amigo(BankCatalog::open(&path)?)
                    } else {
                        Catalog::SoundFont(crate::soundfont::Catalog::open(&path)?)
                    };
                    let names: Vec<_> = match &catalog {
                        Catalog::Amigo(c) => c.instruments().map(|p| p.name.clone()).collect(),
                        Catalog::SoundFont(c) => c.names().collect(),
                    };
                    let checked = vec![false; names.len()];
                    Ok(BankDialog::Import {
                        path,
                        catalog: Box::new(catalog),
                        names,
                        checked,
                        query: String::new(),
                        error: None,
                    })
                },
                |app, result| match result {
                    Ok(dialog) => app.bank_selection = Some(dialog),
                    Err(e) if app.format_notice.capture(&e) => {
                        app.status = Status::Error(
                            crate::i18n::tr(amm_runtime::archive::UPDATE_MESSAGE).into(),
                        );
                    }
                    Err(e) => app.status = Status::Error(format!("악기 목록 읽기 실패 · {e}")),
                },
            );
        } else {
            let source = path.clone();
            self.read_file(
                format!("악기 읽는 중 · {name}"),
                move || import::instrument_bank(&source),
                move |app, result| {
                    if result
                        .as_ref()
                        .is_err_and(|e| e.is::<crate::sfz::SampleAccess>())
                        && std::env::var_os("FLATPAK_ID").is_some()
                        && std::env::var_os("XDG_RUNTIME_DIR")
                            .is_some_and(|base| path.starts_with(PathBuf::from(base).join("doc")))
                        && let Some(folder) = app
                            .file_dialog
                            .clone()
                            .set_title("샘플을 함께 읽을 SFZ의 원래 폴더 선택")
                            .pick_folder()
                    {
                        let source = path.clone();
                        app.read_file(
                            "SFZ와 연결 샘플 읽는 중".into(),
                            move || crate::sfz::read_from(&source, &folder),
                            move |app, result| {
                                if let Err(e) = result.and_then(|bank| app.add_bank(bank, &path)) {
                                    app.status =
                                        Status::Error(format!("악기 가져오기 실패 · {e:#}"));
                                }
                            },
                        );
                        return;
                    }
                    if let Err(e) = result.and_then(|bank| app.add_bank(bank, &path)) {
                        app.status = Status::Error(format!("악기 가져오기 실패 · {e}"));
                    }
                },
            );
        }
    }

    pub(crate) fn add_bank(&mut self, bank: Bank, path: &std::path::Path) -> anyhow::Result<()> {
        let (first, count) = bank.append(&mut self.p)?;
        self.patch = first;
        self.history.mark_assets("악기 가져오기");
        self.dirty = true;
        self.status = Status::Message(format!(
            "{} × {count} · {}",
            crate::i18n::tr("악기 추가"),
            path.display()
        ));
        Ok(())
    }

    pub fn bank_dialog(&mut self, ui: &Ui) {
        if matches!(self.bank_selection, Some(BankDialog::Import { .. })) {
            self.import_bank_dialog(ui);
            return;
        }
        let Some(BankDialog::Export(selection)) = &mut self.bank_selection else {
            return;
        };
        let mut cancel = false;
        let mut save = false;
        let dismiss = crate::dialogs::modal(ui.ctx(), "export-instrument-bank", |ui| {
            ui.heading(crate::i18n::tr("악기 모음 내보내기"));
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("전체 선택")).clicked() {
                    for (selected, p) in selection.iter_mut().zip(&self.p.patches) {
                        *selected = !p.auxiliary;
                    }
                }
                if ui.button(crate::i18n::tr("선택 해제")).clicked() {
                    selection.fill(false);
                }
            });
            egui::ScrollArea::vertical()
                .max_height(280.)
                .show(ui, |ui| {
                    for (i, (selected, p)) in selection.iter_mut().zip(&self.p.patches).enumerate()
                    {
                        if !p.auxiliary || i == self.patch {
                            ui.push_id(i, |ui| ui.checkbox(selected, &p.name));
                        }
                    }
                });
            let count = selection.iter().filter(|v| **v).count();
            ui.label(format!("선택한 악기 {count}개 · 연결 샘플 자동 포함"));
            ui.horizontal(|ui| {
                cancel = ui.button(crate::i18n::tr("취소")).clicked();
                save = ui
                    .add_enabled(
                        count > 0,
                        egui::Button::new(crate::i18n::tr("파일로 저장…")),
                    )
                    .clicked();
            });
        });
        if cancel || dismiss {
            self.bank_selection = None;
            return;
        }
        if save {
            let Some(mut path) = self
                .file_dialog
                .clone()
                .set_title("악기 모음 저장")
                .add_filter("아미고 악기 모음", &[EXTENSION])
                .set_file_name(format!("{}.{}", self.p.title, EXTENSION))
                .save_file()
            else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension(EXTENSION);
            }
            let ids = selection
                .iter()
                .enumerate()
                .filter_map(|(i, &checked)| checked.then_some(i))
                .collect::<Vec<_>>();
            let project = self.p.clone();
            self.read_file(
                "악기 모음을 저장하는 중".into(),
                move || {
                    Bank::collect(&project, &ids)
                        .and_then(|bank| bank.save(&path))
                        .map(|()| (ids.len(), path))
                },
                |app, result| match result {
                    Ok((count, path)) => {
                        app.status =
                            Status::Message(format!("악기 {count}개 저장 · {}", path.display()));
                        app.bank_selection = None;
                    }
                    Err(e) => app.status = Status::Error(format!("악기 모음 저장 실패 · {e}")),
                },
            );
        }
    }

    fn import_bank_dialog(&mut self, parent: &Ui) {
        let Some(BankDialog::Import {
            path,
            catalog: _,
            names,
            query,
            checked,
            error,
        }) = &mut self.bank_selection
        else {
            return;
        };
        let mut cancel = false;
        let mut add = false;
        let mut preview = None;
        let dismiss = crate::dialogs::modal(parent.ctx(), "import-instrument-bank", |ui| {
            let bounds = ui.ctx().content_rect();
            ui.set_width((bounds.width() - 48.).clamp(150., 360.));
            ui.heading(crate::i18n::tr("가져올 악기 선택"));
            ui.label(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .as_ref(),
            );
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text(crate::i18n::tr("악기 이름 검색"))
                    .desired_width(f32::INFINITY),
            );
            let needle = query.trim().to_lowercase();
            let hits: Vec<_> = names
                .iter()
                .enumerate()
                .filter(|(_, n)| needle.is_empty() || n.to_lowercase().contains(&needle))
                .map(|(i, _)| i)
                .collect();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}개", hits.len()));
                for (name, v) in [("결과 모두 선택", true), ("결과 선택 해제", false)] {
                    if ui.button(name).clicked() {
                        for &i in &hits {
                            checked[i] = v;
                        }
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height((bounds.height() - 246.).clamp(64., 300.))
                .show_rows(ui, ui.spacing().interact_size.y, hits.len(), |ui, rows| {
                    for &index in &hits[rows] {
                        ui.push_id(index, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button("▶")
                                    .on_hover_text(crate::i18n::tr("이 악기만 미리듣기"))
                                    .clicked()
                                {
                                    preview = Some(index);
                                }
                                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                ui.checkbox(&mut checked[index], names[index].as_str())
                                    .on_hover_text(&names[index]);
                            });
                        });
                    }
                });
            ui.separator();
            let count = checked.iter().filter(|&&v| v).count();
            ui.label(format!("{}개 중 {count}개 선택", checked.len()));
            if let Some(message) = error.as_ref() {
                ui.colored_label(ui.visuals().error_fg_color, message);
            }
            ui.horizontal(|ui| {
                cancel = ui.button(crate::i18n::tr("취소")).clicked();
                add = ui
                    .add_enabled(
                        count > 0,
                        egui::Button::new(crate::i18n::tr("선택한 악기 추가")),
                    )
                    .clicked();
            });
        });
        if cancel || dismiss {
            self.bank_selection = None;
        } else if let Some(index) = preview {
            let mut dialog = self.bank_selection.take().unwrap();
            self.read_file(
                "악기 미리듣기 준비 중".into(),
                move || {
                    let BankDialog::Import { catalog, names, .. } = &mut dialog else {
                        unreachable!()
                    };
                    let mut only = vec![false; names.len()];
                    only[index] = true;
                    let result = catalog.read_selected(&only).and_then(audition);
                    (dialog, result)
                },
                |app, (mut dialog, result)| {
                    if let BankDialog::Import { error, .. } = &mut dialog {
                        *error = match result {
                            Err(e) => Some(e.to_string()),
                            Ok((project, root, key)) => {
                                let tx = app.audio.tx.clone();
                                let id = app.next_preview_id();
                                std::thread::Builder::new()
                                    .name("bank-preview".into())
                                    .spawn(move || {
                                        let mut perf = Performance::default();
                                        perf.on(
                                            &project,
                                            NoteInput::preview(id, root, key, 0.8),
                                            &tx,
                                        );
                                        std::thread::sleep(std::time::Duration::from_millis(850));
                                        perf.off(id, &tx);
                                    })
                                    .err()
                                    .map(|e| e.to_string())
                            }
                        };
                    }
                    app.bank_selection = Some(dialog);
                },
            );
        } else if add {
            let label = format!(
                "선택한 악기 읽는 중 · {}개",
                checked.iter().filter(|v| **v).count()
            );
            let dialog = self.bank_selection.take().unwrap();
            self.read_file(
                label,
                move || {
                    let mut dialog = dialog;
                    let BankDialog::Import {
                        catalog, checked, ..
                    } = &mut dialog
                    else {
                        unreachable!()
                    };
                    (catalog.read_selected(checked), dialog)
                },
                |app, (result, mut dialog)| {
                    let BankDialog::Import { path, error, .. } = &mut dialog else {
                        unreachable!()
                    };
                    if let Err(e) = result.and_then(|bank| app.add_bank(bank, path)) {
                        *error = Some(format!("악기 가져오기 실패 · {e}"));
                        app.bank_selection = Some(dialog);
                    }
                },
            );
        }
    }
}

// 임시 프로젝트에서만 기본 주법의 대표음을 찾는다. 가져올 악기나 현재 곡의 음원은 건드리지 않는다.
fn audition(bank: Bank) -> anyhow::Result<(crate::project::Project, usize, u8)> {
    let mut p = crate::project::Project::empty();
    let (id, _) = bank.append(&mut p)?;
    let patch = &p.patches[id];
    let key = (0..=127u8)
        .filter(|&key| {
            if patch.regions.is_empty() {
                patch.keymap.is_empty() || patch.keymap.contains_key(&key)
            } else {
                patch.regions.iter().any(|r| {
                    r.matches(key, 0.8, 0, 0, None) && r.trigger != crate::project::Trigger::Release
                })
            }
        })
        .min_by_key(|v| v.abs_diff(60))
        .ok_or_else(|| anyhow::anyhow!("기본 주법의 강도 0.8에 해당하는 음이 없습니다."))?;
    for patch in &mut p.patches {
        patch.fade_on_release = Some(true);
        patch.release = 0.12;
    }
    Ok((p, id, key))
}

#[test]
fn preview_finds_mapped_key_without_modifying_score() {
    let p = crate::project::Project::studio();
    let id = p.tracks[3].patch;
    let (temp, root, key) = audition(Bank::collect(&p, &[id]).unwrap()).unwrap();
    let patch = &temp.patches[root];
    assert!(
        patch.keymap.contains_key(&key)
            || patch
                .regions
                .iter()
                .any(|r| r.matches(key, 0.8, 0, 0, None))
    );
    assert!(temp.tracks.is_empty());
}
