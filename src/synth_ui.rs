//! 악기 목록에서 새 발진기를 추가하고 기존 악기 패널 안에서 소리를 만든다.
use crate::{app::Studio, formula_input::Number, i18n::tr, ui_theme::Palette};
use amm_runtime::synth::{Engine, Synth};
use eframe::egui::{self, Ui};
const TYPES: [(Engine, &str); 3] = [
    (Engine::Analog, "아날로그"),
    (Engine::Fm, "FM"),
    (Engine::Wavetable, "웨이브테이블"),
];

pub fn add(app: &mut Studio, ui: &mut Ui) {
    ui.menu_button(format!("＋ {}", tr("신디사이저")), |ui| {
        for (engine, label) in TYPES {
            if ui.button(tr(label)).clicked() {
                let name = format!("{} {}", tr(label), app.p.patches.len() + 1);
                app.patch = Synth::new(engine).add(&mut app.p, &name);
                app.history.mark_assets("악기 추가");
                app.dirty = true;
                ui.close();
            }
        }
    });
}
fn dial(ui: &mut Ui, label: &str, v: &mut f32, min: f32, max: f32, unit: &str) {
    ui.label(tr(label));
    ui.add(
        Number::new(v)
            .range(min..=max)
            .speed(((max - min) * 0.003) as f64)
            .suffix(unit),
    );
}
pub fn panel(app: &mut Studio, ui: &mut Ui, id: usize) {
    let mut s = app.p.patches[id].synth.unwrap();
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("신디사이저"));
        for (kind, label) in TYPES {
            ui.selectable_value(&mut s.engine, kind, tr(label));
        }
    });
    ui.horizontal_wrapped(|ui| match s.engine {
        Engine::Analog => {
            dial(ui, "PW", &mut s.width, 0.05, 0.95, "");
            dial(ui, "Detune", &mut s.detune, -50., 50., " ct");
        }
        Engine::Fm => {
            dial(ui, "비율", &mut s.ratio, 0.125, 16., ":1");
            dial(ui, "Index", &mut s.index, 0., 12., "");
        }
        Engine::Wavetable => {
            let sample = &app.p.samples[app.p.patches[id].sample];
            ui.weak(format!(
                "01 → 02 → 03 → 04   ·  4 × {}",
                sample.frames() / 4
            ));
            if ui.button(tr("음원 교체…")).clicked()
                && let Some(path) = app.sample_dialog().pick_file()
            {
                app.read_file(
                    tr("음원 읽는 중").to_string(),
                    move || crate::sample_import::read(&path),
                    move |app, result| match result {
                        Ok(sample) if sample.frames() >= 8 && sample.frames().is_multiple_of(4) => {
                            let n = sample.frames();
                            let synth = app.p.patches[id].synth;
                            app.p.replace_sample(id, sample);
                            let patch = &mut app.p.patches[id];
                            patch.synth = synth;
                            patch.points = [0, 0, n, n];
                            app.history.mark_assets("샘플 교체");
                            app.dirty = true;
                        }
                        Ok(_) => {
                            app.status =
                                crate::app::Status::Error("Wavetable · PCM = 4 × N (N ≥ 2)".into())
                        }
                        Err(e) => app.status = crate::app::Status::Error(e.to_string()),
                    },
                );
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("음색"));
        dial(ui, "시작", &mut s.start, 0., 1., "");
        dial(ui, "종료", &mut s.end, 0., 1., "");
        dial(ui, "시간", &mut s.seconds, 0.001, 30., " s");
        crate::command_ui::curve_picker(ui, &mut s.curve);
    });
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 54.), egui::Sense::hover());
    let pal = Palette::of(ui);
    let pen = ui.painter_at(r);
    pen.rect_filled(r, 5., pal.background);
    let line = (0..=100)
        .map(|i| {
            let x = i as f32 / 100.;
            egui::pos2(
                r.left() + x * r.width(),
                r.bottom() - 4. - (r.height() - 8.) * s.position(s.seconds * x),
            )
        })
        .collect();
    pen.add(egui::Shape::line(line, (1.8, pal.accent)));
    if Some(s) != app.p.patches[id].synth {
        app.p.patches[id].synth = Some(s);
        app.history.mark_assets("악기 설정 변경");
        app.dirty = true;
    }
    let p = &mut app.p.patches[id];
    ui.horizontal_wrapped(|ui| {
        let old = (p.attack, p.release, p.gain);
        dial(ui, "어택", &mut p.attack, 0., 4., " s");
        dial(ui, "릴리스", &mut p.release, 0., 8., " s");
        dial(ui, "게인", &mut p.gain, 0., 2., "");
        if old != (p.attack, p.release, p.gain) {
            app.history.mark_assets("악기 설정 변경");
            app.dirty = true;
        }
    });
    if crate::patch_ui::instrument_tone(ui, p) {
        app.history.mark_assets("악기 설정 변경");
        app.dirty = true;
    }
}
