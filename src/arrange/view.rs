use super::*;
use crate::ui_theme::Palette;
use egui::{Align2, FontId, Rect, Sense, pos2, vec2};

const ROW: f32 = 64.;
const HEAD: f32 = 142.;
fn snap(beat: f64, step: f64) -> f64 {
    (beat / step).round().max(0.) * step
}
pub(super) fn lanes(app: &mut Studio, state: &mut State, ui: &mut Ui) {
    let pal = Palette::of(ui);
    let bar = app.rhythm.bar_beats();
    let time = SongTime::new(&app.p, 0);
    let z = state.zoom;
    let count = app.p.tracks.len();
    let end = app
        .p
        .playback_end()
        .max(app.tr.beat + state.bars as f64 * bar)
        .max(bar * 8.);
    let mut picked = None;
    let mut drop = None;
    let mut at = None;
    let mut track = None;
    let idle = app.idle();
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            let size = vec2(
                (HEAD + (end + bar) as f32 * z).max(ui.available_width()),
                ROW * count as f32 + 26.,
            );
            let (_, rect) = ui.allocate_space(size);
            let x = |b: f64| rect.left() + HEAD + b as f32 * z;
            let y = |i: usize| rect.top() + 26. + i as f32 * ROW;
            let beat = |xpos: f32| snap(((xpos - x(0.)) / z) as f64, state.snap);
            let lane = |ypos: f32| (((ypos - y(0)) / ROW) as usize).min(count - 1);
            let paint = ui.painter_at(rect);
            let head = rect.left() + viewport.left();
            let mut area = ui.clip_rect().intersect(rect);
            area.min.x = head + HEAD;
            let pen = paint.with_clip_rect(area);
            let label = |s: &str| egui::WidgetText::from(s.to_owned());
            let font = FontId::proportional(13.);
            let left = ((viewport.left() / z) as f64 / bar).floor() as usize;
            let right = ((viewport.right() / z) as f64 / bar).ceil() as usize;
            let stride = (36. / (z * bar as f32)).ceil().max(1.) as usize;
            for m in (left..=right).filter(|m| m % stride == 0) {
                let xx = x(m as f64 * bar);
                pen.vline(xx, rect.y_range(), (1., pal.line));
                pen.text(
                    pos2(xx + 4., rect.top() + 4.),
                    Align2::LEFT_TOP,
                    format!("{:02}", m + 1),
                    font.clone(),
                    pal.muted,
                );
            }
            let ruler = Rect::from_min_max(area.min, pos2(area.right(), y(0)));
            if let Some(pos) = ui
                .interact(ruler, ui.id().with("ruler"), Sense::click())
                .interact_pointer_pos()
            {
                at = Some(beat(pos.x));
            }
            let begin = lane(area.top());
            let last = lane(area.bottom());
            let mut blocks = Vec::new();
            for (g, group) in app.p.song_info.phrases.iter().enumerate() {
                for (k, s) in group.slots.iter().enumerate() {
                    if (begin..=last).contains(&s.track) {
                        blocks.push((Id::Phrase(g, k), *s, group.beats));
                    }
                }
            }
            for t in begin..=last {
                let row = Rect::from_min_size(pos2(head, y(t)), vec2(viewport.width(), ROW));
                let channel = &app.p.tracks[t];
                if app.track == t {
                    paint.rect_filled(row, 0., pal.selected.gamma_multiply(0.35));
                }
                paint.hline(row.x_range(), row.bottom(), (1., pal.line));
                let name = Rect::from_min_size(row.min, vec2(HEAD - 2., ROW - 2.));
                let resp = ui
                    .put(
                        name,
                        egui::Button::selectable(
                            t == app.track,
                            label(&format!("{:02} · {}", t + 1, channel.name)),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&channel.name);
                if resp.clicked() {
                    track = Some(t);
                }
                let resp = ui.interact(
                    row.intersect(area),
                    ui.id().with(("track", t)),
                    Sense::click(),
                );
                if resp.clicked()
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    at = Some(beat(pos.x));
                    track = Some(t);
                }
                for (i, n) in channel.notes.iter().enumerate() {
                    if n.at > (right + 1) as f64 * bar {
                        continue;
                    }
                    if let Some(q) = audio::patch(&app.p, t, n) {
                        let len = audio::length(&time, n.at, audio::duration(&app.p, q));
                        if x(n.at + len) > area.left() {
                            blocks.push((Id::Audio(t, i), Slot { track: t, at: n.at }, len));
                        }
                    } else if x(n.at + n.len) >= area.left() {
                        let yy = y(t) + 55. - (n.key % 48) as f32 * 0.67;
                        pen.line_segment(
                            [
                                pos2(x(n.at), yy),
                                pos2(x(n.at + n.len).max(x(n.at) + 1.), yy),
                            ],
                            (2., pal.muted),
                        );
                    }
                }
            }
            blocks.sort_by_key(|b| state.selected == Some(b.0));
            for (id, s, len) in blocks {
                let active = Some(id) == state.selected;
                let r = Rect::from_min_max(
                    pos2(x(s.at), y(s.track) + 3.),
                    pos2(x(s.at + len).max(x(s.at) + 4.), y(s.track) + ROW - 3.),
                );
                let visible = r.intersect(area);
                if !visible.is_positive() {
                    continue;
                }
                let (name, color) = match id {
                    Id::Phrase(g, _) => (&app.p.song_info.phrases[g].name, pal.accent),
                    Id::Audio(t, i) => {
                        let q = audio::patch(&app.p, t, &app.p.tracks[t].notes[i]).unwrap();
                        (&app.p.patches[q].name, pal.warning)
                    }
                };
                pen.rect_filled(
                    r,
                    4.,
                    color.gamma_multiply(if active { 0.32 } else { 0.16 }),
                );
                pen.rect_stroke(
                    r,
                    4.,
                    (if active { 2. } else { 1. }, color),
                    egui::StrokeKind::Inside,
                );
                let clip = pen.with_clip_rect(visible);
                clip.text(
                    visible.min + vec2(5., 3.),
                    Align2::LEFT_TOP,
                    name,
                    font.clone(),
                    pal.text,
                );
                if let Id::Audio(t, i) = id {
                    let q = audio::patch(&app.p, t, &app.p.tracks[t].notes[i]).unwrap();
                    waveform(&clip, &app.p, q, r, &time, s.at, color);
                }
                let resp = ui
                    .interact(visible, ui.id().with(("clip", id)), Sense::click_and_drag())
                    .on_hover_text(format!("{name} · {:.3} – {:.3}", s.at, s.at + len));
                if resp.clicked() {
                    picked = Some(id);
                }
                if idle && resp.drag_started() {
                    // 버튼을 놓은 프레임에는 egui의 total_drag_delta가 사라진다.
                    // 최초로 집은 클립 내부 위치를 기억해 놓는 위치에서도 그대로 보정한다.
                    state.drag = ui
                        .input(|i| i.pointer.press_origin())
                        .map(|p| (id, p.x - r.left()));
                }
                if idle
                    && (resp.dragged() || resp.drag_stopped())
                    && let Some((item, grab)) = state.drag
                    && item == id
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    let dest = Slot {
                        track: lane(pos.y),
                        at: beat(pos.x - grab),
                    };
                    let target =
                        Rect::from_min_size(pos2(x(dest.at), y(dest.track) + 3.), r.size());
                    pen.rect_stroke(target, 3., (2., pal.text), egui::StrokeKind::Inside);
                    if resp.drag_stopped() {
                        drop = Some((id, dest));
                        state.drag = None;
                    }
                }
            }
            pen.vline(x(app.tr.beat), rect.y_range(), (2., pal.warning));
        });
    if !idle {
        return;
    }
    if let Some(id) = picked {
        state.selected = Some(id);
        select(app, id);
    } else if let Some((id, dest)) = drop {
        state.selected = Some(id);
        state.run(
            app,
            if ui.input(|i| i.modifiers.command) {
                Op::Copy
            } else {
                Op::Move
            },
            dest,
        );
    } else {
        if let Some(t) = track {
            app.select_track(t);
        }
        if let Some(b) = at {
            app.tr.beat = b;
        }
    }
}

fn waveform(
    pen: &egui::Painter,
    p: &Project,
    id: usize,
    r: Rect,
    time: &SongTime,
    at: f64,
    color: egui::Color32,
) {
    let visible = pen.clip_rect().intersect(r);
    let q = &p.patches[id];
    let s = &p.samples[q.sample];
    let ch = s.channels as usize;
    let a = q.points[0];
    let len = q.points[3] - a;
    let c = q.clip.unwrap();
    let center = r.center().y + 7.;
    let seconds = time.seconds(at);
    let beats = audio::length(time, at, audio::duration(p, id));
    let index = |x: f32| {
        ((time.seconds(at + beats * f64::from(((x - r.left()) / r.width()).clamp(0., 1.)))
            - seconds)
            * s.rate as f64)
            .max(0.)
            .min(len as f64) as usize
    };
    let mut last = None;
    // 비용은 보이는 픽셀 수에만 비례한다. 긴 녹음을 매 프레임 전부 훑지 않는다.
    for x in (visible.left() as i32..=visible.right() as i32).step_by(2) {
        let x = x as f32;
        let lo = index(x).min(len - 1);
        let hi = index(x + 2.).max(lo + 1);
        let peak = s.pcm[(a + lo) * ch..(a + hi) * ch]
            .iter()
            .step_by(((hi - lo) * ch / 32).max(1))
            .fold(0f32, |v, x| v.max(x.abs()))
            .min(1.);
        let level = c.level(lo as f64, len);
        let dy = (peak * level * 17.).max(0.6);
        pen.vline(x, center - dy..=center + dy, (1., color));
        let pt = pos2(x, center - level * 17.);
        if let Some(prev) = last {
            pen.line_segment([prev, pt], (1., color));
        }
        last = Some(pt);
    }
}
