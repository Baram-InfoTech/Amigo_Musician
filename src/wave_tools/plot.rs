//! 표시에만 초 단위를 쓴다. 구간은 항상 [시작, 끝) PCM 프레임으로 유지한다.
use crate::{
    display_cache::Wave,
    project::{Patch, PlayMode, Sample},
    ui_theme::{CAPTION, Palette, WaveformColors},
};
use eframe::egui::*;
use std::ops::Range;

/// 미리보기와 편집기의 경계 이름을 통일한다. 짧은 루프에서는 선을 남기고
/// 실제 번역문 폭에 비해 좁은 구간의 글자만 숨긴다.
pub(crate) fn paint_marker_labels(
    draw: &Painter,
    r: Rect,
    x: [f32; 4],
    looping: bool,
    top: bool,
    color: Color32,
) {
    let labels = ["시작", "반복 시작", "반복 끝", "종료"];
    for (a, b, offset) in [(0, 3, 0.), (1, 2, CAPTION + 4.)] {
        if a == 1 && (!looping || r.height() < 66.) {
            continue;
        }
        let mut gap = r.left().max(x[a]);
        let right = r.right().min(x[b]);
        for i in [a, b] {
            if !r.x_range().contains(x[i]) {
                continue;
            }
            let text = draw.layout_no_wrap(
                crate::i18n::tr(labels[i]).to_owned(),
                FontId::proportional(CAPTION),
                color,
            );
            let size = text.size();
            let left = if i == a { x[i] } else { x[i] - size.x };
            if left < gap || left + size.x > right + 0.1 {
                continue;
            }
            let y = if top {
                r.top() + 2. + offset
            } else {
                r.bottom() - 3. - offset - size.y
            };
            draw.galley(pos2(left, y), text, color);
            gap = left + size.x + 4.;
        }
    }
}

pub(crate) fn paint_peaks(
    draw: &Painter,
    r: Rect,
    peaks: &[[f32; 2]],
    color: Color32,
    amplitude: f32,
) {
    let scale = r.height() * 0.43 * amplitude;
    let mut batch = crate::acceleration::Batch::new(draw, r);
    for (j, &[lo, hi]) in peaks.iter().enumerate() {
        let x = r.left() + j as f32;
        let top = r.center().y - hi * scale;
        let bottom = r.center().y - lo * scale + 1.;
        if let Some(b) = &mut batch {
            b.rect(
                Rect::from_min_max(pos2(x, top), pos2(x + 1., bottom)),
                0.,
                color,
            );
        } else {
            draw.vline(x, top..=bottom, Stroke::new(1., color));
        }
    }
    if let Some(b) = batch {
        draw.add(b.shape());
    }
}

#[derive(Clone)]
pub(super) struct Plot {
    pub range: Range<usize>,
    pub view: Range<usize>,
    pub frames: usize,
    pub amplitude: u8,
    anchor: usize,
    peaks: Wave,
    overview: Wave,
}

impl Plot {
    pub fn new(range: Range<usize>, frames: usize, cache: Wave) -> Self {
        Self {
            range,
            view: 0..frames,
            frames,
            amplitude: 1,
            anchor: 0,
            overview: cache.clone(),
            peaks: cache,
        }
    }
    pub fn source_changed(&self, s: &Sample) -> bool {
        !self.overview.matches(s)
    }
    pub fn after_edit(&mut self, frames: usize, range: Range<usize>) {
        let prev = self.frames;
        self.frames = frames;
        self.range = range;
        if self.view.len() == prev || self.range.len() == frames {
            self.view = 0..frames;
        } else if prev != frames {
            let len = self.view.len().max(self.range.len()).min(frames);
            self.set_window(
                self.range.start as f64 - (len - self.range.len()) as f64 / 2.,
                len,
            );
        }
    }
    fn set_window(&mut self, first: f64, len: usize) {
        let a = first.round().clamp(0., (self.frames - len) as f64) as usize;
        self.view = a..a + len;
    }
    pub fn zoom(&mut self, factor: f64, anchor: f64) {
        let old = self.view.len() as f64;
        let len = (old / factor)
            .round()
            .clamp(self.frames.min(8) as f64, self.frames as f64) as usize;
        self.set_window(self.view.start as f64 + (old - len as f64) * anchor, len);
    }
    pub fn fit(&mut self) {
        let len = self.range.len().max(8).min(self.frames);
        self.set_window(
            self.range.start as f64 - (len - self.range.len()) as f64 / 2.,
            len,
        );
    }
    fn fraction(r: Rect, x: f32) -> f64 {
        f64::from(((x - r.left()) / r.width()).clamp(0., 1.))
    }
    fn frame(&self, r: Rect, x: f32) -> usize {
        self.view.start + (Self::fraction(r, x) * self.view.len() as f64).round() as usize
    }
    fn x(&self, r: Rect, frame: usize) -> f32 {
        r.left()
            + ((frame as f64 - self.view.start as f64) / self.view.len() as f64) as f32 * r.width()
    }
    fn overview(&mut self, ui: &mut Ui, s: &Sample, c: &WaveformColors) {
        let (r, response) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                if ui.available_height() < 130. {
                    18.
                } else if ui.available_height() < 240. {
                    24.
                } else {
                    36.
                },
            ),
            Sense::click_and_drag(),
        );
        let draw = ui.painter_at(r);
        draw.rect_filled(r, 4., c.background);
        if (response.clicked() || response.dragged())
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.set_window(
                Self::fraction(r, pos.x) * self.frames as f64 - self.view.len() as f64 / 2.,
                self.view.len(),
            );
        }
        response
            .on_hover_cursor(CursorIcon::Grab)
            .on_hover_text(crate::i18n::tr(
                "전체 파형 · 클릭하거나 드래그해서 확대 위치를 옮깁니다.",
            ));
        let peaks = self
            .overview
            .columns(ui.ctx(), s, 0, self.frames, r.width() as usize);
        // 전체 보기와 확대 보기는 마지막 표시 열만 따로 두고, 큰 음원의 극값 계산은 공유한다.
        if !self.peaks.matches(s) {
            self.peaks = self.overview.clone();
        }
        paint_peaks(&draw, r, &peaks, c.trace.gamma_multiply(0.62), 1.);
        let x = |f: usize| r.left() + r.width() * (f as f64 / self.frames as f64) as f32;
        let window = Rect::from_x_y_ranges(x(self.view.start)..=x(self.view.end), r.y_range());
        draw.rect_filled(window, 3., c.playhead.linear_multiply(0.12));
        draw.rect_stroke(window, 3., Stroke::new(1., c.playhead), StrokeKind::Inside);
        draw.hline(
            x(self.range.start)..=x(self.range.end),
            r.bottom() - 2.,
            (3., c.marker),
        );
    }
    fn interact(&mut self, ui: &Ui, r: Rect, response: Response) {
        let pointer = ui.input(|i| i.pointer.hover_pos());
        if response.hovered()
            && let Some(p) = pointer
        {
            // 확대 중에만 이 패널의 세로 스크롤을 소비한다. 원래 배율에서는 도구까지 스크롤할 수 있다.
            let (factor, scroll) = ui.input_mut(|i| {
                let delta = if self.view.len() < self.frames && !i.modifiers.command {
                    std::mem::take(&mut i.smooth_scroll_delta)
                } else {
                    Vec2::ZERO
                };
                (i.zoom_delta(), delta)
            });
            if factor != 1. {
                self.zoom(factor as f64, Self::fraction(r, p.x));
            } else if scroll != Vec2::ZERO {
                self.set_window(
                    self.view.start as f64
                        - f64::from((scroll.x + scroll.y) / r.width()) * self.view.len() as f64,
                    self.view.len(),
                );
            }
        }
        let near = |f: usize| self.view.contains(&f) || f == self.view.end;
        let edge = |x: f32| {
            [self.range.start, self.range.end]
                .into_iter()
                .filter(|&f| near(f) && (x - self.x(r, f)).abs() <= 7.)
                .min_by(|a, b| {
                    (x - self.x(r, *a))
                        .abs()
                        .total_cmp(&(x - self.x(r, *b)).abs())
                })
        };
        let cursor = if pointer.is_some_and(|p| edge(p.x).is_some()) && !self.range.is_empty() {
            CursorIcon::ResizeHorizontal
        } else {
            CursorIcon::Text
        };
        let response = response.on_hover_cursor(cursor);
        if response.double_clicked() {
            self.range = 0..self.frames;
            return;
        }
        if let Some(pos) = response.interact_pointer_pos() {
            if response.drag_started() || response.clicked() {
                let x = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos).x;
                let at = self.frame(r, x);
                self.anchor = if ui.input(|i| i.modifiers.shift) {
                    if at.abs_diff(self.range.start) < at.abs_diff(self.range.end) {
                        self.range.end
                    } else {
                        self.range.start
                    }
                } else if response.drag_started()
                    && let Some(f) = edge(x)
                {
                    if f == self.range.start {
                        self.range.end
                    } else {
                        self.range.start
                    }
                } else {
                    at
                };
            }
            if response.dragged() || response.clicked() || response.drag_stopped() {
                let to = self.frame(r, pos.x);
                self.range = self.anchor.min(to)..self.anchor.max(to);
            }
        }
    }
    pub fn show(&mut self, ui: &mut Ui, s: &Sample, patch: &Patch, cursor: Option<usize>) {
        let c = WaveformColors::of(ui);
        let palette = Palette::of(ui);
        self.overview(ui, s, &c);
        let (outer, response) = ui.allocate_exact_size(
            ui.available_size().max(vec2(85., 76.)),
            Sense::click_and_drag(),
        );
        let r = Rect::from_min_max(outer.min + vec2(42., 29.), outer.max - vec2(6., 8.));
        self.interact(ui, r, response);
        let draw = ui.painter_at(outer);
        draw.rect_filled(outer, 5., c.background);
        let plot = ui.painter_at(r);
        let x = |frame| self.x(r, frame);
        let amplitude = f32::from(self.amplitude);
        let band = |a, b| {
            Rect::from_x_y_ranges(
                x(a).clamp(r.left(), r.right())..=x(b).clamp(r.left(), r.right()),
                r.y_range(),
            )
        };
        if patch.mode == PlayMode::Loop {
            plot.rect_filled(band(patch.points[1], patch.points[2]), 0., c.loop_fill);
        }
        if !self.range.is_empty() {
            plot.rect_filled(
                band(self.range.start, self.range.end),
                0.,
                c.playhead.linear_multiply(0.13),
            );
        }
        let font = FontId::monospace(CAPTION);
        for level in [-1., -0.5, 0., 0.5, 1.] {
            if r.height() < 130. && level != 0. && level != 1. && level != -1. {
                continue;
            }
            let y = r.center().y - level * r.height() * 0.43;
            plot.hline(
                r.x_range(),
                y,
                (1., if level == 0. { palette.muted } else { c.grid }),
            );
            draw.text(
                pos2(r.left() - 6., y),
                Align2::RIGHT_CENTER,
                if self.amplitude == 1 {
                    format!("{level:.1}")
                } else {
                    format!("{:.2}", level / amplitude)
                },
                font.clone(),
                palette.muted,
            );
        }
        // 확대 배율에 맞춰 눈금은 1, 2, 5 단위로 변한다. 프레임까지 확대하면 샘플 번호를 표시한다.
        let fine = self.view.len() as f32 <= r.width();
        let unit = if fine { 1. } else { s.rate as f64 };
        let ideal = self.view.len() as f64 / unit * 98. / r.width() as f64;
        let base = 10f64.powf(ideal.log10().floor());
        let tick = [1., 2., 5., 10.]
            .into_iter()
            .map(|v| v * base)
            .find(|&t| t >= ideal)
            .unwrap_or(ideal)
            .max(1. / unit);
        let first = (self.view.start as f64 / unit / tick).ceil();
        for i in 0..=(r.width() / 80.) as usize + 1 {
            let t = (first + i as f64) * tick;
            let xx = x((t * unit).round() as usize);
            if xx > r.right() {
                break;
            }
            plot.vline(xx, r.y_range(), (1., c.grid));
            if xx < r.right() - 54. {
                let label = if fine {
                    format!("{t:.0} f")
                } else if tick < 0.01 {
                    format!("{:.2} ms", t * 1000.)
                } else {
                    format!("{t:.3} s")
                };
                draw.text(
                    pos2(xx + 3., outer.top() + 7.),
                    Align2::LEFT_TOP,
                    label,
                    font.clone(),
                    palette.muted,
                );
            }
        }
        if fine && s.channels == 1 {
            let mut line = Vec::with_capacity(self.view.len());
            for i in self.view.clone() {
                let point = pos2(
                    x(i),
                    r.center().y - s.pcm[i] * r.height() * 0.43 * amplitude,
                );
                if r.width() >= self.view.len() as f32 * 6. {
                    plot.circle_filled(point, 2.7, c.trace);
                }
                line.push(point);
            }
            plot.add(Shape::line(line, (1.5, c.trace)));
        } else {
            let peaks = self.peaks.columns(
                ui.ctx(),
                s,
                self.view.start,
                self.view.len(),
                r.width() as usize,
            );
            paint_peaks(&plot, r, &peaks, c.trace, amplitude);
        }
        let x = |frame| self.x(r, frame);
        for (i, &marker) in patch.points.iter().enumerate() {
            if (i == 0 || i == 3 || patch.mode == PlayMode::Loop)
                && (self.view.start..=self.view.end).contains(&marker)
            {
                let xx = x(marker);
                draw.vline(xx, r.y_range(), (1., c.marker));
            }
        }
        paint_marker_labels(
            &draw,
            r,
            patch.points.map(x),
            patch.mode == PlayMode::Loop,
            false,
            c.marker,
        );
        for frame in [self.range.start, self.range.end] {
            if (self.view.start..=self.view.end).contains(&frame) {
                draw.vline(x(frame), r.y_range(), (1.5, c.playhead));
                draw.circle_filled(pos2(x(frame), r.top()), 4.5, c.playhead);
            }
        }
        if let Some(frame) = cursor.filter(|f| self.view.contains(f)) {
            plot.vline(x(frame), r.y_range(), (2., palette.text));
        } else if let Some(pos) = ui.ctx().pointer_hover_pos().filter(|p| r.contains(*p)) {
            let frame = self.frame(r, pos.x);
            plot.vline(pos.x, r.y_range(), (1., palette.muted));
            if r.height() < 58. {
                return;
            }
            let label = format!("{:.4} s  ·  {} f", frame as f64 / s.rate as f64, frame);
            let to_left = pos.x > r.center().x;
            let origin = pos2(pos.x + if to_left { -7. } else { 7. }, r.top() + 8.);
            plot.text(
                origin,
                if to_left {
                    Align2::RIGHT_TOP
                } else {
                    Align2::LEFT_TOP
                },
                label,
                font,
                palette.text,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_labels_fit_and_do_not_overlap() {
        let ctx = Context::default();
        ctx.set_fonts(crate::fonts::definitions());
        let r = Rect::from_min_size(pos2(10., 10.), vec2(640., 100.));
        for top in [true, false] {
            for width in [4., 420.] {
                let mut output = ctx.run_ui(Default::default(), |ui| {
                    paint_marker_labels(
                        ui.painter(),
                        r,
                        [10., 110., 110. + width, 650.],
                        true,
                        top,
                        Color32::WHITE,
                    );
                });
                output.textures_delta.clear();
                let mut boxes: Vec<Rect> = Vec::new();
                for shape in output.shapes {
                    if let Shape::Text(t) = shape.shape {
                        let bounds = Rect::from_min_size(t.pos, t.galley.size());
                        assert!(r.contains_rect(bounds));
                        assert!(boxes.iter().all(|other| !other.intersects(bounds)));
                        boxes.push(bounds);
                    }
                }
                assert_eq!(boxes.len(), if width < 10. { 2 } else { 4 });
            }
        }
    }

    #[test]
    fn ctrl_wheel_keeps_frame_under_pointer_and_plain_wheel_pans() {
        let ctx = Context::default();
        let mut plot = Plot::new(100..800, 1000, Wave::default());
        let mut bounds = Rect::NOTHING;
        let mut tick = |events: Vec<Event>, plot: &mut Plot| {
            let mut frame = ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let (r, response) =
                        ui.allocate_exact_size(vec2(400., 200.), Sense::click_and_drag());
                    bounds = r;
                    plot.interact(ui, r, response);
                },
            );
            frame.textures_delta.clear();
            bounds
        };
        let r = tick(vec![], &mut plot);
        let pointer = r.min + vec2(100., 60.);
        let wheel = |modifiers| {
            vec![
                Event::PointerMoved(pointer),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., 80.),
                    phase: TouchPhase::Move,
                    modifiers,
                },
            ]
        };
        tick(wheel(Modifiers::CTRL | Modifiers::COMMAND), &mut plot);
        for _ in 0..30 {
            tick(vec![], &mut plot);
        }
        assert!(plot.view.len() < 1000);
        assert!(plot.frame(r, pointer.x).abs_diff(250) <= 2);
        let previous = plot.view.clone();
        tick(wheel(Modifiers::NONE), &mut plot);
        assert!(plot.view.start < previous.start);
        assert_eq!(plot.range, 100..800);
    }
    #[test]
    fn zoom_clamps_at_edges_and_tiny_samples() {
        for frames in [1, 4, 7, 8, 9, 137, 44100] {
            let mut p = Plot::new(frames..frames, frames, Wave::default());
            p.fit();
            assert_eq!(p.view.end, frames);
            assert_eq!(p.view.len(), frames.min(8));
            p.zoom(0.00001, 0.);
            assert_eq!(p.view, 0..frames);
        }
    }
}
