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
    for (i, height) in [6., 13., 21., 13., 6.].iter().enumerate() {
        let x = r.left() + 2. + 5. * i as f32;
        ui.painter().vline(
            x,
            r.center().y - height / 2. ..=r.center().y + height / 2.,
            (3., p.accent),
        );
    }
}

/// 짧은 라벨과 함께 쓰는 벡터 표시. 좁은 타임라인은 글자만으로도 전환할 수 있다.
pub enum Mark {
    Horizontal,
    Up,
    Down,
    Grid,
    Monitor,
    Sample(Color32),
    Moon,
}
impl Mark {
    fn draw(&self, painter: &egui::Painter, r: egui::Rect, ink: Color32) {
        let center = r.center();
        let p = |x, y| center + egui::vec2(x, y);
        let line = |a, b| painter.line_segment([a, b], Stroke::new(1.6, ink));
        match self {
            Self::Sample(color) => {
                painter.circle(center, 5., *color, (1., ink.gamma_multiply(0.55)));
            }
            Self::Monitor => {
                painter.rect_stroke(
                    egui::Rect::from_center_size(p(0., -1.5), egui::vec2(13., 9.)),
                    2.,
                    (1.4, ink),
                    StrokeKind::Middle,
                );
                line(p(0., 3.), p(0., 6.));
                line(p(-4., 6.), p(4., 6.));
            }
            Self::Moon => {
                let path = [
                    (0., -6.),
                    (-4., -4.),
                    (-6., 0.),
                    (-4., 4.),
                    (0., 6.),
                    (4., 5.),
                    (6., 2.),
                    (2., 2.),
                    (-1., 0.),
                    (-2., -3.),
                    (0., -6.),
                ];
                painter.add(Shape::line(path.map(|(x, y)| p(x, y)).to_vec(), (1.5, ink)));
            }
            Self::Horizontal => {
                for (x, y) in [(-6., -4.), (-2., 0.), (-5., 4.)] {
                    line(p(x, y), p(x + 8., y));
                }
            }
            Self::Grid => {
                for x in [-5., 0., 5.] {
                    for y in [-5., 0., 5.] {
                        painter.rect_filled(
                            egui::Rect::from_center_size(p(x, y), egui::Vec2::splat(3.)),
                            0.5,
                            ink,
                        );
                    }
                }
            }
            Self::Up | Self::Down => {
                let h = if matches!(self, Self::Up) { -6. } else { 6. };
                for (x, y) in [(-5., 0.), (0., -h), (5., 0.)] {
                    line(p(0., h), p(x, y));
                }
            }
        }
    }
}

pub fn choice(
    ui: &mut Ui,
    selected: bool,
    label: impl Into<String>,
    mark: Option<Mark>,
) -> Response {
    let label = label.into();
    let id = ui.id().with(("choice-icon", &label));
    let text = RichText::new(label);
    let ink = if selected {
        ui_theme::PLUM
    } else {
        Palette::of(ui).text
    };
    let text = if selected {
        text.strong().color(ink)
    } else {
        text
    };
    let button = if mark.is_some() {
        egui::Button::new((egui::Atom::custom(id, egui::Vec2::splat(15.)), text))
    } else {
        egui::Button::new(text)
    };
    let button = if selected {
        button.fill(ui_theme::AMBER).stroke(Stroke::NONE)
    } else {
        button.frame_when_inactive(false)
    };
    let painted = button.corner_radius(6).atom_ui(ui);
    if let (Some(mark), Some(rect)) = (mark, painted.rect(id)) {
        mark.draw(ui.painter(), rect, ink);
    }
    painted.response
}
