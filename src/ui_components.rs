use crate::ui_theme::{self, Palette};
use eframe::egui::{self, Color32, Frame, Margin, RichText, Ui};
use eframe::egui::{Label, Response, Sense, Shape, Stroke, StrokeKind, UiBuilder, epaint};

pub fn surface(ui: &Ui) -> Frame {
    Frame::NONE
        .fill(Palette::of(ui).surface)
        .inner_margin(Margin::symmetric(ui_theme::PAD, 6))
}

pub fn badge(ui: &mut Ui, text: &str) {
    let p = Palette::of(ui);
    Frame::NONE
        .fill(p.selected)
        .corner_radius(ui_theme::RADIUS)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().strong().color(p.accent));
        });
}

pub enum Feedback {
    Waiting,
    Empty,
    Error,
}

pub fn feedback(ui: &mut Ui, state: Feedback, text: impl Into<String>) {
    let p = Palette::of(ui);
    let color = match state {
        Feedback::Error => p.error,
        _ => p.muted,
    };
    Frame::NONE
        .fill(p.control)
        .corner_radius(ui_theme::RADIUS)
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if matches!(state, Feedback::Waiting) {
                    ui.add(egui::Spinner::new().size(ui_theme::CAPTION).color(p.accent));
                }
                ui.colored_label(color, text.into());
            });
        });
}

pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(8., 8.), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 3.5, color);
}

pub fn list_row(
    ui: &mut Ui,
    selected: bool,
    selectable: bool,
    contents: impl FnOnce(&mut Ui),
) -> Response {
    let background = ui.painter().add(Shape::Noop);
    let sense = if selectable {
        Sense::click()
    } else {
        Sense::hover()
    };
    let row = ui
        .scope_builder(UiBuilder::new().sense(sense), |ui| {
            Frame::NONE
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    contents(ui);
                });
        })
        .response;
    let hovered = ui.rect_contains_pointer(row.rect);
    if selected || hovered || row.has_focus() {
        let visuals = ui.visuals();
        let fill = if selected {
            visuals.selection.bg_fill
        } else {
            visuals.widgets.hovered.bg_fill
        };
        let stroke = if hovered || row.has_focus() {
            visuals.widgets.hovered.bg_stroke
        } else {
            Stroke::NONE
        };
        ui.painter().set(
            background,
            epaint::RectShape::new(row.rect, ui_theme::RADIUS, fill, stroke, StrokeKind::Inside),
        );
    }
    row
}

pub fn row_label(ui: &mut Ui, text: &str) {
    ui.add(Label::new(text).selectable(false));
}

pub fn brand_mark(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(24., 24.), Sense::hover());
    let p = Palette::of(ui);
    ui.painter().rect_filled(r, ui_theme::RADIUS, p.selected);
    for (i, height) in [6., 12., 16., 9.].iter().enumerate() {
        let x = r.left() + 6. + 4. * i as f32;
        ui.painter().vline(
            x,
            r.center().y - height / 2. ..=r.center().y + height / 2.,
            (2., p.accent),
        );
    }
}
