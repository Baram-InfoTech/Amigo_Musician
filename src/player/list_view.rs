use super::{
    App, Playback,
    buttons::{HEADER_BUTTON_SIZE, Icon, header_button},
    playlist,
};
use amm_runtime::spatial::Layout as AudioLayout;
use eframe::egui::*;
use std::{path::PathBuf, sync::mpsc};

struct SongDrag(u64);

pub(super) struct Inspection {
    index: usize,
    id: u64,
    size: Option<u64>,
    meta: Option<(String, f64)>,
}

impl App {
    fn insertion_index(&self, y: f32) -> usize {
        self.rows
            .iter()
            .find(|(_, r)| y < r.center().y)
            .map(|r| r.0)
            .or_else(|| self.rows.last().map(|r| r.0 + 1))
            .unwrap_or(self.list.entries.len())
    }

    pub(super) fn drop_files(&mut self, paths: Vec<PathBuf>, pos: Option<Pos2>) {
        let inside = pos.filter(|p| self.list_rect.contains(*p));
        let index = inside.map_or(self.list.entries.len(), |p| self.insertion_index(p.y));
        self.add_files(paths, index, inside.is_none());
    }
    fn remove_entry(&mut self, index: usize) {
        let id = self.list.remove(index);
        self.invalidate_plan();
        if self.wanted.is_some_and(|w| w.0 == id) {
            self.wanted = None;
        }
        if self.list.current == Some(id) {
            self.clear_playback();
            self.list.current = None;
            if let Some(next) = self.list.entries.get(index).or(self.list.entries.first()) {
                self.wanted = Some((next.id, false));
                self.finished = false;
            }
        }
    }
    pub(super) fn inspect_entries(&mut self) {
        if let Some(rx) = &self.inspection {
            match rx.try_recv() {
                Ok(Inspection {
                    index,
                    id,
                    size,
                    meta,
                }) => {
                    if let Some(e) = self.list.probe_entry(index, id) {
                        e.size = size;
                        if let Some((title, duration)) = meta {
                            e.title = title;
                            e.duration = Some(duration);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => {}
            }
            self.inspection = None;
        }
        if let Some((index, id, path)) = self.list.next_probe() {
            let (tx, rx) = mpsc::channel();
            self.inspection = Some(rx);
            let probe = self.list.entries.len() > 1 && !self.wanted.is_some_and(|w| w.0 == id);
            std::thread::spawn(move || {
                let size = path.metadata().ok().map(|m| m.len());
                let meta = if probe && amm_runtime::project::is_project_path(&path) {
                    std::fs::File::open(&path)
                        .ok()
                        .and_then(|f| amm_runtime::linked::score_summary(f, 48000).ok())
                } else if probe {
                    Playback::open_list_entry(&path, 48000, AudioLayout::Stereo, false)
                        .ok()
                        .map(|(p, v)| (v.title, p.seconds().1))
                } else {
                    None
                };
                let _ = tx.send(Inspection {
                    index,
                    id,
                    size,
                    meta,
                });
            });
        }
    }
    pub(super) fn list_menu(&mut self, ui: &mut Ui) {
        if self.wayland_window_menu() {
            if ui
                .button(crate::i18n::tr("항상 위 · 창 메뉴…"))
                .on_hover_text(crate::i18n::tr(
                    "창 메뉴에서 다른 창 위에 유지를 선택하세요",
                ))
                .clicked()
            {
                self.window_menu_pos = ui.ctx().pointer_latest_pos();
                ui.close();
            }
        } else if ui
            .checkbox(&mut self.pinned, crate::i18n::tr("항상 위"))
            .changed()
        {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::WindowLevel(if self.pinned {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }));
        }
        if ui
            .checkbox(&mut self.list.repeat_all, crate::i18n::tr("전체 목록 반복"))
            .changed()
        {
            self.list_repeat_changed();
        }
        if ui
            .checkbox(&mut self.list.shuffle, crate::i18n::tr("순서 섞기"))
            .changed()
        {
            self.invalidate_plan();
        }
        if self.list.entries.len() == 1 && ui.button(crate::i18n::tr("곡 제거")).clicked() {
            self.remove_entry(0);
            ui.close();
        }
        if ui.button(crate::i18n::tr("곡 추가…")).clicked() {
            super::view::pick_files(self, false);
            ui.close();
        }
        if ui
            .add_enabled(
                self.saving.is_none() && !self.list.entries.is_empty(),
                Button::new(crate::i18n::tr("목록 저장…")),
            )
            .clicked()
        {
            if let Some(mut path) = rfd::FileDialog::new()
                .add_filter(crate::i18n::tr("재생 목록"), &["aml"])
                .set_file_name("playlist.aml")
                .save_file()
            {
                if path.extension().is_none() {
                    path.set_extension("aml");
                }
                let paths = self.list.paths();
                self.save_async(move || playlist::save(&path, &paths));
            }
            ui.close();
        }
    }
    fn list_repeat_changed(&mut self) {
        if self.list.repeat_all {
            self.repeat
                .store(false, std::sync::atomic::Ordering::Relaxed);
        }
        self.invalidate_plan();
    }
    pub(super) fn list_panel(&mut self, ui: &mut Ui) {
        self.rows.clear();
        self.list_rect = Rect::NOTHING;
        if !self.playlist_open {
            return;
        }
        let width = ui.available_width();
        if width < 510. {
            self.playlist_contents(ui);
            return;
        }
        let limit = if width >= 760. {
            (width - 470.).min(width * 0.46)
        } else {
            width * 0.53
        };
        Panel::right("player_playlist")
            .default_size((width * 0.34).min(390.))
            .size_range((width * 0.30).clamp(214., 320.).min(limit)..=limit)
            .resizable(true)
            .show(ui, |ui| self.playlist_contents(ui));
    }

    fn playlist_contents(&mut self, ui: &mut Ui) {
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), HEADER_BUTTON_SIZE),
            Layout::left_to_right(Align::Center),
            |ui| {
                let title = crate::i18n::tr("재생 목록");
                let space = (ui.available_width()
                    - 3. * (HEADER_BUTTON_SIZE + ui.spacing().item_spacing.x))
                    .max(1.);
                ui.allocate_ui_with_layout(
                    vec2(space, HEADER_BUTTON_SIZE),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(space);
                        ui.add(Label::new(RichText::new(title).strong()).truncate())
                            .on_hover_text(title);
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if header_button(ui, Icon::Add, "곡 추가") {
                        super::view::pick_files(self, false);
                    }
                    if header_button(ui, Icon::Shuffle(self.list.shuffle), "순서 섞기") {
                        self.list.shuffle = !self.list.shuffle;
                        self.invalidate_plan();
                    }
                    if header_button(ui, Icon::Repeat(self.list.repeat_all), "전체 목록 반복")
                    {
                        self.list.repeat_all = !self.list.repeat_all;
                        self.list_repeat_changed();
                    }
                });
            },
        );
        ui.separator();
        self.list_rect = ui.available_rect_before_wrap();
        if self.list.entries.is_empty() {
            ui.weak(crate::i18n::tr("곡을 여기에 놓으세요"));
            return;
        }

        let mut select = None;
        let mut remove = None;
        let line_height = ui.text_style_height(&TextStyle::Body);
        let row_height = 3. * line_height + 16.;
        ScrollArea::vertical()
            .id_salt("songs")
            .auto_shrink([false, false])
            .show_rows(ui, row_height, self.list.entries.len(), |ui, range| {
                for i in range {
                    let entry = &self.list.entries[i];
                    let (_, rect) = ui.allocate_space(vec2(ui.available_width(), row_height));
                    let response = ui.interact(
                        rect,
                        ui.make_persistent_id(("playlist_song", entry.id)),
                        Sense::click_and_drag(),
                    );
                    response.dnd_set_drag_payload(SongDrag(entry.id));
                    let active = self.list.current == Some(entry.id);
                    let name = entry.path.file_name().unwrap_or_default().to_string_lossy();
                    response.widget_info(|| {
                        WidgetInfo::selected(WidgetType::SelectableLabel, true, active, &*name)
                    });
                    if active || response.hovered() || response.dragged() {
                        let fill = if active {
                            ui.visuals().selection.bg_fill
                        } else {
                            ui.visuals().widgets.hovered.bg_fill
                        };
                        ui.painter().rect_filled(rect, 6, fill);
                        if active {
                            ui.painter().vline(
                                rect.left() + 2.,
                                rect.top() + 5. ..=rect.bottom() - 5.,
                                (3., crate::ui_theme::Palette::of(ui).accent),
                            );
                        }
                    }
                    if response.clicked() {
                        select = Some(entry.id);
                    }
                    response.on_hover_text(entry.path.display().to_string());
                    let mut row = ui.new_child(
                        UiBuilder::new()
                            .id_salt(entry.id)
                            .max_rect(rect.shrink2(vec2(9., 4.))),
                    );
                    row.style_mut().interaction.selectable_labels = false;
                    row.spacing_mut().item_spacing.y = 0.;
                    row.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .small_button("−")
                                .on_hover_text(crate::i18n::tr("목록에서 제거"))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                            if let Some(reason) = &entry.error {
                                ui.label(
                                    RichText::new("⚠")
                                        .color(crate::ui_theme::Palette::of(ui).warning),
                                )
                                .on_hover_text(super::view::localized_error(reason));
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(
                                    Label::new(
                                        RichText::new(if entry.title.is_empty() {
                                            name.as_ref()
                                        } else {
                                            entry.title.as_str()
                                        })
                                        .strong(),
                                    )
                                    .truncate(),
                                );
                            });
                        });
                    });
                    row.add(Label::new(RichText::new(name.as_ref()).weak()).truncate())
                        .on_hover_text(name.as_ref());
                    let duration = entry
                        .duration
                        .map(super::view::time)
                        .unwrap_or_else(|| "—".into());
                    let size = entry
                        .size
                        .map(|b| match b {
                            0..1024 => format!("{b} B"),
                            1024..1048576 => format!("{:.1} KiB", b as f64 / 1024.),
                            _ => format!("{:.1} MiB", b as f64 / 1048576.),
                        })
                        .unwrap_or_else(|| "—".into());
                    row.weak(format!("{duration}   ·   {size}"));
                    if rect.intersects(ui.clip_rect()) {
                        self.rows.push((i, rect));
                    }
                }
                self.reorder_drop_zone(ui);
            });
        if let Some(id) = select {
            self.select(id);
        }
        if let Some(i) = remove {
            self.remove_entry(i);
        }
    }

    fn reorder_drop_zone(&mut self, ui: &Ui) {
        let viewport = ui.clip_rect().intersect(self.list_rect);
        if viewport.height() < 2. {
            return;
        }
        let target = ui.interact(viewport, ui.id().with("playlist_drop"), Sense::hover());
        let Some(pos) = ui
            .ctx()
            .pointer_latest_pos()
            .filter(|p| viewport.contains(*p))
        else {
            return;
        };
        if target.dnd_hover_payload::<SongDrag>().is_none() {
            return;
        }

        let before = self.insertion_index(pos.y);
        let line_y = self
            .rows
            .iter()
            .find(|(index, _)| *index == before)
            .map(|(_, rect)| rect.top())
            .or_else(|| self.rows.last().map(|(_, rect)| rect.bottom()))
            .unwrap_or(pos.y)
            .clamp(viewport.top() + 1., viewport.bottom() - 1.);
        ui.painter().hline(
            viewport.x_range(),
            line_y,
            Stroke::new(2., ui.visuals().selection.stroke.color),
        );

        if let Some(drag) = target.dnd_release_payload::<SongDrag>() {
            if self.list.move_before(drag.0, before) {
                self.invalidate_plan();
            }
        } else {
            // 목록이 화면보다 길면 가장자리에 머무르는 동안 스크롤한다.
            let edge = (viewport.height() * 0.25).min(28.);
            let top = (viewport.top() + edge - pos.y).max(0.);
            let bottom = (pos.y - (viewport.bottom() - edge)).max(0.);
            if top > 0. || bottom > 0. {
                ui.scroll_with_delta(vec2(0., (top - bottom) * ui.input(|i| i.stable_dt) * 16.));
                ui.ctx().request_repaint();
            }
        }
    }
}
