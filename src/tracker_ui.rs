//! Editors for the note-local and instrument-local parts of a tracker performance.
use crate::formula_input::Number;
use crate::i18n::tr;
use amm_runtime::tracker::{Articulation, Duplicate, EndAction, Envelope, Instrument};
use eframe::egui::{ComboBox, Ui};
const ACTIONS: [(EndAction, &str); 4] = [
    (EndAction::Cut, "즉시 끊기"),
    (EndAction::Continue, "계속 울리기"),
    (EndAction::Off, "키 해제"),
    (EndAction::Fade, "페이드아웃"),
];

pub fn note(ui: &mut Ui, a: &mut Articulation) -> bool {
    let mut changed = false;
    ui.collapsing(tr("트래커 음표 표현"), |ui| {
        changed |= ui
            .add(Number::new(&mut a.offset).prefix(tr("샘플 시작 프레임 ")))
            .changed();
        let label = ACTIONS
            .iter()
            .find(|(v, _)| Some(*v) == a.end)
            .map_or("악기의 다음 음 처리", |x| x.1);
        ComboBox::from_label(tr("음표 끝"))
            .selected_text(tr(label))
            .show_ui(ui, |ui| {
                changed |= ui
                    .selectable_value(&mut a.end, None, tr("악기의 다음 음 처리"))
                    .changed();
                for (action, name) in ACTIONS {
                    changed |= ui
                        .selectable_value(&mut a.end, Some(action), tr(name))
                        .changed();
                }
            });
        for (label, points) in [("포르타멘토", &mut a.pitch), ("비브라토", &mut a.vibrato)]
        {
            ui.collapsing(tr(label), |ui| {
                changed |= point_editor(
                    ui,
                    points,
                    128.,
                    tr(" 반음"),
                    u32::from(label == "포르타멘토"),
                    false,
                );
            });
        }
        ui.collapsing(tr("잔향 보이스 제어"), |ui| {
            let mut remove = None;
            for i in 0..a.tail.len() {
                let min = i
                    .checked_sub(1)
                    .map_or(1, |j| a.tail[j].0.saturating_add(1));
                let max = a
                    .tail
                    .get(i + 1)
                    .map_or(u32::MAX, |p| p.0.saturating_sub(1));
                let (tick, action) = &mut a.tail[i];
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .add(Number::new(tick).prefix(tr("틱 ")).range(min..=max))
                            .changed();
                        ComboBox::from_id_salt("tail")
                            .selected_text(tr(ACTIONS.iter().find(|c| c.0 == *action).unwrap().1))
                            .show_ui(ui, |ui| {
                                for (v, label) in ACTIONS {
                                    if v != EndAction::Continue {
                                        changed |=
                                            ui.selectable_value(action, v, tr(label)).changed();
                                    }
                                }
                            });
                        if ui.small_button(tr("삭제")).clicked() {
                            remove = Some(i);
                        }
                    })
                });
            }
            if let Some(i) = remove {
                a.tail.remove(i);
                changed = true;
            }
            if ui.small_button(tr("잔향 제어 추가")).clicked()
                && let Some(tick) = a.tail.last().map_or(Some(1), |p| p.0.checked_add(1))
            {
                a.tail.push((tick, EndAction::Cut));
                changed = true;
            }
        });
        ui.collapsing(tr("리트리거"), |ui| {
            let mut remove = None;
            for i in 0..a.retrigger.len() {
                let min = i
                    .checked_sub(1)
                    .map_or(1, |j| a.retrigger[j].saturating_add(1));
                let max = a
                    .retrigger
                    .get(i + 1)
                    .map_or(u32::MAX, |v| v.saturating_sub(1));
                ui.horizontal_wrapped(|ui| {
                    changed |= ui
                        .add(
                            Number::new(&mut a.retrigger[i])
                                .range(min..=max)
                                .prefix(tr("재시작 틱 ")),
                        )
                        .changed();
                    if ui.small_button(tr("삭제")).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                a.retrigger.remove(i);
                changed = true;
            }
            if ui.small_button(tr("재시작 추가")).clicked()
                && let Some(tick) = a.retrigger.last().copied().unwrap_or(0).checked_add(1)
            {
                a.retrigger.push(tick);
                changed = true;
            }
        });
    });
    changed
}

fn point_editor(
    ui: &mut Ui,
    points: &mut Vec<(u32, f32)>,
    bound: f32,
    unit: &str,
    first: u32,
    keep_one: bool,
) -> bool {
    let mut changed = false;
    let mut remove = None;
    for i in 0..points.len() {
        let min = i
            .checked_sub(1)
            .map_or(first, |j| points[j].0.saturating_add(1));
        let max = points
            .get(i + 1)
            .map_or(u32::MAX, |p| p.0.saturating_sub(1));
        ui.horizontal_wrapped(|ui| {
            let can_remove = !keep_one || points.len() > 1;
            let (tick, value) = &mut points[i];
            changed |= ui
                .add(
                    Number::new(tick)
                        .range(min.min(max)..=max)
                        .prefix(tr("틱 ")),
                )
                .changed();
            changed |= ui
                .add(
                    Number::new(value)
                        .range(-bound..=bound)
                        .speed(0.05)
                        .suffix(unit),
                )
                .changed();
            if can_remove && ui.small_button(tr("삭제")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        points.remove(i);
        changed = true;
    }
    if ui.small_button(tr("지점 추가")).clicked()
        && let Some(tick) = points.last().map_or(Some(first), |p| p.0.checked_add(1))
    {
        points.push((tick, 0.));
        changed = true;
    }
    changed
}

fn signed_envelope(ui: &mut Ui, label: &str, slot: &mut Option<Envelope>) -> bool {
    let mut changed = false;
    ui.collapsing(tr(label), |ui| {
        let mut enabled = slot.is_some();
        if ui.checkbox(&mut enabled, tr("사용")).changed() {
            *slot = enabled.then(|| Envelope {
                points: vec![(0, 0.)],
                ..Default::default()
            });
            changed = true;
        }
        if let Some(env) = slot {
            changed |= ui
                .checkbox(&mut env.carry, tr("다음 음에서 위치 이어받기"))
                .changed();
            changed |= point_editor(ui, &mut env.points, 32., " IT", 0, true);
            let last = env.points.last().map_or(0, |p| p.0);
            for (label, range) in [
                ("누르는 동안 반복", &mut env.sustain),
                ("일반 반복", &mut env.repeat),
            ] {
                let mut enabled = range.is_some();
                if ui.checkbox(&mut enabled, tr(label)).changed() {
                    *range = enabled.then_some([0, last]);
                    changed = true;
                }
                if let Some([a, b]) = range {
                    *b = (*b).min(last);
                    *a = (*a).min(*b);
                    ui.horizontal_wrapped(|ui| {
                        changed |= ui
                            .add(Number::new(a).range(0..=*b).prefix(tr("시작 틱 ")))
                            .changed();
                        changed |= ui
                            .add(Number::new(b).range(*a..=last).prefix(tr("끝 틱 ")))
                            .changed();
                    });
                }
            }
        }
    });
    changed
}

pub fn instrument(ui: &mut Ui, t: &mut Instrument) -> bool {
    let mut changed = false;
    ui.collapsing(tr("트래커 보이스 · 엔벌로프"), |ui| {
        let mut kind = t.duplicate.map(|x| x.0);
        let choices = [
            (None, "사용 안 함"),
            (Some(Duplicate::Note), "같은 음"),
            (Some(Duplicate::Sample), "같은 샘플"),
            (Some(Duplicate::Instrument), "같은 악기"),
        ];
        ComboBox::from_label(tr("중복음 검사"))
            .selected_text(tr(choices.iter().find(|c| c.0 == kind).unwrap().1))
            .show_ui(ui, |ui| {
                for (v, label) in choices {
                    changed |= ui.selectable_value(&mut kind, v, tr(label)).changed();
                }
            });
        t.duplicate = kind.map(|k| (k, t.duplicate.map_or(EndAction::Cut, |x| x.1)));
        if let Some((_, action)) = &mut t.duplicate {
            ComboBox::from_label(tr("중복음 처리"))
                .selected_text(tr(ACTIONS.iter().find(|c| c.0 == *action).unwrap().1))
                .show_ui(ui, |ui| {
                    for (v, label) in ACTIONS {
                        if v != EndAction::Continue {
                            changed |= ui.selectable_value(action, v, tr(label)).changed();
                        }
                    }
                });
        }
        changed |= signed_envelope(ui, "패닝 엔벌로프", &mut t.pan_env);
        changed |= signed_envelope(ui, "피치 엔벌로프", &mut t.pitch_env);
        changed |= signed_envelope(ui, "필터 엔벌로프", &mut t.filter_env);
        let mut enabled = t.filter.is_some();
        if ui.checkbox(&mut enabled, tr("필터 초기값 지정")).changed() {
            t.filter = enabled.then_some([127, 0]);
            changed = true;
        }
        if let Some([cut, res]) = &mut t.filter {
            ui.horizontal_wrapped(|ui| {
                changed |= ui
                    .add(Number::new(cut).range(0..=127).prefix(tr("컷오프 ")))
                    .changed();
                changed |= ui
                    .add(Number::new(res).range(0..=127).prefix(tr("공명 ")))
                    .changed();
            });
        }
        ComboBox::from_label(tr("다음 음 처리"))
            .selected_text(tr(ACTIONS.iter().find(|a| a.0 == t.next_note).unwrap().1))
            .show_ui(ui, |ui| {
                for (action, label) in ACTIONS {
                    changed |= ui
                        .selectable_value(&mut t.next_note, action, tr(label))
                        .changed();
                }
            });
        changed |= ui
            .add(
                Number::new(&mut t.fade_per_tick)
                    .speed(0.001)
                    .range(0.0..=1.)
                    .prefix(tr("틱당 페이드 ")),
            )
            .changed();
        for i in 0..t.volume.len() {
            let min = if i == 0 { 0 } else { t.volume[i - 1].0 };
            let max = t.volume.get(i + 1).map_or(u32::MAX, |p| p.0);
            let (tick, value) = &mut t.volume[i];
            ui.horizontal_wrapped(|ui| {
                let old = *tick;
                if ui
                    .add(Number::new(tick).prefix(tr("틱 ")).range(min..=max))
                    .changed()
                {
                    for pair in [&mut t.repeat, &mut t.sustain].into_iter().flatten() {
                        for mark in pair {
                            if *mark == old {
                                *mark = *tick;
                            }
                        }
                    }
                    changed = true;
                }
                changed |= ui
                    .add(
                        Number::new(value)
                            .range(0.0..=1.)
                            .speed(0.01)
                            .prefix(tr("음량 ")),
                    )
                    .changed();
            });
        }
    });
    changed
}

pub fn sample_loops(ui: &mut Ui, patch: &mut crate::project::Patch) -> bool {
    let [start, _, _, end] = patch.points;
    let mut loops = patch.sample_loops.unwrap_or_default();
    let mut changed = false;
    ui.collapsing(tr("트래커 샘플 반복"), |ui| {
        if patch.mode == crate::project::PlayMode::Loop {
            changed |= ui
                .checkbox(&mut loops.normal_ping_pong, tr("일반 루프 왕복"))
                .changed();
        }
        let mut sustain = loops.sustain.is_some();
        if ui
            .checkbox(&mut sustain, tr("누르는 동안 별도 구간 반복"))
            .changed()
        {
            loops.sustain = sustain.then_some([start, end]);
            changed = true;
        }
        let visible = loops.sustain_range(start, end);
        if let Some(range) = &mut loops.sustain {
            let [mut a, mut b] = visible.unwrap_or([start, end]);
            ui.horizontal_wrapped(|ui| {
                let from = ui.add(
                    Number::new(&mut a)
                        .range(start..=b - 1)
                        .prefix(tr("시작 프레임 ")),
                );
                let to = ui.add(
                    Number::new(&mut b)
                        .range(a + 1..=end)
                        .prefix(tr("종료 프레임 ")),
                );
                if from.changed() || to.changed() {
                    *range = [a, b];
                    changed = true;
                }
            });
            changed |= ui
                .checkbox(&mut loops.sustain_ping_pong, tr("서스테인 루프 왕복"))
                .changed();
        }
    });
    if changed {
        patch.sample_loops = (loops.normal_ping_pong || loops.sustain.is_some()).then_some(loops);
    }
    changed
}
