use super::buttons::{BUTTON_ROW_HEIGHT, Icon, button, transport_capsule};
use super::{App, analyzer, meters};
use crate::ui_theme::{AMBER, Appearance, Palette};
use eframe::egui::*;
use std::{sync::atomic::Ordering, time::Duration};

const CLOCK_HEIGHT: f32 = 19.;
const MIN_METER_HEIGHT: f32 = 52.;
const CHANNEL_HEIGHT: f32 = 18.;

pub(super) fn show(app: &mut App, ui: &mut Ui) {
    let (position, playing, cursor, seconds, lyric_time) = if let Some(job) = &app.seeking {
        let pos = job.target.position;
        (pos, job.target.playing, pos, job.seconds, Some(job.seconds))
    } else {
        app.song
            .lock()
            .unwrap()
            .as_ref()
            .map_or((0., false, 0., (0., 0.), None), |p| {
                let mut pos = p.position();
                let mut cursor = p.timeline_position(&mut app.overview);
                let mut seconds = p.seconds();
                let mut playing = p.playing();
                if let Some(output) = &app.output {
                    let q = output.renderer.shared.queue.lock().unwrap();
                    playing = q.playing(playing);
                    if let Some(audible) = q.cursor() {
                        pos = audible.position;
                        seconds.0 = audible.seconds;
                        if app.overview.format.is_none() {
                            cursor = pos;
                        }
                    }
                }
                let lyric_time = Some((p.score_seconds(pos), p.score_seconds(app.overview.end)));
                (pos, playing, cursor, seconds, lyric_time)
            })
    };
    let palette = Palette::of(ui);
    let compact = ui.available_height() < 280.;
    CentralPanel::default()
        .frame(
            Frame::new()
                .fill(palette.background)
                .inner_margin(if compact { 5 } else { 10 }),
        )
        .show(ui, |ui| {
            // 자식 위젯의 왼쪽 클릭과 슬라이더 드래그를 그대로 둔다.
            let menu_target = ui.response();
            let secondary = ui.input(|i| i.pointer.button_clicked(PointerButton::Secondary))
                && ui.ctx().memory(|m| m.top_modal_layer().is_none())
                && !app.show_stage;
            Popup::context_menu(&menu_target)
                .open_memory(secondary.then_some(SetOpenCommand::Bool(true)))
                .show(|ui| menu(app, ui));
            if !compact {
                ui.horizontal(|ui| {
                    crate::ui_components::brand_mark(ui);
                    ui.label(RichText::new("AMIGO PLAYER").size(16.).color(palette.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button("•••", |ui| menu(app, ui))
                            .response
                            .on_hover_text(crate::i18n::tr("더 보기"));
                        let label = if ui.visuals().dark_mode { "☾" } else { "☀" };
                        ui.menu_button(RichText::new(label).size(17.), theme_choices)
                            .response
                            .on_hover_text(crate::i18n::tr("보기"));
                    });
                });
                ui.separator();
            }
            // 좁은 창에서는 조작부의 폭을 보장하고 넓은 창에서는 목록을 바닥까지 펼친다.
            let full_side = ui.available_width() >= 760.;
            if full_side {
                app.list_panel(ui);
            }
            if compact {
                ui.spacing_mut().interact_size.y = 20.;
            }
            ui.spacing_mut().item_spacing = vec2(6., 4.);
            let gap = ui.spacing().item_spacing.y;
            let controls =
                CLOCK_HEIGHT + ui.spacing().interact_size.y + BUTTON_ROW_HEIGHT + 2. * gap;
            let height = (ui.available_height() - controls - gap).max(0.);
            let (body, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            let mut content = ui.new_child(UiBuilder::new().max_rect(body));
            let list_only = !full_side && app.playlist_open && content.available_width() < 510.;
            if !full_side {
                app.list_panel(&mut content);
            }
            if !list_only {
                show_visuals(app, &mut content, cursor, playing, lyric_time);
            }
            transport(app, ui, position, playing, seconds);
        });
    ui.ctx()
        .request_repaint_after(Duration::from_millis(if playing { 16 } else { 180 }));
}

fn theme_choices(ui: &mut Ui) {
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        for (tone, name, key) in Appearance::ALL {
            if ui
                .selectable_label(Appearance::current(ui.ctx()) == tone, crate::i18n::tr(key))
                .clicked()
            {
                tone.apply(ui.ctx());
                if let Err(error) = crate::single_instance::directory("player").and_then(|dir| {
                    std::fs::create_dir_all(&dir)?;
                    std::fs::write(dir.join("appearance"), name)
                }) {
                    eprintln!("player appearance: {error}");
                }
                ui.close();
            }
        }
    });
}

fn menu(app: &mut App, ui: &mut Ui) {
    let height = (ui.ctx().content_rect().height() - 32.).max(96.);
    ScrollArea::vertical().max_height(height).show(ui, |ui| {
        if ui
            .add_enabled(
                !app.filename.is_empty(),
                Button::new(crate::i18n::tr("곡 정보")),
            )
            .clicked()
        {
            app.cover = crate::artwork::texture(ui.ctx(), &app.overview.info.cover_png);
            app.show_info = true;
            ui.close();
        }
        if crate::i18n::menu(ui, "player") {
            app.update_title(ui.ctx());
        }
        ui.menu_button(crate::i18n::tr("보기"), theme_choices);
        app.list_menu(ui);
        if ui.button(crate::i18n::tr("앱 정보")).clicked() {
            app.about.open();
            ui.close();
        }
    });
}

fn show_visuals(
    app: &mut App,
    ui: &mut Ui,
    cursor: f64,
    playing: bool,
    lyric_time: Option<(f64, f64)>,
) {
    let gap = ui.spacing().item_spacing.y;
    let palette = Palette::of(ui);
    let count = app.overview.lanes.len();
    let gaps = if count == 0 { 0. } else { gap };
    let available = (ui.available_height() - gaps).max(0.);
    let caption = lyric_time.and_then(|(now, end)| {
        let lyrics = &app.overview.lyrics;
        let current = lyrics.frame(now, end);
        // 시각만 있는 빈 구절은 다음 가사를 숨기는 휴지 구간이다.
        if current.is_some_and(|frame| frame.text().trim().is_empty()) {
            return None;
        }
        let mut job = current.map_or_else(text::LayoutJob::default, |f| {
            let mut job = crate::lyric_text::layout(ui, f);
            for part in &mut job.sections {
                part.format.font_id.size = (ui.available_width() / 37.).clamp(15., 21.);
            }
            job
        });
        job.wrap.max_width = ui.available_width();
        job.halign = Align::Center;
        let index = current.map_or(0, |f| f.index + 1);
        if let Some(next) = lyrics.line(index).filter(|text| !text.trim().is_empty()) {
            let format = TextFormat::simple(TextStyle::Body.resolve(ui.style()), palette.muted);
            if !job.text.is_empty() {
                job.append("\n", 0., format.clone());
            }
            job.append(next, 0., format);
        }
        (!job.text.is_empty()).then(|| ui.fonts_mut(|fonts| fonts.layout_job(job)))
    });
    let min_meter = MIN_METER_HEIGHT.min(available * 0.50);
    let caption_limit = (available * 0.38).min((available - min_meter - gap).max(0.));
    if let Some(galley) = &caption {
        app.lyric_height = app.lyric_height.max(galley.size().y.min(caption_limit));
    }
    // 빈 구절은 글자만 지운다. 이 곡에서 이미 확보한 자리는 간주와 탐색 중에도 유지한다.
    let caption_height = app.lyric_height.min(caption_limit);
    let space = available
        - if caption_height > 0. {
            caption_height + gap
        } else {
            0.
        };
    let channel_height =
        (count as f32 * CHANNEL_HEIGHT).min((space - min_meter.max(space * 0.38)).max(0.));
    let meter = space - channel_height;
    let pcm = *app.monitor.lock().unwrap();
    let rate = app.output.as_ref().map_or(48000, |o| o.rate);
    app.spectrum.update(&pcm, rate);
    ui.columns(2, |col| {
        meters::waveform(&mut col[0], meter, &analyzer::waveform(&pcm));
        meters::spectrum(&mut col[1], meter, &app.spectrum);
    });
    if count > 0 {
        timeline(app, ui, cursor, playing, channel_height);
    }
    if caption_height > 0. {
        ScrollArea::vertical()
            .id_salt("current-lyrics")
            .max_height(caption_height)
            .min_scrolled_height(0.)
            .auto_shrink([false, false])
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                if let Some(galley) = caption {
                    ui.vertical_centered(|ui| ui.label(galley));
                }
            });
    }
}

fn timeline(app: &mut App, ui: &mut Ui, beat: f64, playing: bool, height: f32) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let palette = Palette::of(ui);
    let p = ui.painter_at(r);
    p.rect_filled(r, 7, palette.canvas(ui.visuals().dark_mode));
    let span = app.overview.span.max(1.);
    let pixel = 1. / ui.ctx().pixels_per_point();
    let step = r.height() / app.overview.lanes.len().max(1) as f32;
    let x = |time: f64| r.center().x + ((time - beat) / span) as f32 * r.width();
    let mut gpu = crate::acceleration::Batch::new(&p, r);
    let mut block = |rect: Rect, radius: u8, color: Color32| {
        if let Some(batch) = &mut gpu {
            batch.rect(rect, radius as f32, color);
        } else if radius == 0 {
            p.hline(rect.x_range(), rect.center().y, Stroke::new(pixel, color));
        } else {
            p.rect_filled(rect, radius, color);
        }
    };
    for (i, lane) in app.overview.lanes.iter().enumerate() {
        let y = r.top() + (i as f32 + 0.5) * step;
        let [red, green, blue] = lane.color;
        let ink = Color32::from_rgb(red, green, blue);
        let ink = if ui.visuals().dark_mode {
            ink
        } else {
            ink.lerp_to_gamma(crate::ui_theme::PLUM, 0.34)
        };
        block(
            Rect::from_center_size(pos2(r.center().x, y), vec2(r.width(), pixel)),
            0,
            ink.gamma_multiply(0.38),
        );
        let h = (5. * pixel).min(step);
        for &(start, end, _) in lane.visible(beat - span / 2., beat + span / 2.) {
            let left = x(start);
            let rect = Rect::from_min_max(
                pos2(left, y - h / 2.),
                pos2(x(end).max(left + 3. * pixel), y + h / 2.),
            )
            .intersect(r);
            if !rect.is_positive() {
                continue;
            }
            let active = playing && start <= beat && beat < end;
            if active {
                block(rect.expand(2. * pixel), 2, ink.gamma_multiply(0.32));
            }
            block(
                rect,
                1,
                if active {
                    ink.lerp_to_gamma(palette.text, 0.65)
                } else {
                    ink
                },
            );
        }
    }
    if let Some(batch) = gpu {
        p.add(batch.shape());
    }
    p.vline(
        r.center().x,
        r.y_range(),
        Stroke::new(pixel, palette.text.gamma_multiply(0.8)),
    );
    let tip = r.center_top();
    p.add(Shape::convex_polygon(
        vec![tip - vec2(5., 0.), tip + vec2(5., 0.), tip + vec2(0., 6.)],
        palette.text,
        Stroke::NONE,
    ));
    if let Some(pos) = response.hover_pos() {
        let i = ((pos.y - r.top()) / step) as usize;
        if let Some(lane) = app.overview.lanes.get(i) {
            if response.clicked() {
                app.selected = i;
                if app.overview.format.is_none() {
                    app.show_stage = true;
                }
            }
            let note = lane
                .visible(beat - span / 2., beat + span / 2.)
                .iter()
                .find(|&&(a, b, _)| pos.x >= x(a) && pos.x <= x(b).max(x(a) + 3. * pixel));
            let mut tip = format!("{:02} · {}  {}", i + 1, lane.name, lane.patch);
            if let Some(&(_, _, key)) = note {
                tip.push_str(&format!(" · {}", amm_runtime::project::note_name(key)));
            }
            if app.overview.format.is_none() {
                tip.push('\n');
                tip.push_str(crate::i18n::tr("채널 공간 배치"));
            }
            response.on_hover_text_at_pointer(tip);
        }
    }
}
pub(super) fn time(sec: f64) -> String {
    if !sec.is_finite() {
        return "∞".into();
    }
    let t = sec.max(0.).floor() as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{}:{:02}", t / 60, t % 60)
    }
}
pub(super) fn pick_files(app: &mut App, play: bool) {
    let modules = super::openmpt::extensions();
    let mut all = vec!["amm", "aml", "mid", "midi"];
    all.extend(modules.iter().map(String::as_str));
    let mut dlg = rfd::FileDialog::new()
        .add_filter(crate::i18n::tr("재생 가능한 음악"), &all)
        .add_filter("MIDI", &["mid", "midi"]);
    if !modules.is_empty() {
        dlg = dlg.add_filter(crate::i18n::tr("트래커 모듈"), &modules);
    }
    if let Some(paths) = dlg
        .add_filter(crate::i18n::tr("모든 파일"), &["*"])
        .pick_files()
    {
        app.add_files(paths, usize::MAX, play);
    }
}

pub(super) fn playlist_folder(app: &mut App, ctx: &Context) {
    let Some(file) = &app.playlist_folder else {
        return;
    };
    let mut choose = false;
    let close = crate::dialogs::modal(ctx, "playlist-song-folder", |ui| {
        ui.set_max_width(290.);
        ui.heading(crate::i18n::tr("재생 목록의 폴더 연결"));
        if let Some(name) = file.path.file_name() {
            ui.label(RichText::new(name.to_string_lossy()).strong());
        }
        ui.label(crate::i18n::paragraph(
            ui,
            "재생 목록의 상대 경로를 읽을 수 있도록 원래 .aml 파일이 있는 폴더를 선택하세요.",
        ));
        if app.playlist_folder_mismatch {
            ui.colored_label(
                Palette::of(ui).warning,
                crate::i18n::paragraph(ui, "이 폴더에서 목록에 있는 곡을 찾을 수 없습니다."),
            );
        }
        ui.horizontal(|ui| {
            choose = ui.button(crate::i18n::tr("폴더 선택…")).clicked();
            if ui.button(crate::i18n::tr("취소")).clicked() {
                ui.close();
            }
        });
    });
    if close {
        app.playlist_folder = None;
    } else if choose
        && let Some(folder) = rfd::FileDialog::new()
            .set_title(crate::i18n::tr("재생 목록의 폴더 연결"))
            .pick_folder()
    {
        app.connect_playlist_folder(&folder);
    }
}

// 진단 접두사만 번역한다. 경로, 곡명과 운영체제의 상세 오류는 원문을 유지한다.
pub(super) fn localized_error(reason: &str) -> String {
    match reason.split_once(" · ") {
        Some((key, detail)) => format!("{} · {detail}", crate::i18n::tr(key)),
        None => crate::i18n::tr(reason).into(),
    }
}

fn transport(app: &mut App, ui: &mut Ui, position: f64, playing: bool, (now, total): (f64, f64)) {
    let loaded = app.overview.end > 0.;
    let palette = Palette::of(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), CLOCK_HEIGHT), Sense::hover());
    let clock = format!("{} / {}", time(now), time((total - now).max(0.)));
    let middle = ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        clock,
        FontId::monospace(12.),
        palette.text,
    );
    ui.painter().text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        time(total),
        FontId::monospace(12.),
        palette.muted,
    );
    let title_rect =
        Rect::from_min_max(r.min, pos2((middle.left() - 6.).max(r.left()), r.bottom()));
    let title = &app.overview.title;
    let mut title_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    title_ui
        .add(Label::new(RichText::new(title).strong()).truncate())
        .on_hover_text(format!(
            "{}\n{} · {}",
            title,
            app.filename,
            app.overview
                .format
                .as_deref()
                .unwrap_or(if app.overview.midi { "MIDI" } else { "AMM" })
        ));
    let seekable = loaded && app.overview.end.is_finite();
    let mut value = if seekable { position } else { 0. };
    ui.spacing_mut().slider_width = ui.available_width();
    ui.visuals_mut().selection.bg_fill = if ui.visuals().dark_mode {
        AMBER
    } else {
        palette.accent
    };
    ui.visuals_mut().handle_shape = style::HandleShape::Circle;
    if ui
        .add_enabled(
            seekable,
            Slider::new(
                &mut value,
                0.0..=if seekable { app.overview.end } else { 1. },
            )
            .show_value(false)
            .trailing_fill(true),
        )
        .on_hover_text(crate::i18n::tr("재생 위치"))
        .changed()
    {
        app.seek(value);
    }
    ui.visuals_mut().selection.bg_fill = palette.selected;
    let (r, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), BUTTON_ROW_HEIGHT),
        Sense::hover(),
    );
    let narrow = r.width() < 460.;
    let mut left = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
    );
    left.spacing_mut().item_spacing.x = 3.;
    let error = [app.file_error.as_str(), app.audio_error.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(localized_error)
        .collect::<Vec<_>>()
        .join("\n");
    let hint = if error.is_empty() {
        "곡 열기".into()
    } else {
        format!("{}\n{error}", crate::i18n::tr("곡 열기"))
    };
    if button(
        &mut left,
        if error.is_empty() {
            Icon::Open
        } else {
            Icon::Warning
        },
        &hint,
        if narrow { 22. } else { 28. },
        true,
    ) {
        pick_files(app, true)
    }
    let repeat = app.repeat.load(Ordering::Relaxed);
    let tip = if repeat {
        "한 곡 반복 켜짐"
    } else {
        "한 곡 반복 꺼짐"
    };
    if button(
        &mut left,
        Icon::Repeat(repeat),
        tip,
        if narrow { 22. } else { 28. },
        true,
    ) {
        app.repeat.store(!repeat, Ordering::Relaxed);
        app.list.repeat_all = false;
        app.invalidate_plan();
    }
    let tip = if app.playlist_open {
        "재생 목록 닫기"
    } else {
        "재생 목록 열기"
    };
    if button(
        &mut left,
        Icon::Playlist(app.playlist_open),
        tip,
        if narrow { 22. } else { 28. },
        true,
    ) {
        app.playlist_open = !app.playlist_open;
    }
    if loaded
        && app.overview.format.is_none()
        && button(&mut left, Icon::Stage, "채널 공간 배치", 22., true)
    {
        app.show_stage = true
    }
    // 양쪽 도구 영역을 대칭으로 비워 두면 공간 배치 버튼이 나타나도 재생 버튼이 중앙에 남는다.
    let side = if narrow { 104. } else { 122. };
    let budget = r.width() - 2. * side;
    // 탐색 버튼 네 개가 최소 폭에 도달한 뒤에만 재생 버튼을 줄인다.
    const MIN_NAV_WIDTH: f32 = 18.;
    let primary_width = (budget - 4. * MIN_NAV_WIDTH).clamp(40., BUTTON_ROW_HEIGHT);
    let w = ((budget - primary_width) / 4.).clamp(MIN_NAV_WIDTH, 48.);
    let mid = Rect::from_center_size(r.center(), vec2(4. * w + primary_width, r.height()));
    transport_capsule(ui, mid, primary_width);
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .max_rect(mid)
            .layout(Layout::left_to_right(Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = 0.;
    let unit = if app.overview.format.is_some() {
        "초"
    } else {
        "박"
    };
    if button(&mut buttons, Icon::Start, "처음으로", w, loaded) {
        app.seek(0.);
    }
    if button(
        &mut buttons,
        Icon::Back,
        &format!("{} · 4 {}", crate::i18n::tr("뒤로"), crate::i18n::tr(unit)),
        w,
        loaded,
    ) {
        app.seek(position - 4.);
    }
    if button(
        &mut buttons,
        if playing { Icon::Pause } else { Icon::Play },
        if playing { "일시정지" } else { "재생" },
        primary_width,
        loaded && app.output.is_some(),
    ) {
        app.toggle();
    }
    if button(
        &mut buttons,
        Icon::Forward,
        &format!(
            "{} · 4 {}",
            crate::i18n::tr("앞으로"),
            crate::i18n::tr(unit)
        ),
        w,
        loaded,
    ) {
        app.seek(position + 4.);
    }
    if button(&mut buttons, Icon::End, "끝으로 가기", w, loaded) {
        app.finish_track();
    }
    let mut right = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right.spacing_mut().item_spacing.x = 3.;
    right.spacing_mut().slider_width = if narrow { 44. } else { 70. };
    let vol = crate::volume_slider::show(&mut right, &mut app.volume);
    if vol.changed() {
        app.control(|p| p.volume(app.volume));
    }
    let active = app
        .output
        .as_ref()
        .map(|out| crate::device_output::Settings {
            layout: out.layout,
            rate: out.rate,
            format: out.format,
        });
    let tip = active.map_or_else(
        || crate::i18n::tr("출력 다시 연결").to_owned(),
        |s| format!("{} · {}", crate::i18n::tr("재생 출력 설정"), s.label()),
    );
    if button(
        &mut right,
        Icon::Output,
        &tip,
        if narrow { 32. } else { 42. },
        app.seeking.is_none(),
    ) {
        app.output_dialog
            .open(active, app.output.as_ref().map(|o| &o.streams));
    }
}

impl App {
    pub(super) fn info_dialog(&mut self, ctx: &Context) {
        if !self.show_info {
            return;
        }
        let size = ctx.content_rect().size();
        if crate::dialogs::modal(ctx, "곡 정보", |ui| {
            ui.set_width((size.x - 42.).clamp(180., 440.));
            ScrollArea::vertical()
                .max_height((size.y - 84.).max(72.))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::artwork::cover(ui, self.cover.as_ref(), 76.);
                        ui.vertical(|ui| {
                            ui.strong(crate::i18n::tr("곡 정보"));
                            ui.heading(&self.overview.title);
                            if !self.overview.info.composer.is_empty() {
                                ui.label(&self.overview.info.composer);
                            }
                        });
                    });
                    let info = &self.overview.info;
                    for (label, value) in [("곡 설명", &info.description), ("가사", &info.lyrics)]
                    {
                        if !value.trim().is_empty() {
                            ui.separator();
                            ui.strong(crate::i18n::tr(label));
                            ui.label(value);
                        }
                    }
                    if !info.initial_controls.is_empty() {
                        ui.collapsing(
                            format!(
                                "{} · {}",
                                crate::i18n::tr("시작 곡 제어"),
                                info.initial_controls.len()
                            ),
                            |ui| {
                                for action in &info.initial_controls {
                                    ui.monospace(serde_json::to_string(action).unwrap_or_default());
                                }
                            },
                        );
                    }
                    if info == &Default::default() {
                        ui.weak(crate::i18n::tr("등록된 추가 곡 정보가 없습니다."));
                    }
                });
            if ui.button(crate::i18n::tr("닫기")).clicked() {
                ui.close();
            }
        }) {
            self.show_info = false;
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "opens local audio device"]
fn language_layouts() {
    let ctx = Context::default();
    ctx.set_fonts(crate::fonts::definitions());
    let mut app = App::new(
        #[cfg(target_os = "linux")]
        None,
    );
    app.playlist_open = true;
    crate::i18n::check_layouts(&ctx, &[(480., 280.), (880., 490.)], |ui| show(&mut app, ui));
}
