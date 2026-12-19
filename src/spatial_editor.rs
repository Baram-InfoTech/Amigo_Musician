//! Shared channel position editor for the studio workspace and the standalone player.
use crate::formula_input::Number;
use crate::ui_theme::{Palette, channel_color};
use amm_runtime::spatial::LISTENER;
use eframe::egui::*;

pub fn edit(
    ui: &mut Ui,
    selected: usize,
    position: &mut Option<[f32; 3]>,
    positions: impl Iterator<Item = Option<[f32; 3]>>,
) -> bool {
    let old = *position;
    let mut xyz = old.unwrap_or(LISTENER);
    let mut changed = false;
    let width = ui.available_width().max(1.);
    let height = (width * 0.55)
        .min(ui.clip_rect().height() - 165.)
        .clamp(85., 260.);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let p = Palette::of(ui);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8, p.background);
    let plane = rect.shrink2(vec2((width * 0.1).min(20.), 20.));
    let c = plane.center();
    painter.hline(plane.x_range(), c.y, Stroke::new(1., p.line));
    painter.vline(c.x, plane.y_range(), Stroke::new(1., p.line));
    for (at, label) in [
        (pos2(c.x, rect.top() + 9.), "앞"),
        (pos2(c.x, rect.bottom() - 9.), "뒤"),
        (pos2(rect.left() + 10., c.y), "L"),
        (pos2(rect.right() - 10., c.y), "R"),
    ] {
        painter.text(
            at,
            Align2::CENTER_CENTER,
            crate::i18n::tr(label),
            FontId::proportional(12.),
            p.muted,
        );
    }
    if (response.clicked() || response.dragged())
        && let Some(pos) = response.interact_pointer_pos()
    {
        xyz[0] = ((pos.x - c.x) * 2. / plane.width()).clamp(-1., 1.);
        xyz[1] = ((c.y - pos.y) * 2. / plane.height()).clamp(-1., 1.);
        changed = true;
    }
    let point = |[x, y, _]: [f32; 3]| c + vec2(x * plane.width() * 0.5, -y * plane.height() * 0.5);
    for (i, other) in positions.enumerate().filter(|(i, _)| *i != selected) {
        painter.circle_filled(
            point(other.unwrap_or(LISTENER)),
            3.,
            channel_color(i, ui.visuals().dark_mode),
        );
    }
    painter.circle_stroke(c, 8., Stroke::new(1.3, p.muted));
    painter.text(
        c + vec2(0., 11.),
        Align2::CENTER_TOP,
        crate::i18n::tr("청자"),
        FontId::proportional(11.),
        p.muted,
    );
    painter.circle_filled(
        point(xyz),
        5.5,
        channel_color(selected, ui.visuals().dark_mode),
    );
    for (axis, name) in ["좌우", "앞뒤", "높이"].into_iter().enumerate() {
        ui.horizontal(|ui| {
            let label = ui.label(crate::i18n::tr(name));
            ui.spacing_mut().slider_width = (ui.available_width() - 54.).clamp(24., 245.);
            changed |= ui
                // 표시 자릿수를 맞추는 과정에서 자동 좌표를 수동 편집으로 취급하지 않는다.
                .add(
                    Number::slider(&mut xyz[axis], -1.0..=1.0)
                        .id_salt((selected, axis))
                        .clamp_existing_to_range(false)
                        .fixed_decimals(2),
                )
                .labelled_by(label.id)
                .changed();
        });
    }
    if ui
        .add_enabled(
            old.is_some(),
            Button::new(crate::i18n::tr("청자 위치로 복원")),
        )
        .clicked()
    {
        *position = None;
    } else if changed {
        *position = (xyz != LISTENER).then_some(xyz);
    }
    old != *position
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_an_animated_position_does_not_override_it() {
        let automatic = Some([0.51234, -0.71654, 0.28123]);
        let mut position = automatic;
        let mut frame = Context::default().run_ui(Default::default(), |ui| {
            assert!(!edit(ui, 0, &mut position, std::iter::empty()));
        });
        frame.textures_delta.clear();
        assert_eq!(position, automatic);
    }
}
