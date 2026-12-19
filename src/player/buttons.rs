use crate::ui_theme::{AMBER, PLUM, Palette};
use eframe::egui::*;

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Open,
    Add,
    Repeat(bool),
    Shuffle(bool),
    Playlist(bool),
    Warning,
    Stage,
    Output,
    Start,
    Back,
    Play,
    Pause,
    Forward,
    End,
}

impl Icon {
    fn primary(self) -> bool {
        matches!(self, Self::Play | Self::Pause)
    }

    fn navigation(self) -> bool {
        matches!(self, Self::Start | Self::Back | Self::Forward | Self::End)
    }

    fn paint(self, painter: &Painter, center: Pos2, ink: Color32, scale: f32) {
        let point = |x: f32, y: f32| center + vec2(x, y) * scale;
        let bar = |x, y, w, h| {
            painter.rect_filled(Rect::from_min_size(point(x, y), vec2(w, h) * scale), 1, ink);
        };
        let triangle = |x: f32, direction: f32, width: f32, height: f32| {
            painter.add(Shape::convex_polygon(
                vec![
                    point(x, -height / 2.),
                    point(x + direction * width, 0.),
                    point(x, height / 2.),
                ],
                ink,
                Stroke::NONE,
            ));
        };
        let stroke = Stroke::new(1.55 * scale, ink);
        match self {
            Self::Output => {
                let arc: Vec<_> = (0..=16)
                    .map(|i| {
                        let a = std::f32::consts::PI * i as f32 / 16.;
                        point(-3. - 7. * a.cos(), 1. - 7. * a.sin())
                    })
                    .collect();
                painter.add(Shape::line(arc, stroke));
                bar(-11., 0., 3.5, 6.);
                bar(1.5, 0., 3.5, 6.);
                painter.add(Shape::convex_polygon(
                    vec![point(8., -1.), point(14., -1.), point(11., 2.)],
                    ink,
                    Stroke::NONE,
                ));
            }
            Self::Play => triangle(-4., 1., 11., 13.),
            Self::Pause => {
                bar(-4.8, -6., 3.4, 12.);
                bar(1.4, -6., 3.4, 12.);
            }
            Self::Start => {
                bar(-6., -5.5, 2., 11.);
                triangle(5.5, -1., 8., 11.);
            }
            Self::End => {
                triangle(-5.5, 1., 8., 11.);
                bar(4., -5.5, 2., 11.);
            }
            Self::Back | Self::Forward => {
                let direction = if matches!(self, Self::Forward) {
                    1.
                } else {
                    -1.
                };
                triangle(-6.5 * direction, direction, 6.6, 10.);
                triangle(0.6 * direction, direction, 6.6, 10.);
            }
            Self::Playlist(_) => {
                for y in [-4.5, 0., 4.5] {
                    painter.circle_filled(point(-6., y), scale, ink);
                    painter.line_segment([point(-2.5, y), point(6., y)], stroke);
                }
            }
            Self::Repeat(_) => {
                for direction in [1., -1.] {
                    let arrow = [(-6., -0.5), (-6., -2.), (-4., -4.), (5.5, -4.)];
                    painter.add(Shape::line(
                        arrow
                            .map(|(x, y)| point(x * direction, y * direction))
                            .to_vec(),
                        stroke,
                    ));
                    let head = [(2.5, -7.), (5.8, -4.), (2.5, -1.)];
                    painter.add(Shape::line(
                        head.map(|(x, y)| point(x * direction, y * direction))
                            .to_vec(),
                        stroke,
                    ));
                }
            }
            Self::Shuffle(_) => {
                for direction in [1., -1.] {
                    painter.add(Shape::line(
                        [(-7., 4.), (-4., 4.), (3.5, -4.), (7., -4.)]
                            .map(|(x, y)| point(x, y * direction))
                            .to_vec(),
                        stroke,
                    ));
                    painter.add(Shape::line(
                        [(4., -7.), (7., -4.), (4., -1.)]
                            .map(|(x, y)| point(x, y * direction))
                            .to_vec(),
                        stroke,
                    ));
                }
            }
            Self::Open => {
                painter.add(Shape::closed_line(
                    vec![
                        point(-7., -4.8),
                        point(-2., -4.8),
                        point(0., -2.5),
                        point(7., -2.5),
                        point(7., 5.),
                        point(-7., 5.),
                    ],
                    stroke,
                ));
                painter.line_segment([point(-6., 0.), point(6., 0.)], stroke);
            }
            Self::Add => {
                painter.line_segment([point(-5., 0.), point(5., 0.)], stroke);
                painter.line_segment([point(0., -5.), point(0., 5.)], stroke);
            }
            Self::Stage => {
                painter.circle_stroke(center, 6.5 * scale, stroke);
                painter.circle_filled(center, 2.4 * scale, ink);
            }
            Self::Warning => {
                painter.add(Shape::closed_line(
                    vec![point(0., -6.5), point(7., 5.5), point(-7., 5.5)],
                    stroke,
                ));
                bar(-0.85, -2.4, 1.7, 4.);
                bar(-0.85, 3., 1.7, 1.5);
            }
        }
    }
}

pub(super) const BUTTON_ROW_HEIGHT: f32 = 52.;
const PLAY_MARGIN: f32 = 3.;

/// 캡슐은 배경만 그린다. 버튼의 클릭 영역은 위아래로 돌출된 부분까지 포함한다.
pub(super) fn transport_capsule(ui: &Ui, group: Rect, primary_width: f32) {
    let palette = Palette::of(ui);
    let height = primary_width - 2. * (PLAY_MARGIN + 5.);
    let rect = Rect::from_center_size(group.center(), vec2(group.width() + 8., height));
    let fill = if ui.visuals().dark_mode {
        palette.control
    } else {
        palette.surface
    };
    ui.painter().rect(
        rect,
        height / 2.,
        fill,
        Stroke::new(1., palette.line),
        StrokeKind::Inside,
    );
}

pub(super) fn button(ui: &mut Ui, icon: Icon, tip: &str, width: f32, enabled: bool) -> bool {
    let height = if icon.primary() { width } else { 36. };
    sized_button(ui, icon, tip, vec2(width, height), enabled)
}

pub(super) const HEADER_BUTTON_SIZE: f32 = 24.;

pub(super) fn header_button(ui: &mut Ui, icon: Icon, tip: &str) -> bool {
    sized_button(ui, icon, tip, Vec2::splat(HEADER_BUTTON_SIZE), true)
}

fn sized_button(ui: &mut Ui, icon: Icon, tip: &str, size: Vec2, enabled: bool) -> bool {
    let tip = crate::i18n::tr(tip);
    ui.add_enabled(enabled, |ui: &mut Ui| {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| match icon {
            Icon::Repeat(on) | Icon::Shuffle(on) | Icon::Playlist(on) => {
                WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), on, tip)
            }
            _ => WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), tip),
        });
        let palette = Palette::of(ui);
        let p = ui.painter();
        let center = rect.center();
        let down = response.is_pointer_button_down_on();
        let hover = response.hovered() && ui.is_enabled();
        let face = rect.shrink2(vec2(1., if down { 4. } else { 2. }));
        let on = matches!(
            icon,
            Icon::Repeat(true) | Icon::Shuffle(true) | Icon::Playlist(true)
        );
        let mut ink = if matches!(icon, Icon::Start | Icon::End) {
            palette.muted
        } else {
            palette.text
        };
        let amber = if hover {
            AMBER.lerp_to_gamma(Color32::WHITE, 0.15)
        } else {
            AMBER
        };
        let mut scale = 1.;
        if icon.primary() {
            let radius = size.x / 2. - PLAY_MARGIN - if down { 1. } else { 0. };
            p.circle_filled(center, radius + 2.5, AMBER.gamma_multiply(0.22));
            p.circle_filled(center, radius, amber);
            if response.has_focus() {
                p.circle_stroke(center, radius + 1.5, (1.5, palette.text));
            }
            scale = radius / 16.;
            ink = PLUM;
        } else if icon.navigation() {
            let radius = (size.x * 0.5 - 1.).min(15.);
            if hover || down {
                p.circle_filled(center, radius, palette.hover);
            }
            if response.has_focus() {
                p.circle_stroke(center, radius, (1.5, palette.text));
            }
            scale = (size.x / 30.).clamp(0.9, 1.2);
        } else if on {
            p.rect_filled(face, 7, amber);
            ink = PLUM;
        } else if hover || down || matches!(icon, Icon::Output) {
            p.rect_filled(
                face,
                6,
                if hover || down {
                    palette.hover
                } else {
                    palette.control
                },
            );
        }
        if response.has_focus() && !icon.primary() && !icon.navigation() {
            p.rect_stroke(face, 7, Stroke::new(1.5, palette.text), StrokeKind::Inside);
        }
        if matches!(icon, Icon::Warning) {
            ink = palette.warning;
        }
        icon.paint(p, center, ink, scale * if down { 0.9 } else { 1. });
        response
    })
    .on_hover_text(tip)
    .clicked()
}
