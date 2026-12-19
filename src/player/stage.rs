use super::{App, Playback};
use amm_runtime::spatial::LISTENER;
use eframe::egui::*;

pub(super) fn show(app: &mut App, ctx: &Context) {
    let mut open = true;
    Window::new(crate::i18n::tr("채널 공간 배치"))
        .id(Id::new("player_stage"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .vscroll(true)
        .max_height((ctx.content_rect().height() - 55.).max(180.))
        .default_width(295.)
        .show(ctx, |ui| {
            ComboBox::from_id_salt("stage_track")
                .width(ui.available_width().min(290.))
                .selected_text(&app.overview.lanes[app.selected].name)
                .show_ui(ui, |ui| {
                    for (i, lane) in app.overview.lanes.iter().enumerate() {
                        ui.selectable_value(&mut app.selected, i, &lane.name);
                    }
                });
            let lane = &app.overview.lanes[app.selected];
            ui.weak(&lane.patch);
            let (positions, automated, fixed) = {
                let song = app.song.lock().unwrap();
                let Some(Playback::Sequence(p)) = song.as_ref() else {
                    return;
                };
                let beat = app
                    .output
                    .as_ref()
                    .and_then(|out| {
                        out.renderer
                            .shared
                            .queue
                            .lock()
                            .unwrap()
                            .cursor()
                            .map(|c| c.position)
                    })
                    .unwrap_or_else(|| p.position());
                let points: Vec<_> = (0..app.overview.lanes.len())
                    .map(|i| p.channel_position_at(i, beat))
                    .collect();
                (
                    points,
                    p.has_position_automation(app.selected),
                    p.position_override(app.selected).is_some(),
                )
            };
            if automated {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(if fixed {
                        crate::i18n::tr("수동 고정 · 현재 곡에서만 적용")
                    } else {
                        crate::i18n::tr("곡의 위치 명령을 따라가는 중")
                    });
                    if fixed && ui.button(crate::i18n::tr("자동 배치로 복귀")).clicked() {
                        app.control(|p| {
                            if let Playback::Sequence(p) = p {
                                p.set_position_override(app.selected, None);
                            }
                        });
                    }
                });
            }
            let mut next = positions[app.selected];
            if crate::spatial_editor::edit(ui, app.selected, &mut next, positions.into_iter()) {
                app.control(|p| {
                    if let Playback::Sequence(p) = p {
                        if automated {
                            p.set_position_override(app.selected, Some(next.unwrap_or(LISTENER)));
                        } else {
                            p.set_position(app.selected, next);
                        }
                    }
                });
            }
            if ui
                .button(crate::i18n::tr("배치를 포함한 곡 저장…"))
                .on_hover_text(crate::i18n::tr(
                    "기본 채널 배치와 곡의 위치 명령을 사본에 저장합니다.",
                ))
                .clicked()
            {
                app.save_copy();
            }
        });
    app.show_stage = open;
}
