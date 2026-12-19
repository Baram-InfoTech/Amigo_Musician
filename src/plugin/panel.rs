use crate::app::{Status, Studio};
use crate::formula_input::Number;
use eframe::egui::{self, Ui};
use std::sync::atomic::Ordering::Relaxed;

pub fn show(app: &mut Studio, ui: &mut Ui) {
    let track = app.track;
    ui.weak(crate::i18n::paragraph(
        ui,
        "CLAP은 실행 파일입니다. 신뢰하는 악기나 효과만 여세요.",
    ));
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(app.idle(), egui::Button::new(crate::i18n::tr("CLAP 열기…")))
            .clicked()
            && let Some(path) = app
                .file_dialog
                .clone()
                .add_filter("CLAP", &["clap"])
                .pick_file()
        {
            let rate = if app.audio.rate == 0 {
                48000
            } else {
                app.audio.rate
            };
            app.read_file(
                "CLAP 연결 중".into(),
                move || super::Session::open(path, track, rate),
                |app, result| match result {
                    Ok((s, bridge)) => {
                        app.audio.detach_plugin();
                        app.audio.plugin = Some(s);
                        app.audio.sync_effects(&app.p);
                        let _ = app.audio.previews.send(Some(bridge));
                        app.status =
                            "CLAP 연결 완료 · 프로젝트에 남기려면 채널을 고정하세요.".into();
                    }
                    Err(e) => app.status = Status::Error(e.to_string()),
                },
            );
        }
        if app.audio.plugin.is_some() && ui.button(crate::i18n::tr("연결 해제")).clicked() {
            app.audio.detach_plugin();
            app.audio.sync_effects(&app.p);
        }
    });
    let Some(s) = app.audio.plugin.as_mut() else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "{:02} · {} · {}",
            s.track + 1,
            s.info.name,
            if s.info.instrument {
                "악기"
            } else {
                "효과"
            }
        ));
        if app.audio.layout == Some(amm_runtime::spatial::Layout::Stereo) {
            let mut enabled = !s.bypass.load(Relaxed);
            if ui
                .checkbox(&mut enabled, crate::i18n::tr("실시간 듣기"))
                .changed()
            {
                s.bypass.store(!enabled, Relaxed);
            }
            ui.weak(format!(
                "미리듣기 지연 {:.1} ms",
                1000. * (super::session::BUFFER_FRAMES + s.info.latency) as f64 / s.rate as f64
            ));
            let drops = s.misses.load(Relaxed);
            if drops > 0 {
                ui.weak(format!("버퍼 부족 {drops}회"));
            }
        } else {
            ui.weak(crate::i18n::paragraph(
                ui,
                "스테레오 출력에서 실시간 듣기 가능",
            ));
        }
        if s.info.floating && ui.button(crate::i18n::tr("플러그인 창")).clicked() {
            s.editor();
        }
    });
    ui.weak(format!(
        "고정 시 지연 {}프레임 보상 · 잔향 {:.2}초",
        s.info.latency,
        s.info.tail as f64 / s.rate as f64
    ));
    if s.track != track {
        ui.weak(format!(
            "설정을 고정하려면 채널 {:02}을 선택하세요.",
            s.track + 1
        ));
    }
    if !s.info.params.is_empty() {
        ui.collapsing(format!("매개변수 · {}개", s.info.params.len()), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut s.filter)
                    .hint_text(crate::i18n::tr("이름으로 찾기"))
                    .desired_width(160.),
            );
            let query = s.filter.to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(164.)
                .show(ui, |ui| {
                    for i in 0..s.info.params.len() {
                        let a = &mut s.info.params[i];
                        if !query.is_empty() && !a.name.to_lowercase().contains(&query) {
                            continue;
                        }
                        let response = ui
                            .push_id(a.id, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    let mut slider = Number::slider(&mut a.value, a.min..=a.max);
                                    if a.stepped {
                                        slider = slider.integer();
                                    }
                                    let changed = ui.add(slider).changed();
                                    ui.label(&a.name);
                                    changed
                                })
                                .inner
                            })
                            .inner;
                        let (id, v) = (a.id, a.value);
                        if response {
                            s.set(id, v);
                        }
                    }
                });
        });
    }
}
