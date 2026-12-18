use super::*;
use crate::formula_input::Number;
use crate::{
    layout::Panel,
    ui_components::{badge, status_dot, surface},
    ui_theme::{self, Palette},
};
use eframe::egui::{Align, Button, Frame, Layout, Margin, RichText, Theme};
use egui_dock::{DockArea, NodeIndex, TabViewer};
use shortcuts::midi::Action as Cmd;

// 화면 순서와 저장된 모드 번호가 서로 다르므로 버튼과 단축키가 한 표를 사용한다.
const MODES: [(usize, &str, Cmd); 7] = [
    (0, "악기", Cmd::Instruments),
    (layout::SONG_MODE, "곡 정보", Cmd::SongInfo),
    (1, "연주", Cmd::Perform),
    (2, "기록", Cmd::EditNotes),
    (layout::SCORE_MODE, "악보", Cmd::Score),
    (layout::MIX_MODE, "믹서", Cmd::Mixer),
    (layout::SPACE_MODE, "공간 설정", Cmd::SpaceView),
];

impl Studio {
    pub(super) fn workspace_ui(&mut self, ui: &mut Ui) {
        let wide = ui.available_width() >= 930.;
        let background = Palette::of(ui).background;
        ui.painter()
            .rect_filled(ui.available_rect_before_wrap(), 0., background);
        egui::Panel::top("menu-bar")
            .frame(surface(ui))
            .show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status")
            .frame(surface(ui))
            .show(ui, |ui| self.status_bar(ui));
        if wide {
            egui::Panel::left("mode-sidebar")
                .exact_size(128.)
                .resizable(false)
                .frame(surface(ui))
                .show(ui, |ui| self.mode_buttons(ui));
        }
        egui::Panel::top("project-header")
            .frame(
                Frame::NONE
                    .fill(background)
                    .inner_margin(Margin::symmetric(ui_theme::PAD, 6)),
            )
            .show(ui, |ui| {
                if !wide {
                    ui.horizontal_wrapped(|ui| self.mode_buttons(ui));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.heading(&self.p.title);
                    if self.dirty {
                        badge(ui, "수정됨");
                    }
                    if self.mode == 0 {
                        ui.separator();
                        let instruments = self.p.patches.iter().filter(|p| !p.auxiliary).count();
                        ui.weak(format!("악기 {instruments}개"));
                    }
                    self.transport_bar(ui);
                });
                if self.mode == 1 {
                    self.rhythm_bar(ui);
                }
            });
        self.dock_content(ui);
    }

    fn mode_buttons(&mut self, ui: &mut Ui) {
        for (i, title, command) in MODES {
            let enabled = self.idle() && !self.layout_edit;
            let selected = self.mode == i;
            let clicked = ui
                .add_enabled_ui(enabled, |ui| {
                    let id = ui.id().with(("mode-icon", i));
                    let icon = egui::Atom::custom(id, egui::Vec2::splat(17.));
                    let button =
                        Button::selectable(selected, (icon, RichText::new(title).strong()))
                            .min_size(egui::vec2(84., 36.))
                            .atom_ui(ui);
                    if let Some(rect) = button.rect(id) {
                        let color = ui
                            .style()
                            .interact_selectable(&button.response, selected)
                            .fg_stroke
                            .color;
                        crate::mode_icons::paint(ui.painter(), rect, i, color);
                    }
                    self.shortcuts.learn_menu(&button.response, command, 0);
                    button.response.clicked()
                })
                .inner;
            if clicked {
                self.switch_workspace(i);
            }
        }
    }

    fn toggle_maximize(ui: &Ui) {
        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }

    fn switch_workspace(&mut self, i: usize) -> bool {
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
        self.mode = i;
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
                .map(|&(i, _, _)| self.switch_workspace(i)),
        }
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let slider_width = (width * 0.11).clamp(62., 126.);
        let controls_width = slider_width + 146.;
        ui.horizontal_top(|ui| {
            let menu_width = (width - controls_width - ui.spacing().item_spacing.x).max(1.);
            ui.allocate_ui_with_layout(
                egui::vec2(menu_width, 26.),
                Layout::left_to_right(Align::Center).with_main_wrap(true),
                |ui| {
                    ui.set_min_width(menu_width);
                    crate::ui_components::brand_mark(ui);
                    ui.label(
                        RichText::new("AMIGO")
                            .size(ui_theme::TITLE)
                            .strong()
                            .color(Palette::of(ui).accent),
                    );
                    self.file_menu(ui);
                    self.range_menu(ui);
                    self.audio_menu(ui);
                    ui.menu_button("설정", |ui| {
                        if ui.button("단축키·매크로…").clicked() {
                            ui.close();
                            self.shortcuts
                                .open_commands(shortcuts::midi::Action::Save, 0);
                        }
                        if ui.button("장치별 설정…").clicked() {
                            ui.close();
                            self.open_shortcuts();
                        }
                        if ui.button("MIDI 매핑…").clicked() {
                            ui.close();
                            self.shortcuts.open_midi(None);
                        }
                    });
                    ui.menu_button("보기", |ui| {
                        let button =
                            ui.button(if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
                                "창 크기 복원"
                            } else {
                                "창 최대화"
                            });
                        self.shortcuts.tell(&button, &[Cmd::Maximize], 0);
                        if button.clicked() {
                            ui.close();
                            Self::toggle_maximize(ui);
                        }
                        ui.separator();
                        for (theme, label) in
                            [(Theme::Dark, "다크 테마"), (Theme::Light, "라이트 테마")]
                        {
                            if ui
                                .selectable_label(ui.ctx().theme() == theme, label)
                                .clicked()
                            {
                                ui.ctx().set_theme(theme);
                                let name = if theme == Theme::Light {
                                    "light"
                                } else {
                                    "dark"
                                };
                                if let Err(e) = fs::create_dir_all(settings())
                                    .and_then(|()| fs::write(settings().join("appearance"), name))
                                {
                                    self.status = Status::Error(e.to_string());
                                }
                                ui.close();
                            }
                        }
                    });
                    self.ai_menu(ui);
                    self.layout_buttons(ui);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(controls_width, 26.),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if ui.button("?").on_hover_text("앱 정보").clicked() {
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
        ui.strong("실시간 연주 · 녹음");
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
        ui.weak("악보 재생과 내보내기는 항상 무제한입니다.");
        ui.separator();
        ui.strong("렌더링 스레드");
        ui.horizontal(|ui| {
            for (n, label) in [(0, "자동"), (1, "1"), (2, "2"), (4, "4"), (8, "8")] {
                ui.selectable_value(&mut chosen[1], n, label);
            }
        });
        ui.strong("악보 선행 렌더링");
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
            ui.weak("최댓값과 누적 횟수는 장치 연결 시 초기화됩니다.");
        } else {
            ui.weak("오디오 출력 장치를 연결하면 부하를 표시합니다.");
        }
    }
    fn audio_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("오디오", |ui| {
            if ui.button("이펙트 체인…").clicked() {
                self.effects_target = Some(self.track + 1);
                ui.close();
            }
            ui.menu_button("재생 엔진", |ui| self.engine_menu(ui));
            self.click_switch(ui);
            ui.separator();
            let active = self
                .audio
                .layout
                .map(|layout| crate::device_output::Settings {
                    layout,
                    rate: self.audio.rate,
                    format: self.audio.format,
                });
            let idle = self.idle() && self.held.is_empty();
            if ui
                .add_enabled(idle, Button::new("재생 출력 설정…"))
                .clicked()
            {
                self.output_dialog.open(active);
                ui.close();
            }
            if let Some(s) = active {
                ui.weak(s.label());
            }
            if !idle {
                ui.weak("연주를 멈춘 뒤 변경할 수 있습니다.");
            }
        });
    }
    pub(super) fn show_output_dialog(&mut self, ctx: &egui::Context) {
        let idle = self.idle() && self.held.is_empty();
        let Some(request) = self.output_dialog.show(ctx, idle) else {
            return;
        };
        match Audio::connect(Some(request)) {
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
                "곡",
                &crate::file_types::extensions(&["project", "midi", "tracker", "score"]),
            )
            .pick_file()
        {
            self.request_song(SongRequest::Open(p));
        }
    }
    fn file_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("파일", |ui| {
            ui.add_enabled_ui(self.idle(), |ui| {
                let button = ui.button("새 곡");
                self.shortcuts
                    .tell(&button, &[shortcuts::midi::Action::New], 0);
                if button.clicked() {
                    ui.close();
                    self.request_song(SongRequest::New);
                }
                let button = ui.button("곡 열기 / 가져오기…");
                self.shortcuts
                    .tell(&button, &[shortcuts::midi::Action::Open], 0);
                if button.clicked() {
                    ui.close();
                    self.open_song_picker();
                }
                self.recovery_menu(ui);
                let button = ui.button("저장");
                self.shortcuts
                    .tell(&button, &[shortcuts::midi::Action::Save], 0);
                if button.clicked() {
                    ui.close();
                    self.save_as(false)
                }
                if ui.button("악보 편집 기록 저장…").clicked() {
                    ui.close();
                    self.save_record_file();
                }
                if ui.button("AMI에 연결하여 저장…").clicked() {
                    ui.close();
                    self.save_with_banks();
                }
                if !self.p.linked_banks.is_empty() && ui.button("음원 내장 사본 저장…").clicked()
                {
                    ui.close();
                    self.save_embedded_copy();
                }
                let button = ui.button("다른 이름으로 저장…");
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
                    && ui.button("가져온 모듈 원음 듣기").clicked()
                {
                    ui.close();
                    self.play_reference();
                }
                if ui.button("오디오 내보내기…").clicked() {
                    self.prepare_export();
                    ui.close();
                }
                if ui.button("MusicXML 내보내기…").clicked() {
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
        if ui
            .add_enabled(
                self.idle(),
                egui::Button::selectable(
                    self.layout_edit,
                    if self.layout_edit {
                        "배치 완료"
                    } else {
                        "배치 편집"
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
            ui.menu_button("＋ 패널", |ui| {
                for kind in Panel::ALL {
                    if (kind == Panel::Mixer) != (self.mode == layout::MIX_MODE) {
                        continue;
                    }
                    if kind == Panel::History && self.mode != 2 {
                        continue;
                    }
                    if (kind == Panel::SongInfo) != (self.mode == layout::SONG_MODE) {
                        continue;
                    }
                    if (kind == Panel::Score) != (self.mode == layout::SCORE_MODE) {
                        continue;
                    }
                    if self.mode == layout::SPACE_MODE {
                        if !matches!(
                            kind,
                            Panel::Spatial
                                | Panel::Tracks
                                | Panel::Instrument
                                | Panel::OutputWave
                                | Panel::Inputs
                        ) {
                            continue;
                        }
                    } else if kind == Panel::Spatial
                        || (kind == Panel::OutputWave && self.mode != 2)
                    {
                        continue;
                    }
                    if ui.button(kind.name(self.mode)).clicked() {
                        let idx = self.workspace();
                        self.docks[idx].push_to_focused_leaf(View::new(kind));
                        ui.close()
                    }
                }
            });
            if ui.button("기본 배치").clicked() {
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
            .on_disabled_hover_text("외부 원음 재생을 시작할 때 메인 볼륨이 적용됩니다.");
        ui.painter().text(
            value_rect.right_center(),
            egui::Align2::RIGHT_CENTER,
            format!("{}%", self.audio.master_percent),
            egui::TextStyle::Monospace.resolve(ui.style()),
            ui.visuals().text_color(),
        );
        self.shortcuts
            .learn_menu(&response, shortcuts::midi::Action::Master, 0);
        if response.labelled_by(ui.label("메인 볼륨").id).changed() {
            let _ = self
                .audio
                .tx
                .send(Sound::MasterVolume(self.audio.master_percent));
        }
    }
    fn transport_bar(&mut self, ui: &mut Ui) {
        if self.reference.is_some() && ui.button("■ 모듈 원음 정지").clicked() {
            self.stop_reference();
        }
        if matches!(self.mode, 1 | 2 | layout::SPACE_MODE | layout::MIX_MODE) {
            let first = ui.add_enabled(
                self.idle() && !self.layout_edit,
                egui::Button::new("⏮ 처음"),
            );
            self.shortcuts
                .tell(&first, &[shortcuts::midi::Action::First], 0);
            if first.clicked() {
                self.tr.beat = 0.;
                if let Some(view) = self.timeline_views.get_mut(self.mode) {
                    view.start = 0.;
                }
            }
            use shortcuts::midi::Action as Midi;
            let play = ui.add_enabled(
                self.idle() && !self.layout_edit,
                egui::Button::new("▶ 재생"),
            );
            self.shortcuts.learn_menu(&play, Midi::Play, 0);
            if play.clicked() {
                self.start(false);
            }
            let repeat = ui
                .toggle_value(&mut self.shortcuts.repeat, "반복")
                .on_hover_text("곡 끝에서 처음부터 다시 재생");
            self.shortcuts.learn_menu(&repeat, Midi::Loop, 0);
            if self.mode == 1 {
                let record = ui.add_enabled(
                    self.idle() && !self.layout_edit,
                    egui::Button::new(RichText::new("● 녹음").color(Palette::of(ui).warning)),
                );
                self.shortcuts.learn_menu(&record, Midi::Record, 0);
                if record.clicked() {
                    self.start(true);
                }
            }
            let stop = ui.add_enabled(self.tr.playing, egui::Button::new("■ 정지"));
            self.shortcuts.learn_menu(&stop, Midi::Stop, 0);
            if stop.clicked() {
                self.stop();
            }
            let meter = self.rhythm.meter;
            let pulse = (self.tr.beat / meter.pulse_beats()) as usize;
            let per_bar = usize::from(meter.pulses_per_bar());
            ui.monospace(format!(
                "{:03} · {:02}",
                pulse / per_bar + 1,
                pulse % per_bar + 1
            ));
            ui.label("BPM");
            if ui
                .add_enabled(self.idle(), Number::new(&mut self.p.bpm).range(10.0..=999.))
                .changed()
            {
                self.history.mark("템포 변경", None);
                self.dirty = true;
            }
        }
        if matches!(self.mode, 0 | 1 | 2 | layout::MIX_MODE) {
            use shortcuts::midi::Action as Cmd;
            for (redo, action) in [(false, Cmd::Undo), (true, Cmd::Redo)] {
                let button = ui.add_enabled(
                    self.idle() && !self.layout_edit && self.history.target(redo).is_some(),
                    egui::Button::new(action.label()),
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
            layout::fixed(
                ui,
                d.main_surface_mut(),
                NodeIndex::root(),
                rect,
                self.show_assigned_surfaces(),
                self,
            )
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
        ui.horizontal_wrapped(|ui| {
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
            ui.label(&self.audio.status);
            if cfg!(target_os = "linux") && ui.small_button("출력 장치…").clicked() {
                self.request_routes(None);
            }
            ui.separator();
            match &self.status {
                Status::Message(text) => {
                    ui.label(text);
                }
                Status::Error(text) => {
                    crate::ui_components::feedback(ui, crate::ui_components::Feedback::Error, text)
                }
            }
            if self.tr.record {
                badge(
                    ui,
                    if self.tr.waiting_for_note {
                        "첫 음 대기"
                    } else {
                        "트랙 녹음 중"
                    },
                );
            }
            if self.layout_edit {
                badge(ui, "배치 편집 중 · 연주 잠금");
            }
        });
    }
}
impl TabViewer for Studio {
    type Tab = View;
    fn title(&mut self, t: &mut View) -> egui::WidgetText {
        t.kind.name(self.mode).into()
    }
    fn id(&mut self, t: &mut View) -> egui::Id {
        egui::Id::new(t.id)
    }
    fn allowed_in_windows(&self, _: &mut View) -> bool {
        false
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
