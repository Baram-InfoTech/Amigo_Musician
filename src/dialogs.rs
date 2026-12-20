//! Position in-app dialogs once per opening. Window drags and later pointer motion are independent.
use eframe::egui::{
    Align2, Area, Context, Id, Key, LayerId, Modal, Modifiers, Order, PointerButton, Pos2, Rect,
    Sense, Stroke, StrokeKind, Ui, UiKind, Window, vec2,
};

#[derive(Clone, Copy)]
struct Placement {
    pivot: Align2,
    point: Pos2,
}

impl Placement {
    fn near(bounds: Rect, pointer: Option<Pos2>) -> Self {
        let Some(p) = pointer.filter(|p| bounds.contains(*p)) else {
            return Self {
                pivot: Align2::CENTER_CENTER,
                point: bounds.center(),
            };
        };
        let left = p.x <= bounds.center().x;
        let top = p.y <= bounds.center().y;
        let pivot = match (left, top) {
            (true, true) => Align2::LEFT_TOP,
            (false, true) => Align2::RIGHT_TOP,
            (true, false) => Align2::LEFT_BOTTOM,
            (false, false) => Align2::RIGHT_BOTTOM,
        };
        Self {
            pivot,
            point: p + vec2(if left { 10. } else { -10. }, if top { 10. } else { -10. }),
        }
    }
}

fn placement(ctx: &Context, layer: LayerId) -> (Placement, bool) {
    let key = layer.id.with("opening-position");
    if ctx.memory(|m| m.areas().visible_last_frame(&layer))
        && let Some(saved) = ctx.data(|d| d.get_temp(key))
    {
        return (saved, false);
    }
    let saved = Placement::near(ctx.content_rect(), ctx.pointer_latest_pos());
    ctx.data_mut(|d| d.insert_temp(key, saved));
    (saved, true)
}

/// Returns true on Escape or an explicit UI close. Backdrop clicks draw attention instead.
pub fn modal(ctx: &Context, name: &'static str, contents: impl FnOnce(&mut Ui)) -> bool {
    let id = Id::new(name);
    let (at, opening) = placement(ctx, LayerId::new(Order::Foreground, id));
    let area = Area::new(id)
        .kind(UiKind::Modal)
        .order(Order::Foreground)
        .sense(Sense::hover())
        .pivot(at.pivot)
        .fixed_pos(at.point)
        .constrain_to(ctx.content_rect());
    let layer = area.layer();
    let result = Modal::new(id).area(area).show(ctx, contents);
    let backdrop_click = [
        PointerButton::Primary,
        PointerButton::Secondary,
        PointerButton::Middle,
    ]
    .into_iter()
    .any(|button| result.backdrop_response.clicked_by(button));
    let now = ctx.input(|i| i.time);
    let key = id.with("attention-start");
    if opening || (result.is_top_modal && backdrop_click) {
        ctx.data_mut(|d| d.insert_temp(key, now));
    }
    if let Some(start) = ctx.data(|d| d.get_temp::<f64>(key)) {
        let elapsed = (now - start) as f32;
        if elapsed < 0.6 {
            // Two gold pulses over the existing frame, without changing its size.
            let alpha = (elapsed * std::f32::consts::PI / 0.4).cos().powi(2);
            let stroke = Stroke::new(
                2.5,
                crate::ui_theme::Palette::for_context(ctx)
                    .warning
                    .gamma_multiply(alpha),
            );
            ctx.layer_painter(layer).rect_stroke(
                result.response.rect,
                ctx.global_style().visuals.menu_corner_radius,
                stroke,
                StrokeKind::Inside,
            );
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else {
            ctx.data_mut(|d| d.remove::<f64>(key));
        }
    }
    result.response.should_close()
        || (result.is_top_modal
            && !result.any_popup_open
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
}

/// 직접 열기에서만 모달을 띄운다. 자동 재생 중에는 목록 경고만 남긴다.
#[derive(Default)]
pub struct FormatNotice(Option<amm_runtime::archive::NewerFormat>);

impl FormatNotice {
    pub fn capture(&mut self, error: &anyhow::Error) -> bool {
        if let Some(info) = error.downcast_ref::<amm_runtime::archive::NewerFormat>() {
            self.0 = Some(*info);
            return true;
        }
        false
    }

    pub fn show(&mut self, ctx: &Context) {
        let Some(info) = self.0 else { return };
        if modal(ctx, "newer-file-format", |ui| {
            ui.set_width((ctx.content_rect().width() - 44.).clamp(120., 340.));
            ui.heading(format!(
                "{} v{} > v{}",
                info.format, info.version, info.supported
            ));
            ui.add(
                eframe::egui::Label::new(crate::i18n::paragraph(
                    ui,
                    amm_runtime::archive::UPDATE_MESSAGE,
                ))
                .wrap(),
            );
            if ui.button(crate::i18n::tr("확인")).clicked() {
                ui.close();
            }
        }) {
            self.0 = None;
        }
    }
}

pub fn window(ctx: &Context, title: &'static str) -> Window<'static> {
    let id = Id::new(title);
    let (at, opening) = placement(ctx, LayerId::new(Order::Middle, id));
    let window = Window::new(crate::i18n::tr(title))
        .id(id)
        .pivot(at.pivot)
        .constrain_to(ctx.content_rect())
        .collapsible(false);
    if opening {
        window.current_pos(at.point)
    } else {
        window
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn dialogs_extend_inward_at_the_edges_and_center_without_a_pointer() {
        let rect = Rect::from_min_max(pos2(0., 0.), pos2(650., 480.));
        for (p, pivot) in [
            (rect.left_top(), Align2::LEFT_TOP),
            (rect.right_top(), Align2::RIGHT_TOP),
            (rect.left_bottom(), Align2::LEFT_BOTTOM),
            (rect.right_bottom(), Align2::RIGHT_BOTTOM),
        ] {
            let at = Placement::near(rect, Some(p));
            assert_eq!(at.pivot, pivot);
            assert!(
                rect.contains_rect(
                    at.pivot
                        .anchor_rect(Rect::from_min_size(at.point, vec2(300., 160.)))
                )
            );
        }
        assert_eq!(Placement::near(rect, None).point, rect.center());
    }
}
