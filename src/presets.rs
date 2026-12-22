//! 자주 쓰는 악기는 독립 AMI로, 추가 효과는 순서와 자동화 지점을 함께 저장한다.
//! 프로젝트 외부의 로컬 보관함이므로 원본 곡이나 장치를 참조하지 않는다.
use crate::{
    app::{Status, Studio},
    bank::Bank,
    i18n::tr,
};
use amm_runtime::fx::{Insert, InsertPoint};
use anyhow::{Result, ensure};
use eframe::egui::{self, Ui};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

enum Action {
    Save(PathBuf),
    Load(PathBuf),
}
fn filename(name: &str, ext: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()
        && name.len() <= 160
        && !name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c)))
    .then(|| format!("user-{name}.{ext}"))
}

fn menu(ui: &mut Ui, ext: &str, can_save: bool) -> Option<Action> {
    let root = crate::app::settings().join("presets");
    let mut action = None;
    // 이름을 입력하거나 목록을 스크롤하는 동안에는 메뉴를 유지한다.
    let button = ui.button(tr("프리셋"));
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(230.);
            let key = ui.id().with(ext);
            let mut name = ui.data_mut(|d| d.get_temp::<String>(key).unwrap_or_default());
            ui.add(
                egui::TextEdit::singleline(&mut name)
                    .desired_width(170.)
                    .hint_text(tr("프리셋 이름")),
            );
            let path = filename(&name, ext).map(|n| root.join(n));
            if ui
                .add_enabled(
                    can_save && path.as_ref().is_some_and(|p| !p.exists()),
                    egui::Button::new(tr("프리셋 저장")),
                )
                .clicked()
            {
                action = path.map(Action::Save);
                name.clear();
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(key, name.clone()));
            ui.separator();
            let filter = name.trim().to_lowercase();
            let mut files: Vec<_> = fs::read_dir(&root)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .filter_map(|e| {
                    let path = e.path();
                    let entry = path
                        .file_stem()?
                        .to_str()?
                        .strip_prefix("user-")?
                        .to_string();
                    (path.extension()? == ext && entry.to_lowercase().contains(&filter))
                        .then_some((entry, path))
                })
                .collect();
            files.sort();
            if files.is_empty() {
                ui.weak(tr("저장된 프리셋 없음"));
            }
            egui::ScrollArea::vertical()
                .max_height(240.)
                .show(ui, |ui| {
                    for (name, path) in files {
                        ui.horizontal(|ui| {
                            if ui
                                .add_sized([186., 24.], egui::Button::new(&name).truncate())
                                .on_hover_text(&name)
                                .clicked()
                            {
                                action = Some(Action::Load(path.clone()));
                                ui.data_mut(|d| d.remove::<String>(key));
                                ui.close();
                            }
                            ui.menu_button("×", |ui| {
                                ui.label(&name);
                                if ui.button(tr("삭제")).clicked() {
                                    if let Err(e) = fs::remove_file(&path) {
                                        ui.label(e.to_string());
                                    } else {
                                        ui.close();
                                    }
                                }
                            });
                        });
                    }
                });
        });
    action
}

pub(crate) fn instrument(app: &mut Studio, ui: &mut Ui) {
    match menu(ui, "ami", true) {
        Some(Action::Save(path)) => {
            let bank = Bank::collect(&app.p, &[app.patch]);
            app.read_file(
                tr("프리셋 저장").into(),
                move || -> Result<()> {
                    fs::create_dir_all(path.parent().unwrap())?;
                    let bank = bank?;
                    let tmp =
                        tempfile::NamedTempFile::new_in(path.parent().unwrap())?.into_temp_path();
                    bank.save(&tmp)?;
                    tmp.persist_noclobber(path)?;
                    Ok(())
                },
                |app, r| {
                    app.status = match r {
                        Ok(()) => Status::Message(tr("이 PC에 프리셋을 저장했습니다.").into()),
                        Err(e) => Status::Error(e.to_string()),
                    }
                },
            );
        }
        Some(Action::Load(path)) => {
            let src = path.clone();
            app.read_file(
                tr("악기 가져오기…").into(),
                move || Bank::open(&src),
                move |app, r| {
                    if let Err(e) = r.and_then(|bank| app.add_bank(bank, &path)) {
                        app.status = Status::Error(e.to_string());
                    }
                },
            );
        }
        None => {}
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Rack {
    #[serde(default)]
    graph: amm_runtime::fx::Graph,
    inserts: Vec<Insert>,
    #[serde(default)]
    curves: Vec<Vec<InsertPoint>>,
}
impl Rack {
    fn append(
        self,
        graph: &mut amm_runtime::fx::Graph,
        list: &mut Vec<Insert>,
        curves: &mut Vec<Vec<InsertPoint>>,
    ) -> Result<()> {
        ensure!(
            !self.inserts.is_empty() && list.len() + self.inserts.len() <= 32,
            "{} ≤ 32",
            tr("추가 효과")
        );
        let test = amm_runtime::fx::Console {
            master_graph: self.graph,
            master: self.inserts,
            master_curves: self.curves,
            ..Default::default()
        };
        ensure!(test.valid(0), "{} · {}", tr("프리셋"), tr("오류"));
        // 빠진 빈 자동화 레인을 먼저 채워 기존 효과의 곡선 인덱스를 보존한다.
        graph.append(list.len(), &test.master_graph, test.master.len());
        curves.resize_with(list.len(), Vec::new);
        curves.extend(test.master_curves);
        list.extend(test.master);
        Ok(())
    }
}
fn save(path: &Path, rack: &Rack) -> Result<()> {
    let root = path.parent().unwrap();
    fs::create_dir_all(root)?;
    let mut f = tempfile::NamedTempFile::new_in(root)?;
    f.write_all(&serde_json::to_vec_pretty(rack)?)?;
    f.persist_noclobber(path)?;
    Ok(())
}
pub(crate) fn effects(
    ui: &mut Ui,
    list: &mut Vec<Insert>,
    curves: &mut Vec<Vec<InsertPoint>>,
    graph: &mut amm_runtime::fx::Graph,
) {
    let key = ui.id().with("fx-preset-result");
    let result = match menu(ui, "json5", !list.is_empty()) {
        Some(Action::Save(path)) => save(
            &path,
            &Rack {
                graph: graph.clone(),
                inserts: list.clone(),
                curves: curves.clone(),
            },
        )
        .map(|()| tr("이 PC에 프리셋을 저장했습니다.")),
        Some(Action::Load(path)) => (|| -> Result<_> {
            let rack: Rack = json5::from_str(&fs::read_to_string(path)?)?;
            rack.append(graph, list, curves)?;
            Ok("")
        })(),
        None => {
            if let Some(s) = ui.data(|d| d.get_temp::<String>(key))
                && !s.is_empty()
            {
                ui.label(s);
            }
            return;
        }
    };
    ui.data_mut(|d| {
        d.insert_temp(
            key,
            result.map(str::to_owned).unwrap_or_else(|e| e.to_string()),
        )
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_are_local() {
        for invalid in ["", "..\\foo", "../escape", "/root", "c:test", "a\nb"] {
            assert!(filename(invalid, "ami").is_none());
        }
        assert_eq!(filename(" 킥 ", "ami").unwrap(), "user-킥.ami");
    }
    #[test]
    fn fx_preserves_slots_and_rejects_overflow() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("rack.json5");
        let rack = Rack {
            graph: Default::default(),
            inserts: vec![Insert::Chorus(0.5)],
            curves: vec![vec![InsertPoint {
                beat: 2.,
                value: Insert::Chorus(0.7),
                curve: amm_runtime::spatial::Easing::Bounce,
            }]],
        };
        save(&p, &rack).unwrap();
        assert!(save(&p, &rack).is_err());
        let mut list = vec![Insert::Gate(-40.)];
        let mut curves = vec![];
        json5::from_str::<Rack>(&fs::read_to_string(p).unwrap())
            .unwrap()
            .append(&mut Default::default(), &mut list, &mut curves)
            .unwrap();
        assert!(curves[0].is_empty());
        assert_eq!(curves[1], rack.curves[0]);
        list.resize(32, Insert::Chorus(0.));
        assert!(
            rack.append(&mut Default::default(), &mut list, &mut curves)
                .is_err()
        );
        assert_eq!(curves.len(), 2);
    }

    #[test]
    fn studio_kit_preset_relinks_all_children() {
        use crate::project::Project;
        let mut p = Project::studio();
        let id = p.tracks[3].patch;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(filename("드럼", "ami").unwrap());
        Bank::collect(&p, &[id]).unwrap().save(&path).unwrap();
        let (first, _) = Bank::open(&path).unwrap().append(&mut p).unwrap();
        assert_ne!(first, id);
        assert!(!p.patches[id].keymap.is_empty());
        for (key, &child) in &p.patches[id].keymap {
            let target = p.patches[first].keymap[key];
            assert_ne!(target, child);
            assert_eq!(
                p.samples[p.patches[child].sample].pcm,
                p.samples[p.patches[target].sample].pcm
            );
        }
        p.validate().unwrap();
    }
}
