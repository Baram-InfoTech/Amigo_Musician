use crate::ui_theme::Palette;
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

pub(super) fn button(ui: &mut Ui, icon: Icon, tip: &str, width: f32, enabled: bool) -> bool {
    sized_button(ui, icon, tip, vec2(width, 36.), enabled)
}

pub(super) const HEADER_BUTTON_SIZE: f32 = 24.;

pub(super) fn header_button(ui: &mut Ui, icon: Icon, tip: &str) -> bool {
    sized_button(ui, icon, tip, Vec2::splat(HEADER_BUTTON_SIZE), true)
}

fn sized_button(ui: &mut Ui, icon: Icon, tip: &str, size: Vec2, enabled: bool) -> bool {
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
        let radius = (size.x.min(size.y) * 0.5 - 1.).min(16.) - if down { 1. } else { 0. };
        let mut ink = palette.muted;
        if icon.primary() {
            let face = if down {
                palette.accent.lerp_to_gamma(palette.background, 0.13)
            } else if hover {
                palette.accent.lerp_to_gamma(palette.text, 0.15)
            } else {
                palette.accent
            };
            p.circle_filled(center, radius + 1.5, palette.accent.gamma_multiply(0.22));
            p.circle_filled(center, radius, face);
            ink = palette.background;
        } else if hover || down {
            p.circle_filled(
                center,
                radius,
                if down {
                    palette.selected
                } else {
                    palette.hover
                },
            );
            ink = palette.text;
        }
        if matches!(
            icon,
            Icon::Repeat(true) | Icon::Shuffle(true) | Icon::Playlist(true)
        ) {
            p.circle_filled(
                center,
                radius,
                if hover {
                    palette.hover
                } else {
                    palette.selected
                },
            );
            ink = palette.accent;
            p.circle_filled(center + vec2(0., 9.), 1.4, ink);
        }
        if response.has_focus() {
            p.circle_stroke(center, radius + 1., Stroke::new(1.5, palette.text));
        }
        if matches!(icon, Icon::Warning) {
            ink = palette.warning;
        }
        icon.paint(p, center, ink, if down { 0.9 } else { 1. });
        response
    })
    .on_hover_text(tip)
    .clicked()
}
