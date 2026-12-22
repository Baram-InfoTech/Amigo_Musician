//! 마우스와 숫자 입력이 동일한 인서트(또는 자동화 도착점)를 직접 편집한다.
use crate::ui_theme::Palette;
use amm_runtime::fx::Insert;
use eframe::egui::{self, Align2, FontId, Ui, pos2, vec2};

pub fn eq(ui: &mut Ui, effect: &mut Insert, rate: f32) {
    if !matches!(effect, Insert::Peak { .. }) {
        return;
    }
    let (r, s) = ui.allocate_exact_size(
        vec2(ui.available_width(), 136.),
        egui::Sense::click_and_drag(),
    );
    let pal = Palette::of(ui);
    let pen = ui.painter_at(r);
    pen.rect_filled(r, 5., pal.background);
    let grid = r.shrink2(vec2(12., 15.));
    let top = 20000f32.min(rate * 0.45);
    let hz_at = |x: f32| 20. * (top / 20.).powf(x);
    let x = |f: f32| grid.left() + grid.width() * (f.min(top) / 20.).ln() / (top / 20.).ln();
    let y = |db: f32| grid.center().y - grid.height() * db / 48.;
    for f in [50., 200., 1000., 5000., 15000.] {
        if f > top {
            break;
        }
        pen.vline(x(f), grid.y_range(), (1., pal.line));
        pen.text(
            pos2(x(f), r.bottom()),
            Align2::CENTER_BOTTOM,
            format!("{f}"),
            FontId::monospace(10.),
            pal.muted,
        );
    }
    for db in [-24., -12., 0., 12., 24.] {
        pen.hline(
            grid.x_range(),
            y(db),
            (1., if db == 0. { pal.muted } else { pal.line }),
        );
    }
    if let Insert::Peak { hz, db, q } = effect {
        if (s.clicked() || s.dragged() || s.drag_stopped())
            && let Some(pt) = s.interact_pointer_pos()
        {
            *hz = hz_at(((pt.x - grid.left()) / grid.width()).clamp(0., 1.)).clamp(20., top);
            *db = ((grid.center().y - pt.y) * 48. / grid.height()).clamp(-24., 24.);
        }
        pen.circle_filled(pos2(x(*hz), y(*db)), 5., pal.warning);
        s.on_hover_text(format!("{hz:.0} Hz  {db:+.1} dB  Q {q:.2}"));
    }
    let response = effect.response(rate).unwrap();
    let path = (0..=192)
        .map(|i| {
            let f = hz_at(i as f32 / 192.);
            pos2(x(f), y(response(f)))
        })
        .collect();
    pen.add(egui::Shape::line(path, (2., pal.accent)));
}

pub fn routes(ui: &mut Ui, list: &[Insert], graph: &mut amm_runtime::fx::Graph) {
    use crate::i18n::tr;
    let n = list.len();
    if n == 0 {
        return;
    }
    egui::CollapsingHeader::new(tr("노드 연결"))
        .id_salt("routing-graph")
        .show(ui, |ui| {
            let key = ui.id().with("output");
            let mut src = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(0).min(n);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} → …",
                    if src == 0 {
                        "IN".to_owned()
                    } else {
                        format!("FX {src}")
                    }
                ));
                if ui.button("IN → 1 → … → OUT").clicked() {
                    *graph = Default::default();
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("routing-lines")
                .max_height(244.)
                .show(ui, |ui| {
                    let (r, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), (n + 1) as f32 * 32.),
                        egui::Sense::hover(),
                    );
                    let pal = Palette::of(ui);
                    let y = |i: usize| r.top() + 16. + i as f32 * 32.;
                    let w = (r.width() * 0.34).min(195.);
                    let x1 = r.left() + w;
                    let x2 = r.right() - w;
                    let pen = ui.painter_at(r);
                    let name =
                        |i: usize| format!("{:02} {}", i + 1, crate::console_ui::label(list[i]));
                    for j in 0..=n {
                        let mask = graph.mask(j);
                        for i in 0..=j {
                            if mask & (1 << i) != 0 {
                                let mid = r.center().x;
                                pen.add(egui::epaint::CubicBezierShape::from_points_stroke(
                                    [
                                        pos2(x1, y(i)),
                                        pos2(mid, y(i)),
                                        pos2(mid, y(j)),
                                        pos2(x2, y(j)),
                                    ],
                                    false,
                                    egui::Color32::TRANSPARENT,
                                    (1.7, if src == i { pal.accent } else { pal.muted }),
                                ));
                            }
                        }
                    }
                    for i in 0..=n {
                        let a = egui::Rect::from_center_size(pos2(x1 - w / 2., y(i)), vec2(w, 26.));
                        let b = egui::Rect::from_center_size(pos2(x2 + w / 2., y(i)), vec2(w, 26.));
                        let title = if i == 0 { "IN".into() } else { name(i - 1) };
                        if ui
                            .put(a, egui::Button::selectable(src == i, &title).truncate())
                            .on_hover_text(title)
                            .clicked()
                        {
                            src = i;
                        }
                        let target = if i == n { "OUT".into() } else { name(i) };
                        let connected = graph.mask(i) & (1 << src) != 0;
                        ui.add_enabled_ui(src <= i && graph.mask(i) != 1 << src, |ui| {
                            if ui
                                .put(b, egui::Button::selectable(connected, &target).truncate())
                                .on_hover_text(target)
                                .clicked()
                            {
                                graph.toggle(n, src, i);
                            }
                        });
                    }
                });
            ui.data_mut(|d| d.insert_temp(key, src));
        });
}
