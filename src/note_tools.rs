//! 변환은 기록 모드의 원래 음표 배열에 적용한다. 같은 박의 화음은 함께 움직이고
//! 기존 패치, 주법, 컨트롤러 명령과 선택 인덱스는 그대로 유지한다.
use crate::formula_input::Number;
use crate::{
    app::Studio,
    project::{Note, note_name},
};
use amm_runtime::spatial::Easing;
use eframe::egui::{self, ComboBox, Ui};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
struct Settings {
    from: f32,
    to: f32,
    curve: Easing,
    swing: f64,
    timing: f64,
    strength: f32,
    chord: usize,
    key: u8,
    root: u8,
    minor: bool,
    shift: i16,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            from: 0.4,
            to: 0.9,
            curve: Easing::Linear,
            swing: 60.,
            timing: 0.015,
            strength: 0.04,
            chord: 0,
            key: 60,
            root: 0,
            minor: false,
            shift: 0,
        }
    }
}
const CHORDS: [(&str, &[u8]); 7] = [
    ("단음", &[0]),
    ("장3화음", &[0, 4, 7]),
    ("단3화음", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("sus4", &[0, 5, 7]),
];

#[derive(Clone, Copy)]
enum Edit {
    Dynamics,
    Swing,
    Humanize,
    Scale,
    Transpose,
    Arpeggio,
}
fn nearest(key: u8, root: u8, minor: bool) -> u8 {
    let scale = if minor {
        [0, 2, 3, 5, 7, 8, 10]
    } else {
        [0, 2, 4, 5, 7, 9, 11]
    };
    (0..=127u8)
        .filter(|v| scale.contains(&((*v + 12 - root) % 12)))
        .min_by_key(|v| v.abs_diff(key))
        .unwrap()
}
fn transform(
    notes: &mut [Note],
    selected: &BTreeSet<usize>,
    s: Settings,
    step: f64,
    edit: Edit,
) -> bool {
    let mut ids: Vec<_> = selected
        .iter()
        .copied()
        .filter(|&i| i < notes.len())
        .collect();
    ids.sort_by(|&a, &b| {
        notes[a]
            .at
            .total_cmp(&notes[b].at)
            .then(notes[a].key.cmp(&notes[b].key))
    });
    let Some(&i) = ids.first() else { return false };
    let first = notes[i].at;
    let span = notes[*ids.last().unwrap()].at - first;
    let mut seed = 0x3dce921u32;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2. - 1.
    };
    let mut changed = false;
    let mut chord = None;
    let mut rank = 0;
    let mut jitter = 0.;
    for i in ids {
        let n = &mut notes[i];
        let old = (n.at, n.key, n.strength);
        if chord != Some(n.at) {
            chord = Some(n.at);
            rank = 0;
            jitter = f64::from(random()) * s.timing;
        }
        match edit {
            Edit::Dynamics => {
                let t = if span > 0. {
                    ((n.at - first) / span) as f32
                } else {
                    1.
                };
                let v = if t >= 1. {
                    s.to
                } else {
                    s.from + (s.to - s.from) * s.curve.amount(t)
                };
                n.strength = v.clamp(0., 1.);
            }
            Edit::Swing => {
                let k = (n.at / step).round();
                n.at = (k + if k % 2. == 1. { s.swing / 50. - 1. } else { 0. }) * step;
            }
            Edit::Humanize => {
                n.at = (n.at + jitter).max(0.);
                n.strength = (n.strength + s.strength * random()).clamp(0., 1.);
            }
            Edit::Scale => n.key = nearest(n.key, s.root, s.minor),
            Edit::Transpose => n.key = (i16::from(n.key) + s.shift).clamp(0, 127) as u8,
            Edit::Arpeggio => n.at += step * rank as f64,
        }
        rank += 1;
        changed |= old != (n.at, n.key, n.strength);
    }
    changed
}

pub fn show(app: &mut Studio, ui: &mut Ui) {
    ui.collapsing(
        crate::i18n::tr("스텝 입력 · 화음 · 선택 음표 변환"),
        |ui| {
            let id = ui.id().with("note-tools");
            crate::freeze::show(app, ui);
            let mut s = ui.data(|d| d.get_temp::<Settings>(id)).unwrap_or_default();
            let step = app.edit_step();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}박씩", step));
                ui.add(Number::new(&mut s.key).range(0..=127));
                ui.label(note_name(s.key));
                ComboBox::from_id_salt("chord")
                    .width(88.)
                    .selected_text(CHORDS[s.chord].0)
                    .show_ui(ui, |ui| {
                        for (i, (name, _)) in CHORDS.iter().enumerate() {
                            ui.selectable_value(&mut s.chord, i, *name);
                        }
                    });
                let intervals = CHORDS[s.chord].1;
                if ui
                    .add_enabled(
                        s.key + intervals.last().unwrap() <= 127,
                        egui::Button::new(crate::i18n::tr("입력 ▶")),
                    )
                    .clicked()
                {
                    app.remember_channel_edit("스텝 입력");
                    let notes = &mut app.p.tracks[app.track].notes;
                    let start = notes.len();
                    for &offset in intervals {
                        notes.push(Note {
                            key: s.key + offset,
                            at: app.tr.beat,
                            len: step,
                            strength: app.audition_strength,
                            patch: None,
                            pitch_curve: None,
                            articulation: None,
                        });
                    }
                    app.selected_note = start;
                    app.note_selection = (start..notes.len()).collect();
                    app.tr.beat += step;
                }
                if ui.button(crate::i18n::tr("쉼 ▶")).clicked() {
                    app.tr.beat += step;
                }
            });
            if !app.note_selection.is_empty() {
                crate::note_script::show(app, ui, step);
                let mut edit = None;
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::i18n::tr("강도"));
                    for v in [&mut s.from, &mut s.to] {
                        ui.add(Number::new(v).range(0.0..=1.).speed(0.01));
                    }
                    if ui.button(crate::i18n::tr("강도 적용")).clicked() {
                        edit = Some(Edit::Dynamics);
                    }
                });
                crate::command_ui::curve_picker(ui, &mut s.curve);
                ui.horizontal_wrapped(|ui| {
                    ui.add(Number::new(&mut s.swing).range(50.0..=75.).suffix("%"));
                    if ui
                        .button(crate::i18n::tr("스윙"))
                        .on_hover_text(crate::i18n::tr(
                            "격자에 맞춘 뒤 짝수 번째 스텝을 늦춥니다. 50%는 정박입니다.",
                        ))
                        .clicked()
                    {
                        edit = Some(Edit::Swing);
                    }
                    if ui
                        .button(crate::i18n::tr("아르페지오"))
                        .on_hover_text(crate::i18n::tr("같은 박의 낮은 음부터 한 스텝씩 늦춥니다."))
                        .clicked()
                    {
                        edit = Some(Edit::Arpeggio);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        Number::new(&mut s.timing)
                            .range(0.0..=0.25)
                            .speed(0.001)
                            .suffix(crate::i18n::tr(" 박")),
                    );
                    ui.add(
                        Number::new(&mut s.strength)
                            .range(0.0..=0.5)
                            .speed(0.005)
                            .prefix(crate::i18n::tr("강도 ±")),
                    );
                    if ui
                        .button("휴머나이즈")
                        .on_hover_text(crate::i18n::tr(
                            "선택한 음표의 타이밍과 강도에 작은 편차를 줍니다.",
                        ))
                        .clicked()
                    {
                        edit = Some(Edit::Humanize);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    const NAMES: [&str; 12] = [
                        "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
                    ];
                    ComboBox::from_id_salt("root")
                        .width(52.)
                        .selected_text(NAMES[s.root as usize])
                        .show_ui(ui, |ui| {
                            for (i, n) in NAMES.iter().enumerate() {
                                ui.selectable_value(&mut s.root, i as u8, *n);
                            }
                        });
                    ui.selectable_value(&mut s.minor, false, crate::i18n::tr("장조"));
                    ui.selectable_value(&mut s.minor, true, crate::i18n::tr("단조"));
                    if ui.button(crate::i18n::tr("음계 맞춤")).clicked() {
                        edit = Some(Edit::Scale);
                    }
                    ui.add(
                        Number::new(&mut s.shift)
                            .range(-48..=48)
                            .suffix(crate::i18n::tr(" 반음")),
                    );
                    if ui.button(crate::i18n::tr("이조")).clicked() {
                        edit = Some(Edit::Transpose);
                    }
                });
                if ui
                    .button("구간을 새 악기로 만들기")
                    .on_hover_text(crate::i18n::tr(
                        "첫 선택 음표부터 마지막 선택 음표의 끝까지 현재 채널의 스템을 녹음합니다.",
                    ))
                    .clicked()
                {
                    let track = app.track;
                    let notes = &app.p.tracks[track].notes;
                    let mut range = [f64::INFINITY, 0f64];
                    for &i in &app.note_selection {
                        range[0] = range[0].min(notes[i].at);
                        range[1] = range[1].max(notes[i].at + notes[i].len);
                    }
                    let project = app.p.clone();
                    let root = notes[app.selected_note].key;
                    let name = format!("{} · {}박", project.tracks[track].name, range[0]);
                    app.read_file(
                        "선택 구간 렌더링 중".into(),
                        move || crate::audio_export::sample_range(project, track, range),
                        move |app, result| match result {
                            Ok(sample) => {
                                let id = app.p.add_sample(
                                    &name,
                                    sample,
                                    root,
                                    crate::project::Family::Keys,
                                );
                                app.p.patches[id].mode = crate::project::PlayMode::OneShot;
                                app.patch = id;
                                app.history.mark_assets("채널 구간을 악기로 추가");
                                app.dirty = true;
                                app.status =
                                    crate::app::Status::Message(format!("새 악기 추가 · {name}"));
                            }
                            Err(e) => app.status = crate::app::Status::Error(e.to_string()),
                        },
                    );
                }
                if let Some(edit) = edit
                    && transform(
                        &mut app.p.tracks[app.track].notes,
                        &app.note_selection,
                        s,
                        step,
                        edit,
                    )
                {
                    app.remember_channel_edit("선택 음표 변환");
                }
            }
            ui.data_mut(|d| d.insert_temp(id, s));
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chords_stay_together_and_dynamic_curve_uses_beats() {
        let mut notes = [(1., 64), (0., 60), (1., 60), (4., 67), (2., 59)].map(|(at, key)| Note {
            at,
            key,
            len: 1.,
            strength: 0.8,
            patch: Some(3),
            pitch_curve: None,
            articulation: None,
        });
        let ids = BTreeSet::from([0, 1, 2, 3]);
        let s = Settings {
            from: 0.,
            to: 1.,
            curve: Easing::EaseIn,
            ..Default::default()
        };
        transform(&mut notes, &ids, s, 1., Edit::Dynamics);
        assert_eq!(
            notes.each_ref().map(|n| n.strength),
            [0.0625, 0., 0.0625, 1., 0.8]
        );
        transform(&mut notes, &ids, s, 1., Edit::Swing);
        assert_eq!(notes[0].at, 1.2);
        transform(&mut notes, &ids, s, 1., Edit::Humanize);
        assert_eq!(notes[0].at, notes[2].at);
        transform(&mut notes, &ids, s, 0.25, Edit::Arpeggio);
        assert_eq!(notes[0].at, notes[2].at + 0.25);
        assert_eq!(notes[4].at, 2.);
        assert!(notes.iter().all(|n| n.patch == Some(3)));
    }
}
