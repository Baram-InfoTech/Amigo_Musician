//! 모드와 악기 종류를 같은 20포인트 좌표계에서 그리는 단색 아이콘.
use crate::project::Family;
use eframe::egui::{Color32, Painter, Rect, Shape, Stroke, pos2};

pub fn paint(painter: &Painter, rect: Rect, mode: usize, color: Color32) {
    draw(painter, rect, Symbol::Mode(mode), color);
}

pub fn instrument(painter: &Painter, rect: Rect, family: Family, color: Color32) {
    draw(painter, rect, Symbol::Instrument(family), color);
}

enum Symbol {
    Mode(usize),
    Instrument(Family),
}

fn draw(painter: &Painter, rect: Rect, symbol: Symbol, color: Color32) {
    let scale = rect.width().min(rect.height()) / 20.;
    let point = |x: f32, y: f32| pos2(rect.left() + x * scale, rect.top() + y * scale);
    let stroke = Stroke::new(1.55 * scale, color);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    match symbol {
        Symbol::Mode(crate::layout::SONG_MODE) => {
            line(&[(2., 3.), (18., 3.), (18., 17.), (2., 17.), (2., 3.)]);
            painter.circle_stroke(point(10., 10.), 4.6 * scale, stroke);
            painter.circle_filled(point(10., 10.), 1.2 * scale, color);
        }
        Symbol::Mode(crate::layout::VOCAL_MODE) => {
            painter.rect_stroke(
                Rect::from_min_max(point(7., 1.), point(13., 12.)),
                3. * scale,
                stroke,
                eframe::egui::StrokeKind::Inside,
            );
            line(&[
                (3., 9.),
                (4., 13.),
                (7., 15.),
                (13., 15.),
                (16., 13.),
                (17., 9.),
            ]);
            line(&[(10., 15.), (10., 19.)]);
        }
        Symbol::Mode(crate::layout::LIBRARY_MODE) => {
            for x in [2., 6., 10.] {
                line(&[(x, 3.), (x, 17.)]);
            }
            line(&[(14., 3.), (18., 16.)]);
        }
        Symbol::Mode(crate::layout::LIVE_MODE) => {
            for x in [2., 8., 14.] {
                for y in [2., 8., 14.] {
                    painter.rect_filled(
                        Rect::from_min_max(point(x, y), point(x + 4., y + 4.)),
                        scale,
                        color,
                    );
                }
            }
        }
        Symbol::Mode(crate::layout::ARRANGE_MODE) => {
            for (x, y, w) in [(2., 3., 9.), (7., 8., 11.), (3., 13., 5.), (10., 13., 6.)] {
                painter.rect_filled(
                    Rect::from_min_max(point(x, y), point(x + w, y + 3.)),
                    scale,
                    color,
                );
            }
        }
        Symbol::Mode(crate::layout::MIX_MODE) => {
            for (x, y) in [(4., 7.), (10., 13.), (16., 5.)] {
                line(&[(x, 2.), (x, 18.)]);
                line(&[(x - 2., y), (x + 2., y)]);
            }
        }
        Symbol::Mode(0) | Symbol::Instrument(Family::Keys) => {
            // Keyboard
            line(&[(2., 4.), (18., 4.), (18., 16.), (2., 16.), (2., 4.)]);
            for x in [7.3, 12.7] {
                painter.rect_filled(
                    Rect::from_min_max(point(x - 1.3, 4.), point(x + 1.3, 10.5)),
                    0.,
                    color,
                );
                line(&[(x, 10.), (x, 16.)]);
            }
        }
        Symbol::Instrument(Family::Drums) => {
            line(&[(2., 7.), (18., 7.), (18., 16.), (2., 16.), (2., 7.)]);
            line(&[(3., 8.), (6., 15.), (10., 8.), (14., 15.), (17., 8.)]);
            line(&[(4., 2.), (13., 5.)]);
        }
        Symbol::Instrument(Family::Strings) => {
            painter.circle_stroke(point(6.5, 13.5), 4.4 * scale, stroke);
            line(&[
                (6.5, 13.5),
                (15., 5.),
                (15., 3.),
                (17., 2.),
                (18., 4.),
                (16., 6.),
            ]);
            line(&[(4.7, 12.5), (7.5, 15.3)]);
        }
        Symbol::Instrument(Family::Wind) => {
            line(&[(2., 15.), (15., 2.), (18., 5.), (5., 18.), (2., 15.)]);
            for (x, y) in [(7., 13.), (10., 10.), (13., 7.)] {
                painter.circle_filled(point(x, y), 0.9 * scale, color);
            }
        }
        Symbol::Mode(1) => {
            // Play
            line(&[(5., 3.), (16., 10.), (5., 17.), (5., 3.)]);
        }
        Symbol::Mode(2) => {
            // Timeline lanes with recorded notes
            for (y, start, end) in [(5., 3., 9.), (10., 8., 16.), (15., 5., 12.)] {
                line(&[(2., y), (18., y)]);
                painter.rect_filled(
                    Rect::from_min_max(point(start, y - 1.8), point(end, y + 1.8)),
                    0.7,
                    color,
                );
            }
        }
        Symbol::Mode(3) => {
            // Beamed notes
            line(&[(7., 14.), (7., 5.), (16., 3.), (16., 12.)]);
            line(&[(7., 7.5), (16., 5.5)]);
            for (x, y) in [(5., 14.5), (14., 12.5)] {
                painter.circle_filled(point(x, y), 2.7 * scale, color);
            }
        }
        Symbol::Mode(_) => {
            // Spatial axes inside a cube
            line(&[
                (10., 2.),
                (18., 6.5),
                (18., 14.),
                (10., 18.5),
                (2., 14.),
                (2., 6.5),
                (10., 2.),
            ]);
            line(&[(2., 6.5), (10., 11.), (18., 6.5)]);
            line(&[(10., 11.), (10., 18.5)]);
        }
    }
}
