//! 재생 준비와 저장 작업은 결과만 UI에 돌려준다. UI는 작업 스레드를 기다리지 않는다.
use anyhow::{Result, anyhow};
use eframe::egui;
use std::sync::mpsc::{self, TryRecvError};

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU8, Ordering},
};

// 0은 미측정, 1~101은 실제 0~100%다. 작업마다 별도 저장소를 쓴다.
#[derive(Default, Clone)]
pub struct Progress(Arc<AtomicU8>);

impl Progress {
    pub fn track<T>(self, work: impl FnOnce() -> T) -> T {
        amm_runtime::progress::observe(
            move |value| self.0.store(value + 1, Ordering::Relaxed),
            work,
        )
    }

    pub fn percent(&self) -> Option<u8> {
        self.0.load(Ordering::Relaxed).checked_sub(1)
    }
}

pub struct Task<T> {
    pub progress: Progress,
    rx: mpsc::Receiver<Result<T>>,
    cancelled: Arc<AtomicBool>,
}

impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl<T: Send + 'static> Task<T> {
    pub fn start(name: &str, run: impl FnOnce() -> Result<T> + Send + 'static) -> Result<Self> {
        Self::interruptible(name, move |_| run())
    }

    pub fn interruptible(
        name: &str,
        run: impl FnOnce(&AtomicBool) -> Result<T> + Send + 'static,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = cancelled.clone();
        let progress = Progress::default();
        let reporter = progress.clone();
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _ = tx.send(reporter.track(|| run(&flag)));
            })?;
        Ok(Self {
            rx,
            cancelled,
            progress,
        })
    }

    pub fn poll(&self) -> Option<Result<T>> {
        match self.rx.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err(anyhow!("백그라운드 작업이 중단되었습니다")))
            }
        }
    }
}

// 재생바와 정지 버튼은 계속 조작할 수 있도록 포인터를 가로채지 않는다.
pub fn playback(ui: &egui::Ui, percent: Option<u8>) {
    let ctx = ui.ctx();
    let palette = crate::ui_theme::Palette::of(ui);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("playback-progress"));
    let center = ctx.content_rect().center();
    let small = ctx.content_rect().height() < 280.;
    let size = if percent.is_none() {
        32.
    } else if small {
        38.
    } else {
        46.
    };
    let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(size));
    // 자동 크기 계산용 숨김 프레임 없이 첫 프레임에 바로 그린다.
    let mut overlay = egui::Ui::new(
        ctx.clone(),
        layer.id,
        egui::UiBuilder::new()
            .layer_id(layer)
            .max_rect(rect.expand(10.)),
    );
    overlay.set_clip_rect(ctx.content_rect());
    overlay.painter().circle(
        center,
        rect.width() / 2. + if small { 4. } else { 7. },
        palette.surface,
        egui::Stroke::new(1., palette.line),
    );
    paint(&overlay, rect, percent);
}

pub fn paint(ui: &egui::Ui, rect: egui::Rect, percent: Option<u8>) {
    let palette = crate::ui_theme::Palette::of(ui);
    if let Some(value) = percent {
        ui.painter()
            .circle_stroke(rect.center(), rect.width() / 2. - 2., (3., palette.line));
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{value}%"),
            egui::FontId::monospace(if rect.width() < 40. { 11. } else { 13. }),
            palette.text,
        );
    }
    egui::Spinner::new()
        .color(palette.accent)
        .paint_at(ui, rect);
}
