use super::*;
use crate::formula_input::Number;
use crate::{
    layout::Panel,
    ui_components::{badge, status_dot, surface},
    ui_theme::{self, AMBER, Appearance, PLUM, Palette},
};
use eframe::egui::{Align, Button, Frame, Layout, Margin, RichText};
use egui_dock::{DockArea, Node, NodeIndex, TabViewer};
use shortcuts::midi::Action as Cmd;

// 화면 순서와 저장된 모드 번호가 서로 다르므로 버튼과 단축키가 한 표를 사용한다.
const MODES: [(usize, &str, Cmd); 11] = [
    (0, "악기", Cmd::Instruments),
    (layout::SONG_MODE, "곡 정보", Cmd::SongInfo),
    (1, "연주", Cmd::Perform),
    (2, "기록", Cmd::EditNotes),
    (layout::ARRANGE_MODE, "편곡", Cmd::Arrange),
    (layout::LIVE_MODE, "라이브", Cmd::Live),
    (layout::VOCAL_MODE, "보컬", Cmd::Vocal),
    (layout::LIBRARY_MODE, "라이브러리", Cmd::Library),
    (layout::SCORE_MODE, "악보", Cmd::Score),
    (layout::MIX_MODE, "믹서", Cmd::Mixer),
    (layout::SPACE_MODE, "공간 설정", Cmd::SpaceView),
];

fn mode_width(ui: &Ui, label: &str) -> f32 {
    let text = ui.painter().layout_no_wrap(
        crate::i18n::tr(label).into(),
        egui::TextStyle::Button.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    (text.size().x + 42.).max(84.)
}

fn sidebar_width(ui: &Ui) -> f32 {
    MODES
        .iter()
        .map(|(_, s, _)| mode_width(ui, s) + 10.)
        .fold(108., f32::max)
        .min(196.)
}

impl Studio {
    pub(super) fn workspace_ui(&mut self, ui: &mut Ui) {
        let wide = ui.available_width() >= 960.;
        let palette = Palette::of(ui);
        ui.painter()
            .rect_filled(ui.available_rect_before_wrap(), 0., palette.background);
        egui::Panel::top("menu-bar")
            .frame(surface(ui))
            .show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status")
            .frame(surface(ui))
            .show(ui, |ui| self.status_bar(ui));
        let rail = if wide { sidebar_width(ui) } else { 52. };
        egui::Panel::left("mode-sidebar")
            .exact_size(rail)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(palette.background)
                    .inner_margin(Margin::symmetric(6, 10)),
            )
            .show(ui, |ui| {
                ui.add_space(if ui.available_height() > 435. {
                    36.
                } else {
                    0.
                });
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| self.mode_buttons(ui, wide));
            });
        egui::Panel::top("project-header")
            .frame(
                Frame::NONE
                    .fill(palette.surface)
                    .inner_margin(Margin::symmetric(ui_theme::PAD, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.mode == 0 {
                        let instruments = self.p.patches.iter().filter(|p| !p.auxiliary).count();
                        ui.weak(format!("{} · {instruments}", crate::i18n::tr("악기")));
                    }
                    self.transport_bar(ui);
                    if self.mode == 1 {
                        self.rhythm_bar(ui);
                    }
                });
            });
        if self.mode == layout::LIBRARY_MODE {
            egui::CentralPanel::default()
                .frame(surface(ui))
                .show(ui, |ui| crate::library::ui(self, ui));
        } else if self.mode == layout::VOCAL_MODE {
            egui::CentralPanel::default()
                .frame(surface(ui))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| crate::vocal::ui(self, ui))
                });
        } else if self.mode == layout::LIVE_MODE {
            egui::CentralPanel::default()
                .frame(surface(ui))
                .show(ui, |ui| crate::live::ui(self, ui));
        } else if self.mode == layout::ARRANGE_MODE {
            egui::CentralPanel::default()
                .frame(surface(ui))
                .show(ui, |ui| crate::arrange::show(self, ui));
        } else {
            self.dock_content(ui);
        }
    }

    fn mode_buttons(&mut self, ui: &mut Ui, wide: bool) {
        for (i, title, command) in MODES {
            let enabled = self.idle() && !self.layout_edit;
            let selected = self.mode == i;
            let clicked = ui
                .add_enabled_ui(enabled, |ui| {
                    let id = ui.id().with(("mode-icon", i));
                    let icon = egui::Atom::custom(id, egui::Vec2::splat(20.));
                    let label = crate::i18n::tr(title);
                    let color = if selected { PLUM } else { Palette::of(ui).text };
                    let button = if wide {
                        Button::new((icon, RichText::new(label).color(color).strong()))
                    } else {
                        Button::new(icon)
                    };
                    let button = if selected {
                        button.fill(AMBER).stroke(egui::Stroke::NONE)
                    } else {
                        button.frame_when_inactive(false)
                    };
                    let button = button
                        .corner_radius(8)
                        .min_size(egui::vec2(ui.available_width(), 40.))
                        .atom_ui(ui);
                    if let Some(rect) = button.rect(id) {
                        crate::mode_icons::paint(ui.painter(), rect, i, color);
                    }
                    button.response.clone().on_hover_text(label);
                    self.shortcuts.learn_menu(&button.response, command, 0);
                    button.response.clicked()
                })
                .inner;
            if clicked {
                self.switch_workspace(ui, i);
            }
        }
    }

    fn toggle_maximize(ui: &Ui) {
        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }

    fn switch_workspace(&mut self, ui: &Ui, i: usize) -> bool {
        if i == self.mode {
            return true;
        }
        if !self.idle() || self.layout_edit {
            self.status = "재생·녹음과 배치 편집을 마친 뒤 모드를 전환하세요.".into();
            return false;
        }
        if !self.held.is_empty() {
            self.status = "음을 뗀 뒤 모드를 전환하세요".into();
            return false;
        }
        self.sheet = Default::default();
        if i == layout::MIX_MODE || self.mode == layout::MIX_MODE {
            self.audio.meters = if i == layout::MIX_MODE {
                amm_runtime::fx::Meters::new(self.p.tracks.len() + 69)
            } else {
                Default::default()
            };
            self.audio.sync_effects(&self.p);
        }
        self.selection_origin = None;
        if self.mode == layout::ARRANGE_MODE {
            // 다른 모드에서 음표가 재정렬될 수 있으므로 인덱스 선택을 넘기지 않는다.
            self.arrange.clear_selection();
        }
        if self.mode == layout::VOCAL_MODE {
            crate::vocal::leave(self);
        }
        self.mode = i;
        if let Some(view) = self.timeline_views.get_mut(i) {
            view.reveal_cursor(ui);
        }
        true
    }

    // 키보드·MIDI·매크로에서 같은 전환 조건을 검사한다. 실패하면 후속 매크로 동작도 중지한다.
    pub(super) fn workspace_command(&mut self, ui: &Ui, cmd: Cmd) -> Option<bool> {
        if let Some((key, op)) = crate::timeline::arrow_action(cmd) {
            return Some(self.timeline_arrow(ui, key, op));
        }
        match cmd {
            Cmd::Maximize => {
                Self::toggle_maximize(ui);
                Some(true)
            }
            Cmd::CopyBlocks | Cmd::CutBlocks | Cmd::PasteBlocks => {
                Some(self.block_clipboard(ui, cmd))
            }
            _ => MODES
                .iter()
                .find(|(_, _, action)| *action == cmd)
                .map(|&(i, _, _)| self.switch_workspace(ui, i)),
        }
    }

    fn theme_choices(&mut self, ui: &mut Ui, menu: bool) {
        for (tone, name, key) in Appearance::ALL {
            let label = crate::i18n::tr(key);
            let chosen = Appearance::current(ui.ctx()) == tone;
            let response = if menu {
                ui.selectable_label(chosen, label)
            } else {
                use crate::ui_components::Mark;
                let mark = match tone {
                    Appearance::System => Mark::Monitor,
                    Appearance::Dark => Mark::Moon,
                    _ => Mark::Sample(Palette::for_theme(egui::Theme::Light).background),
                };
                crate::ui_components::choice(ui, chosen, label, Some(mark))
            };
            if response.clicked() {
                tone.apply(ui.ctx());
                if let Err(e) = fs::create_dir_all(settings())
                    .and_then(|()| fs::write(settings().join("appearance"), name))
                {
                    self.status = Status::Error(e.to_string());
                }
                if menu {
                    ui.close()
                }
            }
        }
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let slider_width = (width * 0.11).clamp(62., 126.);
        let label = ui.painter().layout_no_wrap(
            crate::i18n::tr("메인 볼륨").into(),
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().text_color(),
        );
        let controls_width = slider_width + 100. + label.size().x;
        ui.horizontal_top(|ui| {
            let menu_width = (width - controls_width - ui.spacing().item_spacing.x).max(1.);
            ui.allocate_ui_with_layout(
                egui::vec2(menu_width, 26.),
                Layout::left_to_right(Align::Center).with_main_wrap(true),
                |ui| {
                    ui.set_min_width(menu_width);
                    crate::ui_components::brand_mark(ui);
                    if width >= 830. {
                        ui.label(
                            RichText::new("AMIGO")
                                .size(ui_theme::TITLE)
                                .strong()
                                .color(Palette::of(ui).text),
                        );
                    }
                    self.file_menu(ui);
                    self.range_menu(ui);
                    self.audio_menu(ui);
                    ui.menu_button(crate::i18n::tr("설정"), |ui| {
                        if crate::i18n::menu(ui, "musician") {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(
                                crate::i18n::tr("아미고 뮤지션").into(),
                            ));
                        }
                        if ui.button(crate::i18n::tr("단축키·매크로…")).clicked() {
                            ui.close();
                            self.shortcuts
                                .open_commands(shortcuts::midi::Action::Save, 0);
                        }
                        if ui.button(crate::i18n::tr("장치별 설정…")).clicked() {
                            ui.close();
                            self.open_shortcuts();
                        }
                        if ui.button(crate::i18n::tr("MIDI 매핑…")).clicked() {
                            ui.close();
                            self.shortcuts.open_midi(None);
                        }
                    });
                    ui.menu_button(crate::i18n::tr("보기"), |ui| {
                        let button =
                            ui.button(if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
                                crate::i18n::tr("창 크기 복원")
                            } else {
                                crate::i18n::tr("창 최대화")
                            });
                        self.shortcuts.tell(&button, &[Cmd::Maximize], 0);
                        if button.clicked() {
                            ui.close();
                            Self::toggle_maximize(ui);
                        }
                        ui.separator();
                        self.theme_choices(ui, true);
                    });
                    self.ai_menu(ui);
                    self.layout_buttons(ui);
                    let title = if self.path.is_none() && !self.dirty && self.p.title == "새 곡" {
                        crate::i18n::tr("새 곡")
                    } else {
                        &self.p.title
                    };
                    let title = if self.dirty {
                        format!("{} · {}", title, crate::i18n::tr("수정됨"))
                    } else {
                        title.to_owned()
                    };
                    let room = ui.available_rect_before_wrap();
                    if room.width() < 105. {
                        if width < 830. {
                            return;
                        }
                        ui.end_row();
                    }
                    let room = ui.available_rect_before_wrap();
                    let center = (ui.max_rect().left() + width * 0.5).max(room.left() + 70.);
                    let gap = (center
                        - room.left()
                        - 0.5
                            * ui.painter()
                                .layout_no_wrap(
                                    title.clone(),
                                    egui::FontId::proportional(16.),
                                    Palette::of(ui).text,
                                )
                                .size()
                                .x)
                        .clamp(0., (room.width() - 120.).max(0.));
                    ui.add_space(gap);
                    ui.add(egui::Label::new(RichText::new(&title).strong().size(16.)).truncate())
                        .on_hover_text(title);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(controls_width, 26.),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if ui
                        .button("?")
                        .on_hover_text(crate::i18n::tr("앱 정보"))
                        .clicked()
                    {
                        self.about.open();
                    }
                    self.master_volume(ui, slider_width);
                },
            );
        });
    }
    fn engine_menu(&mut self, ui: &mut Ui) {
        use std::sync::atomic::Ordering::Relaxed;
        let engine = &self.audio.engine;
        ui.set_min_width(244.);
        let original = engine.preferences();
        let mut chosen = original;
        ui.strong(crate::i18n::tr("실시간 연주 · 녹음"));
        ui.horizontal_wrapped(|ui| {
            for (n, label) in [
                (0, "자동"),
                (128, "128"),
                (256, "256"),
                (512, "512"),
                (1024, "1024"),
                (2048, "2048"),
                (usize::MAX, "무제한"),
            ] {
                ui.selectable_value(&mut chosen[0], n, label);
            }
        });
        ui.weak(crate::i18n::paragraph(
            ui,
            "악보 재생과 내보내기는 항상 무제한입니다.",
        ));
        ui.separator();
        ui.strong(crate::i18n::tr("렌더링 스레드"));
        ui.horizontal(|ui| {
            for (n, label) in [(0, "자동"), (1, "1"), (2, "2"), (4, "4"), (8, "8")] {
                ui.selectable_value(&mut chosen[1], n, label);
            }
        });
        ui.strong(crate::i18n::tr("악보 선행 렌더링"));
        ui.horizontal(|ui| {
            for (n, label) in [
                (0, "자동"),
                (32, "32 ms"),
                (64, "64 ms"),
                (125, "125 ms"),
                (250, "250 ms"),
            ] {
                ui.selectable_value(&mut chosen[2], n, label);
            }
        });
        if original != chosen {
            engine.configure(chosen);
            if let Err(e) = fs::create_dir_all(settings())
                .and_then(|()| fs::write(settings().join("audio-engine"), engine.encode()))
            {
                self.status = Status::Error(format!("엔진 설정 저장 실패 · {e}"));
            }
        }
        ui.separator();
        if self.audio.output_available() {
            let s = *engine.stats.lock().unwrap();
            let queued = engine.queued.load(Relaxed) * 1000 / self.audio.rate as usize;
            egui::Grid::new("render-status")
                .spacing([16., 4.])
                .show(ui, |ui| {
                    for (name, value) in [
                        (
                            "동시 발음 / 한도",
                            format!(
                                "{} / {}",
                                s.active,
                                s.limit
                                    .map_or_else(|| "무제한".to_owned(), |v| v.to_string())
                            ),
                        ),
                        ("최대 발음 · 스레드", format!("{} · {}", s.peak, s.threads)),
                        (
                            "처리 부하 · 대기",
                            format!("{:.0}% · {queued} ms", s.load * 100.),
                        ),
                        (
                            "버퍼 부족 · 발음 생략",
                            format!("{} · {}", engine.underruns.load(Relaxed), s.omitted),
                        ),
                    ] {
                        ui.label(name);
                        ui.monospace(value);
                        ui.end_row();
                    }
                });
            ui.weak(crate::i18n::paragraph(
                ui,
                "최댓값과 누적 횟수는 장치 연결 시 초기화됩니다.",
            ));
        } else {
            ui.weak(crate::i18n::paragraph(
                ui,
                "오디오 출력 장치를 연결하면 부하를 표시합니다.",
            ));
        }
    }
    fn audio_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(crate::i18n::tr("오디오"), |ui| {
            if ui.button(crate::i18n::tr("이펙트 체인…")).clicked() {
                self.effects_target = Some(self.track + 1);
                ui.close();
            }
            ui.menu_button(crate::i18n::tr("재생 엔진"), |ui| self.engine_menu(ui));
            self.click_switch(ui);
            ui.separator();
            let active = self.output_settings();
            if ui.button(crate::i18n::tr("재생 출력 설정…")).clicked() {
                self.output_dialog.open(active, self.audio.streams.as_ref());
                ui.close();
            }
            if let Some(s) = active {
                ui.weak(s.label());
            }
        });
    }
    fn output_settings(&self) -> Option<crate::device_output::Settings> {
        self.audio
            .layout
            .map(|layout| crate::device_output::Settings {
                layout,
                rate: self.audio.rate,
                format: self.audio.format,
            })
    }
    pub(super) fn show_output_dialog(&mut self, ctx: &egui::Context) {
        let idle = self.idle() && self.held.is_empty();
        let Some(request) = self.output_dialog.show(ctx, idle) else {
            return;
        };
        if self.output_settings() == Some(request.settings)
            && let Some(streams) = &mut self.audio.streams
        {
            if let Err(e) = streams
                .replace(&request.devices)
                .and_then(|_| Ok(request.save(&settings())?))
            {
                self.status = Status::Error(format!("{e:#}"));
            }
            return;
        }
        if !idle {
            return;
        }
        match Audio::connect(Some(&request)) {
            Ok(mut next) => {
                next.engine.configure(self.audio.engine.preferences());
                next.master_percent = self.audio.master_percent;
                let _ = next.tx.send(Sound::MasterVolume(next.master_percent));
                next.meters = self.audio.meters.clone();
                next.sync_channels(&self.p);
                next.sync_effects(&self.p);
                self.tr.restore_live_mix(&next.tx);
                self.audio = next;
                self.tr.set_output_rate(self.audio.rate);
                self.configure_click();
                if let Err(e) = request.save(&settings()) {
                    self.status = Status::Error(format!("출력 설정 저장 실패 · {e}"));
                }
            }
            Err(e) => self.status = Status::Error(format!("오디오 연결 실패 · {e}")),
        }
    }
    pub(super) fn open_song_picker(&mut self) {
        if let Some(p) = self
            .file_dialog
            .clone()
            .add_filter(
                crate::i18n::tr("곡"),
                &crate::file_types::extensions(&["project", "midi", "tracker", "score"]),
            )
            .pick_file()
        {
            self.request_song(SongRequest::Open(p));
        }
    }
    fn file_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(crate::i18n::tr("파일"), |ui| {
            ui.add_enabled_ui(self.idle(), |ui| {
                let button = ui.button(crate::i18n::tr("새 곡"));
                self.shortcuts
                    .tell(&button, &[shortcuts::midi::Action::New], 0);
                if button.clicked() {
                    ui.close();
                    self.request_song(SongRequest::New);
                }
                let button = ui.button(crate::i18n::tr("곡 열기 / 가져오기…"));
                self.shortcuts
                    .tell(&button, &[shortcuts::midi::Action::Open], 0);
                if button.clicked() {
                    ui.close();
                    self.open_song_picker();
                }
                self.recovery_menu(ui);
                let button = ui.button(crate::i18n::tr("저장"));
                self.shortcuts
                    .tell(&button, &[shortcuts::midi::Action::Save], 0);
                if button.clicked() {
                    ui.close();
                    self.save_as(false)
                }
                if ui.button(crate::i18n::tr("악보 편집 기록 저장…")).clicked() {
                    ui.close();
                    self.save_record_file();
                }
                if ui.button(crate::i18n::tr("AMI에 연결하여 저장…")).clicked() {
                    ui.close();
                    self.save_with_banks();
                }
                if !self.p.linked_banks.is_empty()
                    && ui.button(crate::i18n::tr("음원 내장 사본 저장…")).clicked()
                {
                    ui.close();
                    self.save_embedded_copy();
                }
                let button = ui.button(crate::i18n::tr("다른 이름으로 저장…"));
                self.shortcuts
                    .tell(&button, &[shortcuts::midi::Action::SaveAs], 0);
                if button.clicked() {
                    ui.close();
                    self.save_as(true)
                }
                if self
                    .last_open
                    .as_ref()
                    .and_then(|p| p.extension())
                    .is_some_and(|ext| {
                        ["mod", "s3m", "xm", "it"]
                            .contains(&ext.to_string_lossy().to_lowercase().as_str())
                    })
                    && ui
                        .button(crate::i18n::tr("가져온 모듈 원음 듣기"))
                        .clicked()
                {
                    ui.close();
                    self.play_reference();
                }
                if ui.button(crate::i18n::tr("오디오 내보내기…")).clicked() {
                    self.prepare_export();
                    ui.close();
                }
                if ui
                    .button(crate::i18n::tr("MIDI 내보내기…"))
                    .on_hover_text(crate::i18n::tr(
                        "악보와 MIDI 제어만 저장합니다. 음원과 효과는 포함되지 않습니다.",
                    ))
                    .clicked()
                {
                    ui.close();
                    if let Some(path) = self
                        .file_dialog
                        .clone()
                        .add_filter("MIDI", &["mid", "midi"])
                        .set_file_name("score.mid")
                        .save_file()
                    {
                        let project = self.p.clone();
                        let meter = self.rhythm.meter;
                        self.read_file(
                            crate::i18n::tr("MIDI 내보내기…").into(),
                            move || -> anyhow::Result<std::path::PathBuf> {
                                use std::io::Write;
                                let bytes = amm_runtime::midi::write(&project, meter)?;
                                let mut file = tempfile::NamedTempFile::new_in(
                                    path.parent().unwrap_or(std::path::Path::new(".")),
                                )?;
                                file.write_all(&bytes)?;
                                file.as_file().sync_all()?;
                                file.persist(&path)?;
                                Ok(path)
                            },
                            |app, result| {
                                app.status = match result {
                                    Ok(path) => {
                                        Status::Message(format!("✓ MIDI · {}", path.display()))
                                    }
                                    Err(e) => Status::Error(e.to_string()),
                                }
                            },
                        );
                    }
                }
                if ui.button(crate::i18n::tr("MusicXML 내보내기…")).clicked() {
                    ui.close();
                    if let Some(p) = self
                        .file_dialog
                        .clone()
                        .set_file_name("score.musicxml")
                        .save_file()
                    {
                        let project = self.p.clone();
                        self.read_file(
                            "MusicXML 저장 중".into(),
                            move || fs::write(p, crate::score::write(&project)),
                            |app, result| {
                                app.status = match result {
                                    Ok(()) => "악보 저장됨".into(),
                                    Err(e) => Status::Error(e.to_string()),
                                }
                            },
                        );
                    }
                }
            });
        });
    }
    fn layout_buttons(&mut self, ui: &mut Ui) {
        if self.mode >= layout::ARRANGE_MODE {
            return;
        }
        if ui
            .add_enabled(
                self.idle(),
                egui::Button::selectable(
                    self.layout_edit,
                    if self.layout_edit {
                        crate::i18n::tr("배치 완료")
                    } else {
                        crate::i18n::tr("배치 편집")
                    },
                ),
            )
            .clicked()
        {
            if self.held.is_empty() {
                self.layout_edit = !self.layout_edit;
                if !self.layout_edit {
                    self.persist()
                }
            } else {
                self.status = "음을 뗀 뒤 배치를 편집하세요".into()
            }
        }
        if self.layout_edit {
            ui.menu_button(crate::i18n::tr("＋ 패널"), |ui| {
                for kind in Panel::ALL {
                    if !kind.available(self.mode) {
                        continue;
                    }
                    if ui.button(crate::i18n::tr(kind.name(self.mode))).clicked() {
                        let idx = self.workspace();
                        self.docks[idx].push_to_focused_leaf(View::new(kind));
                        ui.close()
                    }
                }
            });
            if ui.button(crate::i18n::tr("기본 배치")).clicked() {
                let idx = self.workspace();
                self.docks[idx] = layout::defaults(idx);
            }
        }
    }
    fn master_volume(&mut self, ui: &mut Ui, slider_width: f32) {
        ui.spacing_mut().slider_width = slider_width;
        let (value_rect, _) = ui.allocate_exact_size(
            egui::vec2(36., ui.spacing().interact_size.y),
            egui::Sense::hover(),
        );
        let response = ui
            .add_enabled_ui(self.reference.is_none(), |ui| {
                crate::volume_slider::show(ui, &mut self.audio.master_percent)
            })
            .inner
            .on_disabled_hover_text(crate::i18n::tr(
                "외부 원음 재생을 시작할 때 메인 볼륨이 적용됩니다.",
            ));
        ui.painter().text(
            value_rect.right_center(),
            egui::Align2::RIGHT_CENTER,
            format!("{}%", self.audio.master_percent),
            egui::TextStyle::Monospace.resolve(ui.style()),
            ui.visuals().text_color(),
        );
        self.shortcuts
            .learn_menu(&response, shortcuts::midi::Action::Master, 0);
        if response
            .labelled_by(ui.label(crate::i18n::tr("메인 볼륨")).id)
            .changed()
        {
            let _ = self
                .audio
                .tx
                .send(Sound::MasterVolume(self.audio.master_percent));
        }
    }
    fn transport_bar(&mut self, ui: &mut Ui) {
        if self.reference.is_some() && ui.button(crate::i18n::tr("■ 모듈 원음 정지")).clicked()
        {
            self.stop_reference();
        }
        if matches!(
            self.mode,
            1 | 2 | layout::SPACE_MODE | layout::MIX_MODE | layout::ARRANGE_MODE
        ) {
            let ready = self.idle() && !self.layout_edit;
            let playing = self.tr.playing;
            let compact = ui.max_rect().width() < 900.;
            let tools = [
                (Cmd::First, "⏮ 처음", ready),
                (Cmd::Play, "▸ 재생", ready || playing && !self.tr.record),
                (Cmd::Stop, "■ 정지", playing || self.recording.is_some()),
                (Cmd::Record, "● 녹음", ready),
                (Cmd::Loop, "반복", true),
            ];
            for (action, label, enabled) in tools {
                if action == Cmd::Record && self.mode != 1 {
                    continue;
                }
                let active =
                    matches!(action, Cmd::Play) || action == Cmd::Loop && self.shortcuts.repeat;
                let w = if compact {
                    32.
                } else if action == Cmd::Play {
                    58.
                } else {
                    42.
                };
                let button = Button::new("")
                    .min_size(egui::vec2(w, if compact { 29. } else { 36. }))
                    .corner_radius(8);
                let button = if active {
                    button.fill(AMBER).stroke(egui::Stroke::NONE)
                } else {
                    button
                };
                let r = ui
                    .add_enabled(enabled, button)
                    .on_hover_text(crate::i18n::tr(label));
                let color = if active { PLUM } else { Palette::of(ui).text };
                let color = if enabled {
                    color
                } else {
                    color.gamma_multiply(0.38)
                };
                paint_transport(ui, &r, action, playing, color);
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        enabled,
                        crate::i18n::tr(label),
                    )
                });
                self.shortcuts.learn_menu(&r, action, 0);
                if r.clicked() {
                    match action {
                        Cmd::First => {
                            self.travel(crate::timeline::Travel::First, self.rhythm.bar_beats())
                        }
                        Cmd::Play => {
                            self.travel(crate::timeline::Travel::PlayPause, self.rhythm.bar_beats())
                        }
                        Cmd::Record => self.start(true),
                        Cmd::Stop => self.stop(),
                        Cmd::Loop => self.shortcuts.repeat = !self.shortcuts.repeat,
                        _ => unreachable!(),
                    }
                }
            }
            ui.separator();
            let meter = self.rhythm.meter;
            let beat = self.tr.beat / meter.pulse_beats();
            let pulse = beat as usize;
            let per_bar = usize::from(meter.pulses_per_bar());
            let time = format!(
                "{:03}.{:02}.{:02}",
                pulse / per_bar + 1,
                pulse % per_bar + 1,
                (beat.fract() * 100.) as usize
            );
            ui.label(RichText::new(time).monospace().strong().size(if compact {
                20.
            } else {
                28.
            }));
            ui.label("BPM");
            if ui
                .add_enabled(self.idle(), Number::new(&mut self.p.bpm).range(10.0..=999.))
                .changed()
            {
                self.history.mark("템포 변경", None);
                self.dirty = true;
            }
        }
        if matches!(
            self.mode,
            0 | 1 | 2 | layout::MIX_MODE | layout::ARRANGE_MODE
        ) {
            use shortcuts::midi::Action as Cmd;
            for (redo, action) in [(false, Cmd::Undo), (true, Cmd::Redo)] {
                let button = ui.add_enabled(
                    self.idle() && !self.layout_edit && self.history.target(redo).is_some(),
                    egui::Button::new(crate::i18n::tr(action.label())),
                );
                self.shortcuts.tell(&button, &[action], 0);
                if button.clicked() {
                    self.history_step(redo);
                }
            }
        }
    }
    fn dock_content(&mut self, ui: &mut Ui) {
        let idx = self.workspace();
        let mut d = std::mem::replace(&mut self.docks[idx], DockState::new(vec![]));
        if self.layout_edit {
            DockArea::new(&mut d)
                .id(egui::Id::new(("dock", idx)))
                .show_secondary_button_hint(false)
                .show_inside(ui, self)
        } else if d.main_surface().is_empty() {
            crate::ui_components::feedback(
                ui,
                crate::ui_components::Feedback::Empty,
                "열린 패널이 없습니다. 배치 편집에서 패널을 추가하세요.",
            );
        } else {
            let rect = ui.available_rect_before_wrap();
            // 기본 연주 배치에서만 왼쪽 상세 탭을 접는다. 사용자 지정 트리는 그대로 렌더링한다.
            let root = NodeIndex::root();
            let tree = d.main_surface_mut();
            let foldable = self.mode == 1
                && matches!(&tree[root], Node::Horizontal(_))
                && matches!(&tree[root.left()],Node::Leaf(l) if l.tabs.iter().map(|t|t.kind).eq([Panel::Tracks,Panel::Inputs]))
                && matches!(&tree[root.right()], Node::Vertical(_))
                && matches!(&tree[root.right().left()],Node::Leaf(l) if l.tabs.len()==1 && l.tabs[0].kind==Panel::Timeline);
            self.can_fold_inspector = foldable;
            let visible = if foldable && !self.show_inspector {
                root.right()
            } else {
                root
            };
            layout::fixed(ui, tree, visible, rect, self.show_assigned_surfaces(), self)
        }
        self.docks[idx] = d;
        // 다른 탭이나 모드로 넘어가면 화면에 없는 반복 미리 듣기만 멈춘다.
        for (_, view) in self.docks[0].iter_all_tabs_mut() {
            if let Some(editor) = &mut view.wave_editor {
                editor.finish_frame(&self.audio.tx);
            }
        }
    }
    fn status_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let theme_width = Appearance::ALL
            .iter()
            .map(|(_, _, key)| {
                ui.painter()
                    .layout_no_wrap(
                        crate::i18n::tr(key).into(),
                        egui::TextStyle::Button.resolve(ui.style()),
                        Palette::of(ui).text,
                    )
                    .size()
                    .x
                    + 46.
            })
            .sum::<f32>();
        let wide = width > theme_width + 460.;
        ui.horizontal_top(|ui| {
            let left = if wide {
                width - theme_width - 8.
            } else {
                width
            };
            ui.allocate_ui_with_layout(
                egui::vec2(left, 25.),
                Layout::left_to_right(Align::Center).with_main_wrap(true),
                |ui| {
                    ui.set_min_width(left);

                    let p = Palette::of(ui);
                    status_dot(
                        ui,
                        if self.audio.output_available() {
                            p.accent
                        } else {
                            p.error
                        },
                    );
                    #[cfg(feature = "ace-flash")]
                    {
                        super::ace::home(ui);
                        ui.separator();
                    }
                    if let Some(reason) = self.audio.status.strip_prefix("오디오 출력 없음 · ")
                    {
                        ui.label(crate::i18n::tr("오디오 출력 없음"))
                            .on_hover_text(reason);
                    } else {
                        ui.label(crate::i18n::tr(&self.audio.status));
                    }
                    if ui.small_button(crate::i18n::tr("출력 장치…")).clicked() {
                        self.output_dialog
                            .open(self.output_settings(), self.audio.streams.as_ref());
                    }
                    if wide && let Some(streams) = &self.audio.streams {
                        ui.separator();
                        ui.weak(format!(
                            "{} × {} · {} Hz",
                            crate::i18n::tr("동시 출력"),
                            streams.output_count(),
                            self.audio.rate
                        ));
                    }
                    ui.separator();
                    match &self.status {
                        Status::Message(text) => {
                            // 상태 메시지가 길어도 하단 바 안에서 줄을 바꿔 전체 내용을 표시한다.
                            ui.add(egui::Label::new(crate::i18n::tr(text)).wrap());
                        }
                        Status::Error(text) => {
                            // 남은 폭이 몇 글자뿐이면 경고가 세로로 늘어나 작업 공간을 가린다.
                            if ui.available_size_before_wrap().x < 240. {
                                ui.end_row();
                            }
                            crate::ui_components::feedback(
                                ui,
                                crate::ui_components::Feedback::Error,
                                text,
                            );
                        }
                    }
                    if self.tr.record {
                        badge(
                            ui,
                            if self.tr.waiting_for_note {
                                crate::i18n::tr("첫 음 대기")
                            } else {
                                crate::i18n::tr("트랙 녹음 중")
                            },
                        );
                    }
                    if self.layout_edit {
                        badge(ui, "배치 편집 중 · 연주 잠금");
                    }
                },
            );
            if wide {
                self.theme_choices(ui, false);
            }
        });
    }
}

fn paint_transport(ui: &Ui, r: &egui::Response, action: Cmd, playing: bool, color: egui::Color32) {
    use egui::{Rect, Shape, Stroke, vec2};
    let p = ui.painter();
    let at = |x, y| r.rect.center() + vec2(x, y);
    let rect = |x, y, w, h| Rect::from_center_size(at(x, y), vec2(w, h));
    let triangle = |x, y, w, h| {
        p.add(Shape::convex_polygon(
            vec![at(x, y - h), at(x + w, y), at(x, y + h)],
            color,
            Stroke::NONE,
        ))
    };
    match action {
        Cmd::First => {
            triangle(7., 0., -11., 7.);
            p.rect_filled(rect(-6., 0., 2.5, 14.), 1., color);
        }
        Cmd::Play if playing => {
            for x in [-4., 4.] {
                p.rect_filled(rect(x, 0., 4., 16.), 1., color);
            }
        }
        Cmd::Play => {
            triangle(-5., 0., 14., 9.);
        }
        Cmd::Stop => {
            p.rect_filled(rect(0., 0., 13., 13.), 2., color);
        }
        Cmd::Record => {
            p.circle_filled(
                r.rect.center(),
                7.5,
                egui::Color32::from_rgb(239, 65, 85).gamma_multiply(if r.enabled() {
                    1.
                } else {
                    0.5
                }),
            );
        }
        Cmd::Loop => {
            for a in [-1., 1.] {
                p.add(Shape::line(
                    vec![
                        at(-8. * a, 1. * a),
                        at(-8. * a, -3. * a),
                        at(-6. * a, -5. * a),
                        at(4. * a, -5. * a),
                    ],
                    (1.8, color),
                ));
                triangle(3. * a, -5. * a, 5. * a, 4.);
            }
        }
        _ => {}
    }
}

impl TabViewer for Studio {
    type Tab = View;
    fn title(&mut self, t: &mut View) -> egui::WidgetText {
        crate::i18n::tr(t.kind.name(self.mode)).into()
    }
    fn id(&mut self, t: &mut View) -> egui::Id {
        egui::Id::new(t.id)
    }
    fn allowed_in_windows(&self, _: &mut View) -> bool {
        false
    }
    fn scroll_bars(&self, tab: &View) -> [bool; 2] {
        [tab.kind != Panel::Metronome; 2]
    }
    fn ui(&mut self, ui: &mut Ui, v: &mut View) {
        match v.kind {
            Panel::Tracks if self.mode == layout::SPACE_MODE => self.space_channels(ui),
            Panel::Tracks => self.track_panel(ui),
            Panel::SongInfo => self.song_info_panel(ui),
            Panel::Score => self.score_panel(ui),
            Panel::Mixer => self.console_ui(ui),
            Panel::Spatial => self.space_editor(ui),
            Panel::Wave => self.wave(ui, v),
            Panel::Instrument => self.instrument(ui),
            Panel::Timeline => self.timeline(ui),
            Panel::Inputs => self.inputs(ui),
            Panel::OutputWave => self.output_wave(ui),
            Panel::Metronome => self.metronome_panel(ui),
            Panel::Lyrics => self.lyrics_panel(ui),
            Panel::Notes => self.notes(ui),
            Panel::History => {
                let enabled = self.idle() && !self.layout_edit;
                let target = ui
                    .add_enabled_ui(enabled, |ui| self.history.graph(ui))
                    .inner;
                if let Some(target) = target {
                    self.restore_edit(target);
                }
            }
            Panel::Control => self.controls(ui),
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "opens local audio and input devices"]
fn language_layouts() {
    let ctx = egui::Context::default();
    let mut app = Studio::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    for (mode, _, _) in MODES {
        app.mode = mode;
        let sizes = &[(680., 500.), (1180., 790.)];
        crate::i18n::check_layouts(&ctx, sizes, |ui| app.workspace_ui(ui));
        if mode == 1 {
            app.rhythm.audible = true;
            crate::i18n::check_layouts(&ctx, &[(680., 500.), (780., 540.), (1180., 790.)], |ui| {
                app.workspace_ui(ui)
            });
            app.rhythm.audible = false;
        }
        if matches!(mode, 1 | 2) {
            for flow in [crate::timeline::Flow::Up, crate::timeline::Flow::Down] {
                app.live_direction = flow;
                app.record_direction = flow;
                crate::i18n::check_layouts(&ctx, sizes, |ui| app.workspace_ui(ui));
            }
            app.live_grid.view = crate::pattern_grid::View::Steps;
            app.pattern_grid.view = crate::pattern_grid::View::Steps;
            crate::i18n::check_layouts(&ctx, sizes, |ui| app.workspace_ui(ui));
            app.live_direction = crate::timeline::Flow::Horizontal;
            app.record_direction = crate::timeline::Flow::Horizontal;
            app.pattern_grid.view = crate::pattern_grid::View::Timeline;
        }
    }
}
