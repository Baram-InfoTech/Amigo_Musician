//! 프로젝트와 분리한 로컬 색인. 다운로드와 공유는 각각 버튼을 눌러야 실행된다.
mod catalog;
use crate::{app::Studio, i18n::tr};
use anyhow::{Context, Result};
use catalog::{Item, OFFICIAL, kind};
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize, Serialize)]
struct Index {
    local: BTreeMap<PathBuf, Item>,
    favorites: BTreeSet<PathBuf>,
    recent: Vec<PathBuf>,
}

#[derive(Default)]
pub(crate) struct State {
    index: Index,
    loaded: bool,
    search: String,
    group: usize,
    format: &'static str,
    selected: Option<PathBuf>,
    downloaded: BTreeSet<PathBuf>,
    message: String,
    rights: bool,
    source: String,
    terms: String,
}

enum Action {
    Scan(Vec<PathBuf>),
    Download(Item),
    Use(Item, bool),
    Share(Vec<Item>, PathBuf),
}

fn root() -> PathBuf {
    crate::app::settings().join("library")
}
fn cache() -> PathBuf {
    root().join("music")
}

impl State {
    fn saved(&mut self) {
        let save = || -> Result<()> {
            fs::create_dir_all(root())?;
            let mut tmp = tempfile::NamedTempFile::new_in(root())?;
            serde_json::to_writer(&mut tmp, &self.index)?;
            tmp.persist(root().join("index.json"))?;
            Ok(())
        };
        if let Err(e) = save() {
            self.message = e.to_string();
        }
    }

    fn refresh(&mut self) {
        self.downloaded = OFFICIAL
            .iter()
            .filter(|i| {
                i.bundle()
                    .is_ok_and(|files| files.iter().all(|f| f.local_path(&cache()).is_file()))
            })
            .map(|i| i.file.clone())
            .collect();
    }

    fn activate(&mut self, item: &Item) {
        self.selected = Some(item.file.clone());
        self.source = item.source.clone();
        self.terms = item.terms.clone();
        self.rights = false;
        self.message.clear();
    }

    fn filters(&mut self, ui: &mut Ui, dialog: &rfd::FileDialog) -> Option<Action> {
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("파일 선택…")).clicked()
                && let Some(files) = dialog
                    .clone()
                    .add_filter("Amigo", &["ami", "amm", "aml", "json"])
                    .pick_files()
            {
                action = Some(Action::Scan(files));
            }
            if ui.button(tr("폴더 선택…")).clicked()
                && let Some(path) = dialog.clone().pick_folder()
            {
                action = Some(Action::Scan(vec![path]));
            }
            if ui.button(tr("자동 분석")).clicked() {
                self.refresh();
                action = Some(Action::Scan(self.index.local.keys().cloned().collect()));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (i, key) in [
                "전체",
                "내 파일",
                "GitHub",
                "다운로드됨",
                "즐겨찾기",
                "최근 사용",
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.group, i, tr(key));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .desired_width(ui.available_width().min(240.))
                    .hint_text(tr("검색")),
            );
            for ext in ["", "AMI", "AMM", "AML"] {
                ui.selectable_value(
                    &mut self.format,
                    ext,
                    if ext.is_empty() { tr("전체") } else { ext },
                );
            }
        });
        action
    }

    fn results(&mut self, ui: &mut Ui) {
        let filter = self.search.trim().to_lowercase();
        let mut found: Vec<_> = self
            .index
            .local
            .values()
            .chain(OFFICIAL.iter())
            .filter(|row| {
                let visible = match self.group {
                    1 => !row.official(),
                    2 => row.official(),
                    3 => self.downloaded.contains(&row.file),
                    4 => self.index.favorites.contains(&row.file),
                    5 => self.index.recent.contains(&row.file),
                    _ => true,
                };
                visible
                    && (self.format.is_empty() || kind(&row.file) == self.format)
                    && (filter.is_empty()
                        || [&row.title, &row.details, &row.source, &row.terms]
                            .iter()
                            .any(|s| s.to_lowercase().contains(&filter))
                        || row.file.to_string_lossy().to_lowercase().contains(&filter))
            })
            .collect();
        if self.group == 5 {
            found.sort_by_key(|row| self.index.recent.iter().position(|p| p == &row.file));
        }
        if found.is_empty() {
            ui.weak(tr("검색 결과가 없습니다."));
        }
        let mut select = None;
        let mut favorite = None;
        let height = (ui.available_height() * 0.50).clamp(90., 400.);
        egui::ScrollArea::vertical()
            .id_salt("music-results")
            .max_height(height)
            .show_rows(ui, 28., found.len(), |ui, range| {
                for item in &found[range] {
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.index.favorites.contains(&item.file), "★")
                            .on_hover_text(tr("즐겨찾기"))
                            .clicked()
                        {
                            favorite = Some(item.file.clone());
                        }
                        let tag = if !item.official() {
                            ""
                        } else if self.downloaded.contains(&item.file) {
                            "✓ "
                        } else {
                            "↓ "
                        };
                        let text = format!(
                            "{tag}{}   {:.1} MiB   {}",
                            kind(&item.file),
                            item.size as f64 / 1048576.,
                            item.title
                        );
                        if ui
                            .add_sized(
                                [ui.available_width(), 26.],
                                egui::Button::new(text)
                                    .selected(self.selected.as_ref() == Some(&item.file))
                                    .truncate(),
                            )
                            .on_hover_text(item.file.display().to_string())
                            .clicked()
                        {
                            select = Some((*item).clone());
                        }
                    });
                }
            });
        let visible = found
            .iter()
            .any(|i| Some(&i.file) == self.selected.as_ref());
        if let Some(path) = favorite {
            if !self.index.favorites.remove(&path) {
                self.index.favorites.insert(path);
            }
            self.saved();
        }
        if let Some(item) = select {
            self.activate(&item);
        } else if !visible {
            self.selected = None;
        }
    }

    fn detail(&mut self, ui: &mut Ui, dialog: &rfd::FileDialog, ready: bool) -> Option<Action> {
        let path = self.selected.as_ref()?;
        let item = self
            .index
            .local
            .get(path)
            .or_else(|| OFFICIAL.iter().find(|i| &i.file == path))?
            .clone();
        let mut action = None;
        ui.separator();
        ui.strong(&item.title);
        let cached = !item.official() || self.downloaded.contains(&item.file);
        let ext = kind(&item.file);
        let mut remove = false;
        ui.horizontal_wrapped(|ui| {
            if !cached {
                if ui.button(tr("GitHub 다운로드")).clicked() {
                    action = Some(Action::Download(item.clone()));
                }
            } else {
                if ext != "AML"
                    && ui
                        .add_enabled(
                            ready,
                            egui::Button::new(tr(if ext == "AMI" {
                                "악기 가져오기…"
                            } else {
                                "곡 열기"
                            })),
                        )
                        .clicked()
                {
                    action = Some(Action::Use(item.clone(), false));
                }
                if ext != "AMI" && ui.button(format!("▶ {}", tr("아미고 플레이어"))).clicked()
                {
                    action = Some(Action::Use(item.clone(), true));
                }
            }
            if !item.official()
                && ui
                    .button(tr("목록에서 제거"))
                    .on_hover_text(tr("목록에서만 제거합니다"))
                    .clicked()
            {
                remove = true;
            }
        });
        if remove {
            self.index.local.remove(&item.file);
            self.index.favorites.remove(&item.file);
            self.index.recent.retain(|p| *p != item.file);
            self.selected = None;
            self.saved();
            return None;
        }
        ui.add(egui::Label::new(item.file.display().to_string()).wrap());
        if !item.requires.is_empty() {
            ui.label(format!("+ {}", item.requires.join(" · ")));
        }
        if !item.details.is_empty() {
            ui.label(&item.details);
        }
        if item.official() {
            ui.hyperlink_to(tr("출처와 이용 조건"), &item.source);
            ui.weak(&item.terms);
        } else if !item.terms.is_empty() {
            ui.label(format!("{} · {}", item.source, item.terms));
        }
        if !item.sha256.is_empty() {
            ui.add(egui::Label::new(format!("SHA-256  {}", item.sha256)).wrap());
        }
        if cached && let Ok(plan) = item.plan(&self.index.local) {
            ui.collapsing(tr("공유 폴더 만들기…"), |ui| {
                for entry in &plan {
                    ui.label(entry.file.display().to_string());
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.source)
                        .desired_width(ui.available_width())
                        .hint_text(tr("출처")),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.terms)
                        .desired_width(ui.available_width())
                        .hint_text(tr("출처와 이용 조건")),
                );
                ui.checkbox(
                    &mut self.rights,
                    tr("내장 악기와 가사까지 배포 권한을 확인했습니다."),
                );
                if ui
                    .add_enabled(
                        self.rights
                            && !self.source.trim().is_empty()
                            && !self.terms.trim().is_empty(),
                        egui::Button::new(tr("저장 폴더 선택…")),
                    )
                    .clicked()
                    && let Some(dest) = dialog.clone().pick_folder()
                {
                    action = Some(Action::Share(plan.into_iter().cloned().collect(), dest));
                    self.rights = false;
                }
            });
        }
        action
    }
}

fn open_player(path: &Path) -> Result<()> {
    let exe = std::env::current_exe()?
        .with_file_name(format!("amigo-player{}", std::env::consts::EXE_SUFFIX));
    let mut child = std::process::Command::new(exe)
        .arg(path)
        .spawn()
        .context("Amigo Player")?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub(crate) fn ui(app: &mut Studio, ui: &mut Ui) {
    let ready = app.can_import();
    let s = &mut app.library;
    if !s.loaded {
        s.loaded = true;
        let file = root().join("index.json");
        if file.is_file() {
            match fs::File::open(file).and_then(|f| serde_json::from_reader(f).map_err(Into::into))
            {
                Ok(index) => s.index = index,
                Err(e) => s.message = e.to_string(),
            }
        }
        s.refresh();
    }
    let action = egui::ScrollArea::vertical()
        .id_salt("library-body")
        .show(ui, |ui| {
            let cmd = s.filters(ui, &app.file_dialog);
            if !s.message.is_empty() {
                ui.label(&s.message);
            }
            s.results(ui);
            cmd.or_else(|| s.detail(ui, &app.file_dialog, ready))
        })
        .inner;
    match action {
        Some(Action::Scan(paths)) => app.read_file(
            tr("자동 분석").into(),
            move || catalog::scan(paths),
            |app, result| {
                let s = &mut app.library;
                match result {
                    Ok((items, errors)) => {
                        s.group = 1;
                        s.search.clear();
                        s.format = "";
                        let first = items.first().map(|item| item.file.clone());
                        for item in items {
                            // 카탈로그로 가져온 항목의 검증 기준은 단순한 재분석으로 풀지 않는다.
                            if item.sha256.is_empty()
                                && s.index
                                    .local
                                    .get(&item.file)
                                    .is_some_and(|prev| !prev.sha256.is_empty())
                            {
                                continue;
                            }
                            s.index.local.insert(item.file.clone(), item);
                        }
                        if let Some(item) = first.and_then(|key| s.index.local.get(&key).cloned()) {
                            s.activate(&item);
                        }
                        s.message = errors.join("\n");
                        s.saved();
                    }
                    Err(e) => s.message = e.to_string(),
                }
            },
        ),
        Some(Action::Download(item)) => app.read_file(
            tr("GitHub 다운로드").into(),
            move || catalog::fetch_all(&item, &cache(), true),
            |app, result| {
                let s = &mut app.library;
                s.refresh();
                s.message = match result {
                    Ok(path) => path.display().to_string(),
                    Err(e) => e.to_string(),
                };
            },
        ),
        Some(Action::Use(item, player)) => {
            let selected = item.file.clone();
            let plan = item
                .plan(&s.index.local)
                .map(|items| items.into_iter().cloned().collect());
            app.read_file(
                item.title.clone(),
                move || {
                    if item.official() {
                        catalog::fetch_all(&item, &cache(), false)
                    } else {
                        catalog::checked_local(&item, plan)
                    }
                },
                move |app, result| {
                    let s = &mut app.library;
                    match result {
                        Ok(path) => {
                            s.index.recent.retain(|p| *p != selected);
                            s.index.recent.insert(0, selected);
                            s.index.recent.truncate(24);
                            s.saved();
                            if player {
                                if let Err(e) = open_player(&path) {
                                    s.message = e.to_string();
                                }
                            } else if kind(&path) == "AMI" {
                                app.open_instruments(path);
                            } else if app.can_import() {
                                app.library_open(path);
                            }
                        }
                        Err(e) => s.message = e.to_string(),
                    }
                },
            )
        }
        Some(Action::Share(file, dest)) => {
            let source = s.source.clone();
            let terms = s.terms.clone();
            app.read_file(
                tr("공유 폴더 만들기…").into(),
                move || catalog::share(&file, &cache(), &dest, source, terms),
                |app, result| {
                    app.library.message = match result {
                        Ok(path) => path.display().to_string(),
                        Err(e) => e.to_string(),
                    };
                },
            );
        }
        None => {}
    }
}

#[cfg(test)]
#[test]
fn catalog_fits_narrow_windows_and_filters_cached_music() {
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::fonts::definitions());
    let dialog = rfd::FileDialog::new();
    let mut state = State::default();
    let item = OFFICIAL
        .iter()
        .find(|row| kind(&row.file) == "AML")
        .unwrap();
    state.activate(item);
    state.downloaded.insert(item.file.clone());
    state.group = 3;
    state.format = "AML";
    for w in [280.0, 390.0, 910.0] {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, 530.),
            )),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                assert!(state.filters(ui, &dialog).is_none());
                state.results(ui);
                assert_eq!(state.selected.as_ref(), Some(&item.file));
                assert!(state.detail(ui, &dialog, true).is_none());
                assert!(
                    ui.min_rect().right() <= w + 1.0,
                    "{} / {w}",
                    ui.min_rect().right()
                );
            });
        })
        .textures_delta
        .clear();
    }
}
