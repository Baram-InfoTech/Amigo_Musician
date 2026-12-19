//! 기록 모드에서 선택한 음표의 음높이를 편집한다. 표시는 절대 음이름,
//! 저장은 시작음에 대한 반음 차이와 발음 이후의 박이다.
use crate::formula_input::Number;
use crate::{
    project::{Note, note_name},
    ui_theme::Palette,
};
use amm_runtime::{
    pitch::{self, Point},
    spatial::Easing,
};
use eframe::egui::{self, Align2, FontId, Shape, Ui, pos2, vec2};
use std::sync::Arc;

fn name(key: i16) -> String {
    if (0..=127).contains(&key) {
        note_name(key as u8)
    } else {
        key.to_string()
    }
}
fn parse_key(s: &str) -> Option<f64> {
    let s = s
        .trim()
        .to_ascii_uppercase()
        .replace('♯', "#")
        .replace('♭', "B");
    let key = if let Ok(i) = s.parse::<i16>() {
        i
    } else {
        let mut chars = s.chars();
        let base = match chars.next()? {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return None,
        };
        let tail = chars.as_str();
        let (adjust, octave) = if let Some(v) = tail.strip_prefix('#') {
            (1, v)
        } else if let Some(v) = tail.strip_prefix('B') {
            (-1, v)
        } else {
            (0, tail)
        };
        base + adjust + (i16::from(octave.parse::<i8>().ok()?) + 1) * 12
    };
    (0..=127).contains(&key).then_some(key as f64)
}

// 같은 위치를 다시 누르면 이미 있는 점을 선택한다.
fn insert(points: &mut Vec<Point>, beat: f64, semitones: i16) -> usize {
    let i = points.partition_point(|p| p.beat < beat - 1e-8);
    if points.get(i).is_none_or(|p| p.beat > beat + 1e-8) {
        points.insert(
            i,
            Point {
                beat,
                semitones,
                easing: Easing::Linear,
            },
        );
    }
    i
}

pub fn show(ui: &mut Ui, note: &mut Note, cursor: f64, snap: f64) -> bool {
    let current = note.pitch_curve.clone();
    let old = current.as_deref().map_or(&[][..], Vec::as_slice);
    let title = if old.is_empty() {
        crate::i18n::tr("음높이 곡선").to_owned()
    } else {
        format!(
            "{} · {} · {} {}",
            crate::i18n::tr("음높이 곡선"),
            old.len(),
            crate::i18n::tr("시작"),
            note_name(note.key)
        )
    };
    let response = egui::CollapsingHeader::new(title)
        .id_salt("pitch")
        .show(ui, |ui| edit_curve(ui, note, old, cursor, snap));
    // 도킹 패널이 낮을 때는 펼치는 애니메이션이 끝난 뒤 제목부터 보여준다.
    let focus = response.header_response.id.with("focus");
    if response.header_response.clicked() {
        ui.data_mut(|d| d.insert_temp(focus, true));
    }
    if (response.fully_open() || response.fully_closed())
        && ui.data_mut(|d| d.remove_temp::<bool>(focus)).is_some()
        && response.fully_open()
    {
        response
            .header_response
            .scroll_to_me(Some(egui::Align::TOP));
    }
    response.body_returned.unwrap_or(false)
}

fn edit_curve(ui: &mut Ui, note: &mut Note, old: &[Point], cursor: f64, snap: f64) -> bool {
    let mut points = old.to_vec();
    let key = i16::from(note.key);
    let id = ui.id().with("selected");
    let mut selected = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or_default()
        .min(points.len().saturating_sub(1));
    let local = cursor - note.at;
    let mut delete = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.;
        if points.is_empty() {
            ui.weak(format!("시작 {} · 0박", note_name(note.key)));
        } else {
            let mut number = selected + 1;
            if ui
                .add(Number::new(&mut number).range(1..=points.len()))
                .changed()
            {
                selected = number - 1;
            }
            ui.weak(format!("/ {}", points.len()));
            delete = ui.small_button(crate::i18n::tr("지점 삭제")).clicked();
        }
        if ui
            .button("＋ 지점")
            .on_hover_text(crate::i18n::tr(
                "끝에 같은 음높이로 지점을 추가합니다. 박과 도착음을 직접 바꿀 수 있습니다.",
            ))
            .clicked()
        {
            let (beat, offset) = points
                .last()
                .map_or((note.len.min(1.), 0), |p| (p.beat + 1., p.semitones));
            selected = insert(&mut points, beat, offset);
        }
        if ui
            .add_enabled(
                local > 1e-8,
                egui::Button::new(crate::i18n::tr("＋ 현재 박")),
            )
            .on_hover_text(crate::i18n::tr(
                "타임라인 커서 위치에 앞 지점의 음높이를 유지합니다.",
            ))
            .clicked()
        {
            let offset = points
                .iter()
                .rev()
                .find(|p| p.beat <= local)
                .map_or(0, |p| p.semitones);
            selected = insert(&mut points, local, offset);
        }
    });
    if ui.available_width() >= 80. {
        plot(ui, note, &mut points, &mut selected, local, snap);
    }
    if !points.is_empty() {
        ui.push_id(selected, |ui| {
            let lo = if selected == 0 {
                0.000001
            } else {
                points[selected - 1].beat + 1e-6
            };
            let hi = points.get(selected + 1).map_or(1e6, |p| p.beat - 1e-6);
            let p = &mut points[selected];
            ui.horizontal_wrapped(|ui| {
                if lo <= hi {
                    ui.add(
                        Number::new(&mut p.beat)
                            .id_salt(selected)
                            .speed(0.01)
                            .range(lo..=hi)
                            .clamp_existing_to_range(false)
                            .max_decimals(6)
                            .prefix("+")
                            .suffix(crate::i18n::tr(" 박")),
                    )
                    .on_hover_text(crate::i18n::tr("음표의 시작에서 지난 박 수"));
                } else {
                    ui.label(format!("+{} 박", p.beat));
                }
                ui.label(crate::i18n::tr("도착음"));
                let mut target = key + p.semitones;
                if ui
                    .add(
                        Number::new(&mut target)
                            .id_salt(selected)
                            .derived(format!("{key} + ({})", p.semitones), 0.)
                            .speed(0.1)
                            .range(0..=127)
                            .clamp_existing_to_range(false)
                            .custom_formatter(|k, _| name(k as i16))
                            .custom_parser(parse_key),
                    )
                    .on_hover_text(crate::i18n::tr("E4, F#4 또는 0~127의 음 번호"))
                    .changed()
                {
                    p.semitones = target - key;
                }
                ui.weak(format!("{:+}{}", p.semitones, crate::i18n::tr(" 반음")));
            });
            crate::command_ui::curve_picker(ui, &mut p.easing);
            if p.beat > note.len {
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "음표 길이 이후의 지점입니다. 소리가 끝나면 이후의 변화는 들리지 않습니다.",
                ));
            }
        });
        if delete {
            points.remove(selected);
            selected = selected.saturating_sub(1);
        }
    } else {
        ui.weak(crate::i18n::paragraph(
            ui,
            "그래프를 클릭해 지점을 추가하세요. 마지막 음높이는 소리가 끝날 때까지 유지됩니다.",
        ));
    }
    ui.data_mut(|d| d.insert_temp(id, selected));
    if points != old && (points.is_empty() || pitch::valid(&points)) {
        note.pitch_curve = (!points.is_empty()).then(|| Arc::new(points));
        return true;
    }
    false
}

fn plot(
    ui: &mut Ui,
    note: &Note,
    points: &mut Vec<Point>,
    selected: &mut usize,
    local: f64,
    snap: f64,
) {
    let span = note
        .len
        .max(points.last().map_or(0., |p| p.beat))
        .max(0.001);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 83.), egui::Sense::click());
    let paint = ui.painter_at(rect);
    let pal = Palette::of(ui);
    paint.rect_filled(rect, 5., pal.background);
    let mut area = rect.shrink2(vec2(10., 13.));
    area.min.x += 24.;
    area.max.y -= 6.;
    let key = i16::from(note.key);
    let mut low = -2.;
    let mut high = 5.;
    let path: Vec<_> = (0..=256)
        .map(|i| {
            let beat = i as f64 * span / 256.;
            let pitch = pitch::at(points, beat);
            low = f32::min(low, pitch.floor());
            high = f32::max(high, pitch.ceil());
            (beat, pitch)
        })
        .collect();
    let pos = |beat: f64, v: f32| {
        pos2(
            area.left() + area.width() * (beat / span) as f32,
            area.bottom() - area.height() * (v - low) / (high - low),
        )
    };
    for (i, v) in [high, 0., low].into_iter().enumerate() {
        let y = pos(0., v).y;
        paint.hline(
            area.x_range(),
            y,
            (1., if i == 1 { pal.muted } else { pal.line }),
        );
        if i != 1 || (y - area.top()).min(area.bottom() - y) > 12. {
            paint.text(
                pos2(area.left() - 4., y),
                Align2::RIGHT_CENTER,
                name(key + v as i16),
                FontId::monospace(10.),
                pal.muted,
            );
        }
    }
    let divisions = if area.width() > 200. { 4 } else { 2 };
    for i in 0..=divisions {
        let beat = span * i as f64 / divisions as f64;
        let x = pos(beat, 0.).x;
        paint.vline(x, area.y_range(), (1., pal.line));
        let label = format!("{beat:.2}");
        paint.text(
            pos2(x, area.bottom() + 4.),
            if i == divisions {
                Align2::RIGHT_TOP
            } else {
                Align2::CENTER_TOP
            },
            label.trim_end_matches('0').trim_end_matches('.'),
            FontId::monospace(10.),
            pal.muted,
        );
    }
    paint.add(Shape::line(
        path.into_iter().map(|(t, v)| pos(t, v)).collect(),
        (1.8, pal.accent),
    ));
    if (0.0..=span).contains(&local) {
        paint.vline(pos(local, 0.).x, area.y_range(), (1., pal.warning));
    }
    let mut hit = None;
    for (i, p) in points.iter().enumerate() {
        let center = pos(p.beat, p.semitones as f32);
        let active = i == *selected;
        paint.circle_filled(
            center,
            if active { 4.5 } else { 3. },
            if active { pal.warning } else { pal.accent },
        );
        if response
            .interact_pointer_pos()
            .is_some_and(|mouse| mouse.distance(center) < 8.)
        {
            hit = Some(i);
        }
    }
    if response.clicked()
        && let Some(mouse) = response.interact_pointer_pos()
    {
        if let Some(i) = hit {
            *selected = i;
        } else if area.contains(mouse) {
            let mut beat = span * f64::from((mouse.x - area.left()) / area.width());
            if snap > 0. {
                beat = (beat / snap).round() * snap;
            }
            if beat > 1e-8 {
                let v = low + (area.bottom() - mouse.y) * (high - low) / area.height();
                *selected = insert(
                    points,
                    beat.min(span),
                    (v.round() as i16).clamp(-key, 127 - key),
                );
            }
        }
    }
    response.on_hover_text(crate::i18n::tr(
        "가로는 음표 시작부터 지난 박, 세로는 음높이입니다. 빈 곳을 클릭하면 지점이 추가됩니다.",
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_input_and_reselect_existing_point() {
        for key in 0..=127 {
            assert_eq!(parse_key(&name(key)), Some(f64::from(key)));
        }
        assert_eq!(parse_key("Db4"), Some(61.));
        assert_eq!(parse_key("64"), Some(64.));
        assert_eq!(parse_key("C10"), None);
        let mut points = vec![];
        insert(&mut points, 6., 4);
        points[0].easing = Easing::Ease;
        insert(&mut points, 4., 0);
        assert_eq!(insert(&mut points, 6., -1), 1);
        assert_eq!(points.len(), 2);
        assert!(pitch::valid(&points));
        assert_eq!(points[1].easing, Easing::Ease);
        assert_eq!(points[1].semitones, 4);
    }
}
