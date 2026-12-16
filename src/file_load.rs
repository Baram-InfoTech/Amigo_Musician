//! Workers prepare owned data. Only the UI thread commits a completed import.
use crate::app::{Status, Studio};
use eframe::egui;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type Completion = Box<dyn FnOnce(&mut Studio) + Send>;

pub struct FileLoad {
    pub label: String,
    pub progress: crate::busy::Progress,
    receiver: Receiver<Completion>,
}

impl Studio {
    pub fn read_file<T: Send + 'static>(
        &mut self,
        label: String,
        read: impl FnOnce() -> T + Send + 'static,
        finish: impl FnOnce(&mut Self, T) + Send + 'static,
    ) {
        if self.loading.is_some() {
            return;
        }
        let (send, receiver) = mpsc::channel::<Completion>();
        let progress = crate::busy::Progress::default();
        let reporter = progress.clone();
        match std::thread::Builder::new()
            .name("musician-file".into())
            .spawn(move || {
                let result = reporter.track(read);
                let _ = send.send(Box::new(move |studio| finish(studio, result)));
            }) {
            Ok(_) => {
                self.loading = Some(FileLoad {
                    label,
                    receiver,
                    progress,
                })
            }
            Err(e) => self.status = Status::Error(format!("파일 작업 시작 실패 · {e}")),
        }
    }

    pub fn poll_file(&mut self) {
        let Some(load) = &self.loading else { return };
        let result = load.receiver.try_recv();
        if matches!(result, Err(TryRecvError::Empty)) {
            return;
        }
        self.loading = None;
        match result {
            Ok(finish) => finish(self),
            Err(_) => self.status = Status::Error("파일 읽기가 중단되었습니다".into()),
        }
    }
}

impl FileLoad {
    pub fn show(&self, ui: &mut egui::Ui) {
        egui::Modal::new(egui::Id::new("loading-file")).show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(46.), egui::Sense::hover());
                crate::busy::paint(ui, rect, self.progress.percent());
                ui.label(&self.label);
            });
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }
}
