//! 사용자가 지정한 AMM·AMR과 분리된 두 개의 복구 슬롯. 음악이나 AMI를 수정하지 않는다.
use super::{Status, Studio, settings};
use crate::project::Project;
use eframe::egui::Ui;
use std::{
    path::{Path, PathBuf},
    thread::JoinHandle,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Recovery {
    saved: Option<usize>,
    due: Option<Instant>,
    work: Option<JoinHandle<anyhow::Result<()>>>,
}
fn folder() -> PathBuf {
    settings().join("recovery")
}
fn slots(dir: &Path) -> [PathBuf; 2] {
    let mut paths = [dir.join("snapshot-1.amm"), dir.join("snapshot-2.amm")];
    paths.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    paths
}
pub(super) fn is_copy(path: &Path) -> bool {
    path.parent() == Some(folder().as_path())
        && matches!(
            path.file_name().and_then(|s| s.to_str()),
            Some("snapshot-1.amm" | "snapshot-2.amm")
        )
}
fn snapshot(dir: &Path, mut p: Project) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    // 외부 모음이 사라져도 복구할 수 있게 이 복사본에만 음원을 포함한다.
    p.linked_banks.clear();
    p.save(&slots(dir)[0])
}
impl Studio {
    pub(super) fn recovery_tick(&mut self) {
        let idle = self.idle() && !self.layout_edit && self.held.is_empty();
        let r = &mut self.recovery;
        if r.work.as_ref().is_some_and(|w| w.is_finished()) {
            let result = r
                .work
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("작업 중단")));
            if let Err(e) = result {
                r.saved = None;
                self.status = Status::Error(format!("자동 복구 저장 실패 · {e}"));
            }
        }
        let node = self.history.node_id();
        if !self.dirty || r.saved == Some(node) {
            r.due = None;
            return;
        }
        let now = Instant::now();
        let due = *r.due.get_or_insert(now + Duration::from_secs(180));
        if now < due || !idle || r.work.is_some() {
            return;
        }
        let copy = self.p.clone();
        r.due = None;
        match std::thread::Builder::new()
            .name("amigo-recovery".into())
            .spawn(move || snapshot(&folder(), copy))
        {
            Ok(w) => {
                r.work = Some(w);
                r.saved = Some(node);
            }
            Err(e) => self.status = Status::Error(format!("자동 복구 시작 실패 · {e}")),
        }
    }
    pub(super) fn new_recovery_session(&mut self) {
        self.recovery.saved = None;
        self.recovery.due = None;
    }
    pub(super) fn recovery_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(crate::i18n::tr("자동 복구본 열기"), |ui| {
            ui.weak(crate::i18n::paragraph(
                ui,
                "수정 후 3분 간격으로 대기 중 저장 · 최근 2개",
            ));
            let mut found = false;
            for path in slots(&folder()).into_iter().rev() {
                let Ok(time) = path.metadata().and_then(|m| m.modified()) else {
                    continue;
                };
                found = true;
                let stamp: chrono::DateTime<chrono::Local> = time.into();
                if ui
                    .button(format!("{} · 새 사본", stamp.format("%Y-%m-%d %H:%M:%S")))
                    .clicked()
                {
                    self.request_song(super::SongRequest::Open(path));
                    ui.close();
                }
            }
            if !found {
                ui.weak(crate::i18n::tr("저장된 복구본 없음"));
            }
        });
    }
}
#[test]
fn independent_copies_rotate_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::studio();
    p.linked_banks.push("missing-bank.ami".into());
    for title in ["A", "B", "C"] {
        p.title = title.into();
        snapshot(dir.path(), p.clone()).unwrap();
    }
    let loaded = slots(dir.path()).map(|path| Project::open(&path).unwrap());
    assert_eq!(loaded.map(|q| q.title), ["B", "C"]);
    assert_eq!(p.linked_banks.len(), 1);
    assert!(!is_copy(&dir.path().join("snapshot-1.amm")));
}
