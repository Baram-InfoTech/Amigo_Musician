//! Editors operate on the selected instrument; each docked view has its own region selection.
use crate::formula_input::Number;
use crate::{
    app::{Status, Studio},
    layout::View,
    project::*,
};
use eframe::egui::{self, Color32, ComboBox, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use std::path::PathBuf;

fn selection(view: &View) -> egui::Id {
    egui::Id::new(("sample-region", view.id))
}
pub fn selected(ui: &Ui, view: &View, root: usize) -> Option<usize> {
    ui.data(|d| d.get_temp::<(usize, usize)>(selection(view)))
        .filter(|v| v.0 == root)
        .map(|v| v.1)
}
// Apply once per voice transition so a manual selection still works after auditioning.
pub fn follow(ui: &Ui, view: &View, root: usize, note: crate::app::AuditionNote) {
    let id = selection(view);
    let marker = id.with("audition");
    ui.data_mut(|data| {
        if data.get_temp::<u64>(marker) != Some(note.voice) {
            data.insert_temp(marker, note.voice);
            if let Some(index) = note.region {
                data.insert_temp(id, (root, index));
            } else {
                data.remove::<(usize, usize)>(id);
            }
        }
    });
}
fn filename(name: &str) -> (Option<u8>, [f32; 2], u16) {
    let mut key = None;
    let mut strength = [0., 1.];
    let mut sequence = 1;
    for part in name.split(['_', ' ', '-']) {
        if let Some(k) =
            crate::sfz::note(part).filter(|_| part.chars().next().is_some_and(char::is_alphabetic))
        {
            key = Some(k);
        }
        match part.to_ascii_lowercase().as_str() {
            "p" | "pp" => strength = [0., 0.39999998],
            "mf" | "mp" => strength = [0.4, 0.74999994],
            "f" | "ff" => strength = [0.75, 1.],
            other => {
                if let Some(n) = other.strip_prefix("rr").and_then(|s| s.parse::<u16>().ok()) {
                    sequence = n.max(1);
                }
            }
        }
    }
    (key, strength, sequence)
}
type Addition = (String, u8, [f32; 2], u16, Sample);
fn read_files(root_key: u8, paths: Vec<PathBuf>) -> anyhow::Result<Vec<Addition>> {
    let mut additions = Vec::new();
    for path in amm_runtime::progress::items(paths.into_iter()) {
        let sample = crate::sample_import::read(&path)?;
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let (key, velocity, rr) = filename(&name);
        additions.push((name, key.unwrap_or(root_key), velocity, rr, sample));
    }
    Ok(additions)
}
fn add_files(project: &mut Project, root: usize, technique: u8, additions: Vec<Addition>) {
    let keys: std::collections::BTreeSet<u8> = additions.iter().map(|a| a.1).collect();
    let family = project.patches[root].family;
    let mut rounds = std::collections::HashMap::new();
    for (_, key, strength, position, _) in &additions {
        let maximum = rounds
            .entry((*key, strength.map(f32::to_bits)))
            .or_insert(1u16);
        *maximum = (*maximum).max(*position);
    }
    for (name, key, strength, position, sample) in additions {
        let id = project.add_sample(&name, sample, key, family);
        project.patches[id].auxiliary = true;
        let mut region = Region::new(id);
        region.strength = strength;
        region.technique = technique;
        region.sequence = [position, rounds[&(key, strength.map(f32::to_bits))]];
        let midpoint = |a: u8, b: u8| ((u16::from(a) + u16::from(b)) / 2) as u8;
        region.keys = [
            keys.range(..key)
                .next_back()
                .map_or(0, |k| midpoint(*k, key) + 1),
            keys.range((std::ops::Bound::Excluded(key), std::ops::Bound::Unbounded))
                .next()
                .map_or(127, |k| midpoint(key, *k)),
        ];
        project.patches[root].regions.push(region);
    }
}
pub fn import_samples(
    app: &mut Studio,
    root: usize,
    paths: Vec<PathBuf>,
    view: Option<(egui::Context, egui::Id)>,
) {
    let patch = &app.p.patches[root];
    let key = patch.root;
    let tech = patch.technique(app.tr.performance.technique(app.track));
    let first = patch.regions.len();
    app.read_file(
        format!("음원 {}개 읽는 중", paths.len()),
        move || read_files(key, paths),
        move |app, result| match result {
            Ok(additions) => {
                let count = additions.len();
                add_files(&mut app.p, root, tech, additions);
                if let Some((ctx, id)) = view {
                    ctx.data_mut(|d| d.insert_temp(id, (root, first)));
                }
                app.history.mark_assets("샘플 맵 편집");
                app.dirty = true;
                app.status = Status::Message(format!(
                    "{}에 음원 {count}개 추가",
                    app.p.patches[root].name
                ));
            }
            Err(e) => app.status = Status::Error(format!("{e:#}")),
        },
    );
}
pub fn show(app: &mut Studio, ui: &mut Ui, view: &View, root: usize) {
    let enabled = app.idle() && !app.layout_edit;
    let tech = app.p.patches[root].technique(app.tr.performance.technique(app.track));
    let mut sel = selected(ui, view, root);
    let id = selection(view);
    let mut files = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                enabled,
                egui::Button::new(crate::i18n::tr("음원 여러 개 추가…")),
            )
            .clicked()
        {
            files = app.sample_dialog().pick_files();
        }
        let names = &mut app.p.patches[root].techniques;
        let mut next = usize::from(tech).min(names.len().saturating_sub(1));
        let previous = next;
        ComboBox::from_id_salt("technique")
            .selected_text(names.get(next).map_or("기본", String::as_str))
            .show_ui(ui, |ui| {
                if names.is_empty() {
                    ui.selectable_value(&mut next, 0, crate::i18n::tr("기본"));
                }
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut next, i, n);
                }
            });
        if next != previous {
            app.tr.controller(
                app.track,
                MixParameter::Technique,
                next as f32,
                &app.audio.tx,
            );
        }
        if ui
            .add_enabled(
                enabled && names.len() < 101,
                egui::Button::new(crate::i18n::tr("+ 주법")),
            )
            .clicked()
        {
            if names.is_empty() {
                names.push("기본".into());
            }
            names.push(format!("주법 {}", names.len()));
            next = names.len() - 1;
            app.tr.controller(
                app.track,
                MixParameter::Technique,
                next as f32,
                &app.audio.tx,
            );
            app.history.mark_assets("샘플 맵 편집");
            app.dirty = true;
        }
        if let Some(name) = names.get_mut(next)
            && ui
                .add_enabled(enabled, egui::TextEdit::singleline(name).desired_width(90.))
                .changed()
        {
            app.history.mark_assets("샘플 맵 편집");
            app.dirty = true;
        }
    });
    let tech = app.p.patches[root].technique(app.tr.performance.technique(app.track));
    if enabled {
        let switches = &mut app.p.patches[root].switches;
        let current = switches.iter().find(|(_, v)| **v == tech).map(|(k, _)| *k);
        let mut assign = current.is_some();
        let mut key =
            current.unwrap_or_else(|| (0..=127).find(|n| !switches.contains_key(n)).unwrap_or(0));
        ui.horizontal_wrapped(|ui| {
            let toggled = ui
                .checkbox(&mut assign, crate::i18n::tr("주법 전환 건반"))
                .changed();
            let changed = assign
                && ui
                    .add(Number::new(&mut key).id_salt((root, tech)).range(0..=127))
                    .changed();
            if assign {
                ui.label(note_name(key));
            }
            if toggled || changed {
                if let Some(old) = current {
                    switches.remove(&old);
                }
                if assign {
                    switches.insert(key, tech);
                }
                app.history.mark_assets("샘플 맵 편집");
                app.dirty = true;
            }
        });
    }
    let drag_id = id.with(("drag", root));
    type Drag = (usize, [u8; 2], [f32; 2], i8, i8, egui::Pos2);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 80.), Sense::click_and_drag());
    let origin = ui.input(|i| i.pointer.press_origin());
    let mut drag_start = None;
    let paint = ui.painter_at(rect);
    paint.rect_filled(rect, 3., ui.visuals().extreme_bg_color);
    for n in (0..128).step_by(12) {
        let x = rect.left() + rect.width() * n as f32 / 128.;
        paint.vline(
            x,
            rect.y_range(),
            Stroke::new(1., ui.visuals().weak_text_color()),
        );
    }
    let regions = &app.p.patches[root].regions;
    let mut choices = Vec::new();
    for (i, r) in regions
        .iter()
        .enumerate()
        .filter(|(_, r)| r.technique == tech)
    {
        let area = Rect::from_min_max(
            pos2(
                rect.left() + rect.width() * f32::from(r.keys[0]) / 128.,
                rect.bottom() - rect.height() * r.strength[1],
            ),
            pos2(
                rect.left() + rect.width() * (f32::from(r.keys[1]) + 1.) / 128.,
                rect.bottom() - rect.height() * r.strength[0],
            ),
        );
        let active = app.tr.performance.last_instrument == Some(root)
            && app.tr.performance.last_regions.contains(&i)
            && app.has_active_key();
        let color = if active {
            Color32::GOLD
        } else {
            ui.visuals().selection.stroke.color
        };
        paint.rect_filled(
            area,
            2.,
            color.gamma_multiply(if sel == Some(i) { 0.42 } else { 0.20 }),
        );
        paint.rect_stroke(area, 2., Stroke::new(1., color), StrokeKind::Inside);
        if enabled
            && response.drag_started()
            && let Some(p) = origin.filter(|p| area.contains(*p))
            && (drag_start.is_none() || sel == Some(i))
        {
            let edge = |v: f32, min: f32, max: f32| {
                if v - min < 4. {
                    -1
                } else if max - v < 4. {
                    1
                } else {
                    0
                }
            };
            drag_start = Some((
                i,
                r.keys,
                r.strength,
                edge(p.x, area.left(), area.right()),
                -edge(p.y, area.top(), area.bottom()),
                p,
            ));
        }
        if response
            .interact_pointer_pos()
            .is_some_and(|p| area.contains(p))
        {
            choices.push(i);
        }
    }
    if !regions.is_empty() {
        for k in (12..120).step_by(if rect.width() < 400. { 24 } else { 12 }) {
            let x = rect.left() + rect.width() * f32::from(k) / 128.;
            paint.text(
                pos2(x + 2., rect.bottom() - 1.),
                egui::Align2::LEFT_BOTTOM,
                note_name(k),
                egui::FontId::monospace(10.),
                ui.visuals().text_color(),
            );
        }
    }
    if regions.is_empty() {
        paint.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "음원을 놓으세요 · 가로 음높이 / 세로 강도",
            egui::FontId::proportional(13.),
            ui.visuals().text_color(),
        );
    }
    if response.clicked() && !choices.is_empty() {
        sel = Some(
            choices[(choices
                .iter()
                .position(|v| Some(*v) == sel)
                .map_or(0, |n| n + 1))
                % choices.len()],
        );
    }
    if app.can_import()
        && response.contains_pointer()
        && !app.dropped.is_empty()
        && app.dropped.iter().all(|p| {
            matches!(
                crate::file_types::musician(p),
                Some(crate::file_types::Import::Sample) | None
            )
        })
    {
        files = Some(std::mem::take(&mut app.dropped));
    }
    if let Some(drag) = drag_start {
        sel = Some(drag.0);
        ui.data_mut(|d| d.insert_temp::<Drag>(drag_id, drag));
    }
    if enabled
        && (response.dragged() || response.drag_stopped())
        && let Some((i, keys, strength, xedge, yedge, origin)) =
            ui.data(|d| d.get_temp::<Drag>(drag_id))
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(r) = app.p.patches[root].regions.get_mut(i)
    {
        let delta = pos - origin;
        let dx = (delta.x / rect.width() * 128.).round() as i16;
        let [lo, hi] = keys.map(i16::from);
        let dy = -delta.y / rect.height();
        let [a, b] = strength;
        r.keys = match xedge {
            -1 => [(lo + dx).clamp(0, hi), hi],
            1 => [lo, (hi + dx).clamp(lo, 127)],
            _ => {
                let d = dx.clamp(-lo, 127 - hi);
                [lo + d, hi + d]
            }
        }
        .map(|v| v as u8);
        r.strength = match yedge {
            -1 => [(a + dy).clamp(0., b), b],
            1 => [a, (b + dy).clamp(a, 1.)],
            _ => {
                let d = dy.clamp(-a, 1. - b);
                [(a + d).max(0.), (b + d).min(1.)]
            }
        };
        if r.keys != keys || r.strength != strength {
            app.history.mark_assets("샘플 맵 편집");
            app.dirty = true;
        }
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<Drag>(drag_id));
    }
    if let Some(paths) = files {
        import_samples(app, root, paths, Some((ui.ctx().clone(), id)));
    }
    let names: Vec<_> = app.p.patches[root]
        .regions
        .iter()
        .map(|r| app.p.patches[r.target].name.clone())
        .collect();
    if !names.is_empty() {
        ComboBox::from_id_salt("region")
            .selected_text(
                sel.and_then(|i| names.get(i))
                    .map_or("영역 선택", String::as_str),
            )
            .show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut sel, Some(i), format!("{} · {n}", i + 1));
                }
            });
    }
    if let Some(i) = sel.filter(|i| *i < names.len()) {
        let techniques = app.p.patches[root].techniques.clone();
        let r = &mut app.p.patches[root].regions[i];
        let previous = r.clone();
        let mut remove = false;
        ui.scope_builder(
            egui::UiBuilder::new().id_salt(("sample-region", root, i)),
            |ui| {
                if !enabled {
                    ui.disable();
                }
                ui.horizontal_wrapped(|ui| {
                    if !techniques.is_empty() {
                        ComboBox::from_id_salt("region_technique")
                            .selected_text(format!(
                                "배정 · {}",
                                techniques
                                    .get(usize::from(r.technique))
                                    .map_or("기본", String::as_str)
                            ))
                            .show_ui(ui, |ui| {
                                for (index, name) in techniques.iter().enumerate() {
                                    ui.selectable_value(&mut r.technique, index as u8, name);
                                }
                            });
                    }
                    let [low, high] = &mut r.keys;
                    ui.label(crate::i18n::tr("음역"));
                    ui.add(Number::new(low).range(0..=*high));
                    ui.add(Number::new(high).range(*low..=127));
                    let [low, high] = &mut r.strength;
                    ui.label(crate::i18n::tr("강도"));
                    ui.add(Number::new(low).range(0.0..=*high).speed(0.005));
                    ui.add(Number::new(high).range(*low..=1.0).speed(0.005));
                    ui.label(crate::i18n::tr("반복 개수 / 순번"));
                    let [pos, len] = &mut r.sequence;
                    ui.add(Number::new(len).range(1..=128));
                    *pos = (*pos).min(*len);
                    ui.add(Number::new(pos).range(1..=*len));
                    ui.label(crate::i18n::tr("마이크 음량"));
                    ui.add(Number::new(&mut r.gain).range(0.0..=4.0).speed(0.01));
                    ComboBox::from_id_salt("trigger")
                        .selected_text(r.trigger.label())
                        .show_ui(ui, |ui| {
                            for t in [
                                Trigger::Attack,
                                Trigger::First,
                                Trigger::Legato,
                                Trigger::Release,
                            ] {
                                ui.selectable_value(&mut r.trigger, t, t.label());
                            }
                        });
                    if r.trigger == Trigger::Legato {
                        let mut fixed = r.interval.is_some();
                        if ui
                            .checkbox(&mut fixed, crate::i18n::tr("전환 음정"))
                            .changed()
                        {
                            r.interval = fixed.then_some(0)
                        }
                        if let Some(d) = &mut r.interval {
                            ui.add(Number::new(d).range(-127..=127));
                        }
                    }
                    let mut dynamic = r.dynamic.is_some();
                    if ui
                        .checkbox(&mut dynamic, crate::i18n::tr("강약 교차"))
                        .changed()
                    {
                        r.dynamic = dynamic.then_some([0., 1., 1.]);
                    }
                    if let Some([a, b, c]) = &mut r.dynamic {
                        ui.label(crate::i18n::tr("시작·최대·끝"));
                        ui.add(Number::new(a).range(0.0..=*b).speed(0.01));
                        ui.add(Number::new(b).range(*a..=*c).speed(0.01));
                        ui.add(Number::new(c).range(*b..=1.0).speed(0.01));
                    }
                    remove = ui.button(crate::i18n::tr("영역 제외")).clicked();
                });
            },
        );
        if *r != previous {
            app.history.mark_assets("샘플 맵 편집");
            app.dirty = true;
        }
        if remove {
            app.history.mark_assets("샘플 맵 편집");
            app.dirty = true;
            app.p.patches[root].regions.remove(i);
            sel = None;
        }
    }
    ui.data_mut(|d| {
        if let Some(i) = sel {
            d.insert_temp(id, (root, i));
        } else {
            d.remove::<(usize, usize)>(id);
        }
    });
}
