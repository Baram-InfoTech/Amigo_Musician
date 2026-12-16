use amm_runtime::lyrics::LyricFrame;
use eframe::egui::{Align, TextFormat, TextStyle, Ui, text::LayoutJob};

/// 한 줄의 번역이나 화음에도 각자의 시각에 맞춘 강조색을 사용한다.
pub fn layout(ui: &Ui, frame: LyricFrame<'_>) -> LayoutJob {
    let palette = crate::ui_theme::Palette::of(ui);
    let font = TextStyle::Body.resolve(ui.style());
    let normal = TextFormat::simple(font.clone(), palette.text);
    let sung = TextFormat::simple(font, palette.accent);
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    job.halign = Align::Center;
    for (index, line) in frame.lines().enumerate() {
        if index > 0 {
            job.append("\n", 0., normal.clone());
        }
        job.append(line.sung, 0., sung.clone());
        job.append(line.remaining, 0., normal.clone());
    }
    job
}
