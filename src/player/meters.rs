use super::analyzer::{BANDS, SpectrumDisplay, TRACE};
use crate::ui_theme::WaveformColors;
use eframe::egui::*;

fn panel(ui: &mut Ui, height: f32, hint: &str) -> (Painter, Rect, WaveformColors) {
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    response.on_hover_text(hint);
    let p = ui.painter_at(outer);
    let colors = WaveformColors::of(ui);
    p.rect_filled(outer, 6., colors.background);
    p.rect_stroke(
        outer,
        6.,
        Stroke::new(1., colors.grid.gamma_multiply(0.5)),
        StrokeKind::Inside,
    );
    let r = outer.shrink(6.);
    let grid = Stroke::new(0.7, colors.grid.gamma_multiply(0.58));
    for i in 1..4 {
        p.hline(r.x_range(), lerp(r.y_range(), i as f32 / 4.), grid);
    }
    for i in 1..8 {
        p.vline(lerp(r.x_range(), i as f32 / 8.), r.y_range(), grid);
    }
    (p, r, colors)
}

fn strip(mesh: &mut Mesh, x: f32, y: f32, base: f32, top: Color32, bottom: Color32, connect: bool) {
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(pos2(x, y), top);
    mesh.colored_vertex(pos2(x, base), bottom);
    if connect {
        mesh.add_triangle(i - 2, i - 1, i);
        mesh.add_triangle(i, i - 1, i + 1);
    }
}

pub(super) fn waveform(ui: &mut Ui, h: f32, signal: &[f32; TRACE]) {
    let (p, r, colors) = panel(ui, h, "출력 파형 · 현재 오디오 신호");
    let middle = r.center().y;
    p.hline(
        r.x_range(),
        middle,
        Stroke::new(1., colors.trace.gamma_multiply(0.3)),
    );
    if let Some(mut batch) = crate::acceleration::Batch::new(&p, r) {
        let y = |v: f32| r.height() * (0.5 - 0.48 * v);
        let x = |i: usize| lerp(r.x_range(), i as f32 / (TRACE - 1) as f32);
        for (i, pair) in signal.windows(2).enumerate() {
            let strip = Rect::from_x_y_ranges(x(i)..=x(i + 1), r.y_range());
            batch.add(
                strip,
                colors.trace,
                colors.trace,
                [-1., y(pair[0]), y(pair[1]), r.height() * 0.5],
            );
        }
        p.add(batch.shape());
        return;
    }
    let mut area = Mesh::default();
    let mut trace = Vec::with_capacity(signal.len());
    for (i, &sample) in signal.iter().enumerate() {
        let x = lerp(r.x_range(), i as f32 / (TRACE - 1) as f32);
        let y = middle - sample * r.height() * 0.48;
        strip(
            &mut area,
            x,
            y,
            middle,
            colors.trace.gamma_multiply(0.41),
            colors.trace.gamma_multiply(0.05),
            i > 0,
        );
        trace.push(pos2(x, y));
    }
    p.add(area);
    p.add(Shape::line(
        trace.clone(),
        Stroke::new(4., colors.trace.gamma_multiply(0.16)),
    ));
    p.add(Shape::line(trace, Stroke::new(1.35, colors.trace)));
}

pub(super) fn spectrum(ui: &mut Ui, h: f32, display: &SpectrumDisplay) {
    let dark = ui.visuals().dark_mode;
    let (p, r, colors) = panel(
        ui,
        h,
        "주파수 스펙트럼 · 왼쪽 저음 / 오른쪽 고음 · 상단선은 최근 피크",
    );
    let (low, high) = if dark {
        (
            Color32::from_rgb(75, 213, 194),
            Color32::from_rgb(188, 147, 249),
        )
    } else {
        (
            Color32::from_rgb(23, 124, 116),
            Color32::from_rgb(110, 68, 166),
        )
    };
    let step = r.width() / BANDS as f32;
    let mut gpu = crate::acceleration::Batch::new(&p, r);
    let mut bars = Mesh::default();
    for i in 0..BANDS {
        let ink = low.lerp_to_gamma(high, i as f32 / (BANDS - 1) as f32);
        let left = r.left() + (i as f32 + 0.10) * step;
        let right = left + step * 0.80;
        let y = r.bottom() - display.levels[i] * r.height();
        if let Some(batch) = &mut gpu {
            let rect = Rect::from_x_y_ranges(left..=right, y..=r.bottom());
            batch.add(rect, ink, ink.gamma_multiply(0.30), [0.; 4]);
        } else {
            strip(
                &mut bars,
                left,
                y,
                r.bottom(),
                ink,
                ink.gamma_multiply(0.30),
                false,
            );
            strip(
                &mut bars,
                right,
                y,
                r.bottom(),
                ink,
                ink.gamma_multiply(0.30),
                true,
            );
        }
        if display.peaks[i] > 0.015 {
            let cap = r.bottom() - display.peaks[i] * r.height();
            let color = ink.lerp_to_gamma(colors.trace, 0.34);
            if let Some(batch) = &mut gpu {
                batch.rect(
                    Rect::from_x_y_ranges(left..=right, cap - 0.675..=cap + 0.675),
                    0.,
                    color,
                );
            } else {
                p.hline(left..=right, cap, Stroke::new(1.35, color));
            }
        }
    }
    p.add(gpu.map_or_else(|| bars.into(), |batch| batch.shape()));
}
