//! View of the selected instrument's playback parameters.
use crate::formula_input::Number;
use crate::project::{Family, Patch, PlayMode, note_name};
use eframe::egui::{ComboBox, Grid, Ui};

pub fn properties(ui: &mut Ui, patch: &mut Patch) -> bool {
    let mut changed = false;
    if patch.tracker.is_some() {
        changed |= crate::tracker_ui::sample_loops(ui, patch);
    }
    if ui.available_width() >= 610. {
        ui.columns(2, |cols| {
            changed |= voice(&mut cols[0], patch);
            changed |= envelope(&mut cols[1], patch);
        });
    } else {
        changed |= voice(ui, patch);
        ui.separator();
        changed |= envelope(ui, patch);
    }
    changed
}

pub fn instrument_tone(ui: &mut Ui, patch: &mut Patch) -> bool {
    let mut changed = false;
    ui.collapsing(crate::i18n::tr("악기 효과 · 매크로"), |ui| {
        use amm_runtime::tone::ModSource::*;
        let old = patch.macro_fx;
        let mut enabled = old.is_some();
        if ui
            .checkbox(&mut enabled, crate::i18n::tr("악기 효과 사용"))
            .changed()
        {
            patch.macro_fx = enabled.then(Default::default);
        }
        if let Some(m) = &mut patch.macro_fx {
            ui.spacing_mut().slider_width = (ui.available_width() - 128.).clamp(36., 110.);
            for (label, v, min, max) in [
                ("포화", &mut m.drive, 0., 1.),
                ("따뜻함", &mut m.warmth, 0., 1.),
                ("폭", &mut m.width, 0., 2.),
                ("혼합", &mut m.mix, 0., 1.),
                ("변조량", &mut m.depth, -1., 1.),
            ] {
                ui.add(Number::slider(v, min..=max).text(crate::i18n::tr(label)));
            }
            ComboBox::from_id_salt("macro")
                .selected_text(crate::i18n::tr(m.source.label()))
                .show_ui(ui, |ui| {
                    for source in [Wheel, Brightness, Dynamics, Expression, Pressure, Velocity] {
                        ui.selectable_value(&mut m.source, source, crate::i18n::tr(source.label()));
                    }
                });
            ui.horizontal_wrapped(|ui| crate::command_ui::curve_picker(ui, &mut m.curve));
            ui.weak(crate::i18n::paragraph(
                ui,
                "혼합량에 입력 곡선 × 변조량을 더합니다.",
            ));
        }
        changed |= old != patch.macro_fx;
    });
    ui.collapsing(crate::i18n::tr("엔벌로프 · 필터 · 변조"), |ui| {
        let mut enabled = patch.tone.is_some();
        if ui
            .checkbox(&mut enabled, crate::i18n::tr("음색 설정 사용"))
            .changed()
        {
            patch.tone = enabled.then(Default::default);
            changed = true;
        }
        if let Some(t) = &mut patch.tone {
            Grid::new(ui.id().with("tone")).show(ui, |ui| {
                for (name, value, max, unit) in [
                    ("지연", &mut t.delay, 60., " s"),
                    ("홀드", &mut t.hold, 60., " s"),
                    ("감쇠", &mut t.decay, 60., " s"),
                    ("지속 음량", &mut t.sustain, 1., ""),
                    ("필터 스윕 시간", &mut t.sweep_seconds, 60., " s"),
                    ("밝기 조절 폭", &mut t.brightness_octaves, 8., " oct"),
                    ("비브라토 속도", &mut t.vibrato_hz, 20., " Hz"),
                    ("최대 비브라토 깊이", &mut t.vibrato_cents, 200., " cent"),
                ] {
                    ui.label(crate::i18n::tr(name));
                    changed |= ui
                        .add(Number::new(value).range(0.0..=max).speed(0.02).suffix(unit))
                        .changed();
                    ui.end_row();
                }
                use amm_runtime::tone::ModSource::*;
                for (label, source) in [
                    ("비브라토 입력", &mut t.vibrato_source),
                    ("필터 입력", &mut t.brightness_source),
                ] {
                    ui.label(crate::i18n::tr(label));
                    ComboBox::from_id_salt(label)
                        .selected_text(crate::i18n::tr(source.label()))
                        .show_ui(ui, |ui| {
                            for input in
                                [Wheel, Brightness, Dynamics, Expression, Pressure, Velocity]
                            {
                                changed |= ui
                                    .selectable_value(source, input, crate::i18n::tr(input.label()))
                                    .changed();
                            }
                        });
                    ui.end_row();
                }
                ui.label(crate::i18n::tr("저역 통과 필터"));
                let mut filter = t.cutoff_hz > 0.;
                if ui.checkbox(&mut filter, crate::i18n::tr("사용")).changed() {
                    t.cutoff_hz = if filter { 8000. } else { 0. };
                    changed = true;
                }
                ui.end_row();
                if filter {
                    for (name, value, min, max, step) in [
                        ("차단 주파수 (Hz)", &mut t.cutoff_hz, 20., 24000., 30.),
                        ("공진 Q", &mut t.q, 0.1, 12., 0.02),
                        ("초기 스윕 (oct)", &mut t.sweep_octaves, -8., 8., 0.02),
                    ] {
                        ui.label(crate::i18n::tr(name));
                        changed |= ui
                            .add(Number::new(value).range(min..=max).speed(step))
                            .changed();
                        ui.end_row();
                    }
                }
            });
        }
    });
    changed
}

fn voice(ui: &mut Ui, p: &mut Patch) -> bool {
    ui.strong(crate::i18n::tr("재생 설정"));
    let mut changed = false;
    Grid::new(ui.id().with("voice")).show(ui, |ui| {
        ui.label(crate::i18n::tr("악기 종류"));
        ComboBox::from_id_salt("family")
            .selected_text(crate::i18n::tr(p.family.label()))
            .show_ui(ui, |ui| {
                for family in [Family::Keys, Family::Drums, Family::Strings, Family::Wind] {
                    changed |= ui
                        .selectable_value(&mut p.family, family, crate::i18n::tr(family.label()))
                        .changed();
                }
            });
        ui.end_row();
        ui.label(crate::i18n::tr("기준음"));
        ui.horizontal(|ui| {
            changed |= ui.add(Number::new(&mut p.root).range(0..=127)).changed();
            ui.monospace(note_name(p.root));
        });
        ui.end_row();
        ui.label(crate::i18n::tr("재생 방식"));
        let modes = [
            (PlayMode::OneShot, "한 번"),
            (PlayMode::Gate, "키 유지"),
            (PlayMode::Loop, "시작 · 반복 · 끝"),
        ];
        let label = modes.iter().find(|(mode, _)| *mode == p.mode).unwrap().1;
        ComboBox::from_id_salt("play-mode")
            .selected_text(crate::i18n::tr(label))
            .show_ui(ui, |ui| {
                for (mode, label) in modes {
                    changed |= ui
                        .selectable_value(&mut p.mode, mode, crate::i18n::tr(label))
                        .changed();
                }
            });
        ui.end_row();
    });
    changed
}

fn envelope(ui: &mut Ui, p: &mut Patch) -> bool {
    ui.strong(crate::i18n::tr("음량과 엔벌로프"));
    let mut changed = false;
    ui.spacing_mut().slider_width = (ui.available_width() - 130.).clamp(44., 110.);
    Grid::new(ui.id().with("envelope")).show(ui, |ui| {
        ui.label(crate::i18n::tr("음량"));
        changed |= ui.add(Number::slider(&mut p.gain, 0.0..=2.)).changed();
        ui.end_row();
        ui.label(crate::i18n::tr("기본 음 볼륨"));
        changed |= ui
            .add(Number::slider(&mut p.default_level, 0.0..=1.))
            .on_hover_text(crate::i18n::tr("곡의 음 볼륨 명령으로 바꿀 수 있는 초기값"))
            .changed();
        ui.end_row();
        ui.label(crate::i18n::tr("어택"));
        changed |= ui
            .add(
                Number::new(&mut p.attack)
                    .speed(0.005)
                    .range(0.0..=3.)
                    .suffix(" s"),
            )
            .changed();
        ui.end_row();
    });
    let mut fade = p.fades_on_release();
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(&mut fade, crate::i18n::tr("키를 놓으면 페이드아웃"))
            .changed()
        {
            p.fade_on_release = Some(fade);
            changed = true;
        }
        if ui
            .add_enabled(
                fade,
                Number::new(&mut p.release)
                    .speed(0.01)
                    .range(0.0..=5.)
                    .prefix(crate::i18n::tr("페이드 시간 "))
                    .suffix(" s"),
            )
            .changed()
        {
            p.fade_on_release = Some(true);
            changed = true;
        }
    });
    changed
}
