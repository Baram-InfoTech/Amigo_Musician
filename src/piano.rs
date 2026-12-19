//! 악기·연주 모드가 함께 사용하는 건반. 가로 좌표 단위는 흰 건반의 폭이다.
use crate::{
    input::Mapping,
    project::{Family, Patch, note_name},
    ui_theme::{AMBER, PLUM, WELL},
};
use eframe::egui::{
    self, Align2, Color32, FontId, Rect, Response, ScrollArea, Sense, Ui, pos2, vec2,
};
use egui::scroll_area::{DragScroll, ScrollSource};

// 한 주법의 연주음을 비트 집합으로 표현해 건반 표시와 물리 키 입력이 같은 음역을 사용한다.
fn playable(patch: &Patch, technique: u8) -> u128 {
    let mut mask = if !patch.regions.is_empty() {
        patch
            .regions
            .iter()
            .filter(|r| r.technique == technique)
            .fold(0, |mask, r| {
                mask | ((u128::MAX << r.keys[0]) & (u128::MAX >> (127 - r.keys[1])))
            })
    } else if patch.family == Family::Drums {
        patch
            .keymap
            .keys()
            .fold(1u128 << patch.root, |mask, key| mask | (1 << key))
    } else {
        u128::MAX
    };
    for key in patch.switches.keys() {
        mask &= !(1u128 << key);
    }
    mask
}

pub fn keyboard_octave(mapping: &Mapping, patch: &Patch, technique: u8) -> Option<u8> {
    if patch.keyboard_q_octave.is_some() {
        return patch.keyboard_q_octave;
    }
    let default_q = mapping.keyboard_pitch("Q", None)?;
    let notes = playable(patch, technique);
    if notes == u128::MAX || notes == 0 {
        return None;
    }
    let &base_q = mapping.keys.get("Q")?;
    let score = |q: u8| {
        let offset = i32::from(q) - i32::from(base_q);
        let shifted = mapping.keys.values().fold(0u128, |mask, &key| {
            mask | 1u128
                .checked_shl((i32::from(key) + offset) as u32)
                .unwrap_or(0)
        });
        (
            (shifted & notes).count_ones(),
            notes & (1 << q) != 0,
            std::cmp::Reverse(q.abs_diff(default_q)),
        )
    };
    let best = crate::input::Q_OCTAVES.max_by_key(|o| score(12 * (o + 1)))?;
    (score(12 * (best + 1)) > score(default_q)).then_some(best)
}

pub(crate) fn playable_notes(patch: &Patch, technique: u8) -> impl Iterator<Item = u8> + Clone {
    let mask = playable(patch, technique);
    (0..=127).filter(move |k| mask & (1u128 << k) != 0)
}

fn notes(patch: &Patch, technique: u8) -> Vec<u8> {
    playable_notes(patch, technique).collect()
}

fn position(key: u8) -> (f32, bool) {
    let (center, black) = [
        (0.5, false),
        (1., true),
        (1.5, false),
        (2., true),
        (2.5, false),
        (3.5, false),
        (4., true),
        (4.5, false),
        (5., true),
        (5.5, false),
        (6., true),
        (6.5, false),
    ][usize::from(key % 12)];
    (f32::from(key / 12) * 7. + center, black)
}

/// 패드가 많은 사용자 연주면도 음 이름이 겹치지 않도록 가로로 스크롤한다.
pub(crate) fn pads(
    ui: &mut Ui,
    notes: Vec<u8>,
    shortcuts: std::collections::BTreeMap<u8, Vec<String>>,
    active: &[u8],
) -> Option<(Response, Vec<(Rect, u8)>)> {
    if notes.is_empty() {
        return None;
    }
    let size = vec2(
        ui.available_width().max(notes.len() as f32 * 44.),
        (ui.available_height() - 6.).clamp(48., 104.),
    );
    Some(
        ScrollArea::horizontal()
            .id_salt("drum-pads")
            .scroll_source(ScrollSource {
                drag: DragScroll::Never,
                ..Default::default()
            })
            .show(ui, |ui| {
                let width = size.x / notes.len() as f32;
                let (frame, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
                let mut hits = Vec::with_capacity(notes.len());
                for (i, note) in notes.into_iter().enumerate() {
                    let rect = Rect::from_min_size(
                        frame.min + vec2(i as f32 * width, 0.),
                        vec2(width, size.y),
                    )
                    .shrink(2.);
                    let p = ui.painter_at(rect);
                    let pressed = active.contains(&note);
                    p.rect_filled(rect, 6., if pressed { AMBER } else { PLUM });
                    if let Some(keys) = shortcuts.get(&note) {
                        p.text(
                            rect.center() - vec2(0., 9.),
                            Align2::CENTER_CENTER,
                            keys.join(" "),
                            FontId::monospace(12.),
                            if pressed { WELL } else { AMBER },
                        );
                    }
                    p.text(
                        rect.center() + vec2(0., 9.),
                        Align2::CENTER_CENTER,
                        note_name(note),
                        FontId::monospace(12.),
                        if pressed { WELL } else { Color32::WHITE },
                    );
                    hits.push((rect, note));
                }
                (response, hits)
            })
            .inner,
    )
}
pub fn show(
    ui: &mut Ui,
    instrument: usize,
    patch: &Patch,
    technique: u8,
    (shortcuts, q): (std::collections::BTreeMap<u8, Vec<String>>, Option<u8>),
    active: &[u8],
) -> Option<(Response, Vec<(Rect, u8)>)> {
    let keys = notes(patch, technique);
    let (&first, &last) = (keys.first()?, keys.last()?);
    let bounds = |key| {
        let (center, black) = position(key);
        let half = if black { 0.34 } else { 0.5 };
        (center - half, center + half)
    };
    let left = bounds(first).0;
    let span = bounds(last).1 - left;
    let width = ui.available_width().max(1.);
    let height = (ui
        .available_rect_before_wrap()
        .intersect(ui.clip_rect())
        .height()
        - 6.)
        .clamp(54., 168.);
    let compact = height < 85.;
    let legend = |k: u8| shortcuts.get(&k).map(|names| names.join(" "));
    let min_width = keys
        .iter()
        .filter_map(|&k| {
            legend(k).map(|s| {
                let pixels = ui
                    .painter()
                    .layout_no_wrap(s, FontId::monospace(11.), WELL)
                    .size()
                    .x
                    + 8.;
                pixels / if position(k).1 { 0.68 } else { 1. }
            })
        })
        .fold(46., f32::max);
    let unit = (width / span).min(100.).max(min_width);
    let content = span * unit;
    let salt = ("audition-piano", instrument, technique, first, last);
    let mut scroll = ScrollArea::horizontal()
        .id_salt(salt)
        .auto_shrink([false, true])
        .scroll_source(ScrollSource {
            drag: DragScroll::Never,
            ..Default::default()
        });
    let follow_id = ui.make_persistent_id((salt, "keyboard-anchor"));
    let moved = ui.data_mut(|data| {
        let previous = data.get_temp::<Option<u8>>(follow_id);
        data.insert_temp(follow_id, q);
        previous != Some(q)
    });
    if moved {
        let focus = q.unwrap_or(patch.root);
        let nearest = keys.iter().min_by_key(|k| k.abs_diff(focus)).unwrap();
        let center = (position(*nearest).0 - left) * unit;
        scroll = scroll
            .horizontal_scroll_offset((center - width * 0.5).clamp(0., (content - width).max(0.)));
    }
    Some(
        scroll
            .show(ui, |ui| {
                let (frame, response) = ui
                    .allocate_exact_size(vec2(content.max(width), height), Sense::click_and_drag());
                let painter = ui.painter_at(frame);
                let origin = frame.left() + ((width - content) * 0.5).max(0.);
                let mut zones = Vec::new();
                for black in [false, true] {
                    for &k in &keys {
                        if position(k).1 != black {
                            continue;
                        }
                        let (a, b) = bounds(k);
                        let rect = Rect::from_min_max(
                            pos2(origin + (a - left) * unit, frame.top()),
                            pos2(
                                origin + (b - left) * unit,
                                frame.top()
                                    + height
                                        * if black && compact {
                                            0.50
                                        } else if black {
                                            0.62
                                        } else {
                                            1.
                                        },
                            ),
                        );
                        let hit = rect.intersect(painter.clip_rect());
                        if !hit.is_positive() {
                            continue;
                        }
                        zones.push((hit, k));
                        let pressed = active.contains(&k);
                        let fill = if pressed {
                            AMBER
                        } else if black {
                            PLUM
                        } else {
                            Color32::from_rgb(246, 239, 223)
                        };
                        let ink = if black && !pressed {
                            Color32::WHITE
                        } else {
                            WELL
                        };
                        let rect = rect.shrink2(vec2(0.6, 0.));
                        painter.rect_filled(rect, 3., fill);
                        let accent = if pressed {
                            WELL
                        } else if black {
                            Color32::from_rgb(78, 60, 91)
                        } else {
                            Color32::from_rgb(246, 239, 223).gamma_multiply(0.80)
                        };
                        painter.line_segment(
                            [
                                rect.left_bottom() + vec2(2., -2.),
                                rect.right_bottom() - vec2(2., 2.),
                            ],
                            (2., accent),
                        );
                        let hint = legend(k);
                        let baseline = rect.center_bottom() - vec2(0., 5.);
                        painter.text(
                            baseline,
                            Align2::CENTER_BOTTOM,
                            note_name(k),
                            FontId::monospace(if compact { 9. } else { 12. }),
                            ink,
                        );
                        if let Some(hint) = hint {
                            painter.text(
                                baseline - vec2(0., if compact { 10. } else { 14. }),
                                Align2::CENTER_BOTTOM,
                                hint,
                                FontId::monospace(if compact { 9. } else { 11. }),
                                if black && !pressed {
                                    AMBER
                                } else {
                                    Color32::from_rgb(96, 70, 82)
                                },
                            );
                        }
                    }
                }
                (response, zones)
            })
            .inner,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Project, Region};
    #[test]
    fn octave_fits_kit_and_technique_unless_the_player_chose_one() {
        let mut project = Project::studio();
        let map = Mapping::default();
        let kit = &mut project.patches[3];
        let octave = keyboard_octave(&map, kit, 0);
        assert_eq!(octave, Some(2));
        for (key, pitch) in [("Q", 36), ("W", 38), ("Num5", 42), ("Y", 45)] {
            assert_eq!(map.keyboard_pitch(key, octave), Some(pitch));
        }
        kit.keyboard_q_octave = Some(4);
        assert_eq!(keyboard_octave(&map, kit, 0), Some(4));
        let patch = &mut project.patches[0];
        assert_eq!(keyboard_octave(&map, patch, 0), None);
        let mut r = Region::new(0);
        r.keys = [96, 101];
        r.technique = 1;
        patch.regions.push(r);
        assert_eq!(keyboard_octave(&map, patch, 1), Some(7));
    }

    #[test]
    fn playable_ranges_follow_regions_and_sparse_kits() {
        let mut project = Project::studio();
        assert_eq!(notes(&project.patches[3], 0), [36, 38, 42, 45]);
        let patch = &mut project.patches[0];
        assert_eq!(notes(patch, 0).len(), 128);
        let mut r = Region::new(0);
        r.keys = [61, 63];
        patch.regions.push(r.clone());
        r.keys = [127, 127];
        r.technique = 1;
        patch.regions.push(r);
        patch.switches.insert(62, 1);
        assert_eq!(notes(patch, 0), [61, 63]);
        assert_eq!(notes(patch, 1), [127]);
    }
}
