use crate::{
    app::{Status, Studio},
    audio::Mic,
    layout::View,
    project::*,
    ui_components::{Feedback, badge, feedback, list_row, row_label},
    ui_theme::{CAPTION, MINT, Palette, WELL, WaveformColors, signal},
};
use eframe::egui::*;

fn next_name<'a>(prefix: &str, names: impl Iterator<Item = &'a str>) -> String {
    let used: std::collections::HashSet<_> = names.collect();
    (1..)
        .map(|n| format!("{prefix} {n}"))
        .find(|name| !used.contains(name.as_str()))
        .unwrap()
}

fn text_width(ui: &Ui, style: TextStyle, text: &str) -> f32 {
    ui.painter()
        .layout_no_wrap(text.into(), style.resolve(ui.style()), Color32::WHITE)
        .size()
        .x
        .ceil()
}

fn channel_heading(ui: &mut Ui, number: usize, name: &str, patch: &Patch) {
    const ICON_SIZE: f32 = 16.;
    let title = format!("{number:02}   {name}");
    let required_width = text_width(ui, TextStyle::Body, &title)
        + text_width(ui, TextStyle::Small, &patch.name)
        + ICON_SIZE
        + 2. * ui.spacing().item_spacing.x;
    let channel = Label::new(title).selectable(false).truncate();
    let instrument = Label::new(RichText::new(&patch.name).small().weak())
        .selectable(false)
        .truncate();
    let icon = |ui: &mut Ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(ICON_SIZE), Sense::hover());
        crate::mode_icons::instrument(ui.painter(), rect, patch.family, Palette::of(ui).muted);
    };

    if required_width <= ui.available_width() {
        ui.horizontal(|ui| {
            ui.add(channel);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(instrument);
                icon(ui);
            });
        });
    } else {
        ui.add(channel);
        ui.horizontal(|ui| {
            icon(ui);
            ui.add(instrument);
        });
    }
}

fn channel_mix_controls(
    ui: &mut Ui,
    track: &mut Track,
    shortcuts: &mut crate::app::shortcuts::Shortcuts,
    number: usize,
) -> bool {
    use crate::app::shortcuts::midi::Action as Midi;
    ui.horizontal_wrapped(|ui| {
        let gap = 4.;
        ui.spacing_mut().item_spacing.x = gap;
        let padding = 2. * ui.spacing().button_padding.x;
        let pair_width = text_width(ui, TextStyle::Button, "음소거")
            + text_width(ui, TextStyle::Button, "솔로")
            + 2. * padding
            + gap;
        let value_width = (text_width(ui, ui.style().drag_value_text_style.clone(), "200")
            + text_width(ui, TextStyle::Button, "%")
            + padding)
            .max(ui.spacing().interact_size.x);
        let volume_width = ui.available_width() - value_width - gap;
        let remaining = volume_width - pair_width - gap;
        let slider_width = if remaining >= 42. {
            remaining
        } else {
            volume_width
        };
        ui.spacing_mut().slider_width = slider_width.clamp(42., 100.);

        let volume = crate::volume_slider::show(ui, &mut track.volume);
        shortcuts.learn_menu(&volume, Midi::Volume, number);
        let value = ui.add(
            DragValue::new(&mut track.volume)
                .range(0..=MAX_VOLUME)
                .suffix("%"),
        );
        shortcuts.tell(&value, &[Midi::Volume, Midi::Quieter, Midi::Louder], number);
        // 두 토글의 폭을 먼저 예약해야 남은 자리에 첫 버튼만 걸치는 일이 없다.
        let pair = ui.allocate_ui_with_layout(
            vec2(pair_width, ui.spacing().interact_size.y),
            Layout::left_to_right(Align::Center),
            |ui| {
                let mute = ui.toggle_value(&mut track.mute, "음소거");
                let solo = ui.toggle_value(&mut track.solo, "솔로");
                shortcuts.learn_menu(&mute, Midi::Mute, number);
                shortcuts.learn_menu(&solo, Midi::Solo, number);
                mute.changed() || solo.changed()
            },
        );
        volume.changed() || value.changed() || pair.inner
    })
    .inner
}

fn q_octave_picker(
    ui: &mut Ui,
    shortcuts: &crate::app::shortcuts::Shortcuts,
    q: u8,
    saved: Option<u8>,
) -> Option<Option<u8>> {
    let mut choice = None;
    let response = ComboBox::from_id_salt("q-base")
        .width(76.)
        .selected_text(format!("Q = {}", note_name(q)))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(saved.is_none(), "음역에 맞춰 자동")
                .clicked()
            {
                choice = Some(None);
            }
            for octave in crate::input::Q_OCTAVES {
                if ui
                    .selectable_label(saved == Some(octave), format!("C{octave}"))
                    .clicked()
                {
                    choice = Some(Some(octave));
                }
            }
        })
        .response
        .on_hover_text("컴퓨터 키보드의 기준 도");
    use crate::app::shortcuts::midi::Action as Cmd;
    shortcuts.tell(&response, &[Cmd::OctDown, Cmd::OctUp, Cmd::OctAuto], 0);
    choice
}
impl Studio {
    pub(crate) fn set_mute_all(&mut self, muted: bool) {
        self.p.mute_all_channels = muted;
        self.audio.sync_channels(&self.p);
        self.history.mark("전체 음소거 변경", None);
        self.dirty = true;
    }
    pub fn track_panel(&mut self, ui: &mut Ui) {
        let idle = self.idle();
        if self.mode == 0 {
            // 악기 목록에 모듈을 놓으면 현재 곡을 유지하고 모듈 속 악기를 꺼낸다.
            if self.can_import()
                && ui.rect_contains_pointer(ui.max_rect())
                && !self.dropped.is_empty()
                && self.dropped.iter().all(|p| {
                    crate::file_types::musician(p) == Some(crate::file_types::Import::Tracker)
                })
            {
                self.extract_dropped_trackers();
            }
            for (id, patch) in self
                .p
                .patches
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.auxiliary)
            {
                if list_row(ui, self.patch == id, true, |ui| row_label(ui, &patch.name)).clicked() {
                    self.patch = id;
                }
            }
            if self.p.patches.iter().any(|p| p.auxiliary) {
                ui.collapsing("연결 샘플", |ui| {
                    for (id, p) in self
                        .p
                        .patches
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.auxiliary)
                    {
                        if list_row(ui, self.patch == id, true, |ui| row_label(ui, &p.name))
                            .clicked()
                        {
                            self.patch = id;
                        }
                    }
                });
            }
            ui.separator();
            ui.add_enabled_ui(idle, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ 악기").clicked() {
                        let name =
                            next_name("악기", self.p.patches.iter().map(|p| p.name.as_str()));
                        match self.p.factory("p0", &name, 60, Family::Keys) {
                            Ok(id) => {
                                self.patch = id;
                                self.history.mark_assets("악기 추가");
                                self.dirty = true;
                            }
                            Err(e) => self.status = Status::Error(e.to_string()),
                        }
                    }
                    let replacement = self
                        .p
                        .patches
                        .iter()
                        .enumerate()
                        .find(|(i, p)| *i != self.patch && !p.auxiliary)
                        .map(|(i, _)| i);
                    if ui
                        .add_enabled(replacement.is_some(), Button::new("악기 삭제"))
                        .on_disabled_hover_text("프로젝트에는 악기가 하나 이상 필요합니다")
                        .clicked()
                    {
                        self.removal = Some(crate::app::Removal::Instrument {
                            id: self.patch,
                            replacement: replacement.unwrap(),
                        });
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("악기 가져오기…").clicked() {
                        self.import_instruments();
                    }
                    if ui.button("모음 내보내기…").clicked() {
                        self.bank_selection = Some(crate::bank_ui::BankDialog::Export(
                            (0..self.p.patches.len())
                                .map(|id| id == self.patch)
                                .collect(),
                        ));
                    }
                });
                ui.label("악기 이름");
                if ui
                    .text_edit_singleline(&mut self.p.patches[self.patch].name)
                    .changed()
                {
                    self.history.mark_assets("악기 이름 변경");
                    self.dirty = true;
                }
            });
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.weak("00   곡 제어");
            let mut muted = self.p.mute_all_channels;
            let button = ui
                .toggle_value(&mut muted, "전체 음소거")
                .on_hover_text("모든 연주 채널의 소리를 함께 끄거나 켭니다.");
            self.shortcuts
                .learn_menu(&button, crate::app::shortcuts::midi::Action::MuteAll, 0);
            if button.changed() {
                self.set_mute_all(muted);
            }
        });
        let mut selected = None;
        let mut mix_changed = false;
        let inputs = self.input_labels();
        for (i, track) in self.p.tracks.iter_mut().enumerate() {
            ui.push_id(("channel", i), |ui| {
                let row = list_row(ui, self.track == i, !self.tr.record, |ui| {
                    channel_heading(ui, i + 1, &track.name, &self.p.patches[track.patch]);
                    if let Some(devices) = inputs.get(&i) {
                        for device in devices {
                            ui.add(
                                Label::new(
                                    RichText::new(device).small().color(Palette::of(ui).accent),
                                )
                                .selectable(false)
                                .truncate(),
                            )
                            .on_hover_text(device);
                        }
                    }
                    mix_changed |= channel_mix_controls(ui, track, &mut self.shortcuts, i + 1);
                });
                use crate::app::shortcuts::midi::Action as Cmd;
                if i == self.track
                    && self
                        .timeline_views
                        .get(self.mode)
                        .is_some_and(|view| view.reveal_channel(ui))
                {
                    row.scroll_to_me(None);
                }
                if i + 1 == self.track {
                    self.shortcuts.tell(&row, &[Cmd::Previous], 0);
                }
                if i == self.track + 1 {
                    self.shortcuts.tell(&row, &[Cmd::Next], 0);
                }
                if row.clicked() {
                    selected = Some(i);
                }
            });
        }
        if let Some(track) = selected {
            self.select_track(track);
        }
        if mix_changed {
            self.audio.sync_channels(&self.p);
            self.history.mark("채널 믹스 변경", None);
            self.dirty = true;
        }
        ui.separator();
        ui.add_enabled_ui(idle, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("+ 채널").clicked() {
                    let name = next_name("채널", self.p.tracks.iter().map(|t| t.name.as_str()));
                    let channel = self.p.track(&name, self.p.tracks[self.track].patch);
                    self.select_track(channel);
                    self.audio.sync_channels(&self.p);
                    self.audio.sync_effects(&self.p);
                    self.clear_note_selection();
                    self.history.mark("채널 추가", None);
                    self.dirty = true;
                }
                if ui
                    .add_enabled(self.p.tracks.len() > 1, Button::new("채널 삭제"))
                    .on_disabled_hover_text("프로젝트에는 채널이 하나 이상 필요합니다")
                    .clicked()
                {
                    self.removal = Some(crate::app::Removal::Channel(self.track));
                }
            });
            let t = &mut self.p.tracks[self.track];
            ui.label("채널 이름");
            let mut changed = ui.text_edit_singleline(&mut t.name).changed();
            ComboBox::from_label("악기")
                .selected_text(&self.p.patches[t.patch].name)
                .show_ui(ui, |ui| {
                    for (i, p) in self.p.patches.iter().enumerate() {
                        if p.auxiliary && i != t.patch {
                            continue;
                        }
                        if ui.selectable_value(&mut t.patch, i, &p.name).changed() {
                            t.use_channel_patch = true;
                            changed = true;
                        }
                    }
                });
            if t.notes.iter().any(|note| note.patch.is_some()) {
                changed |= ui
                    .checkbox(&mut t.use_channel_patch, "모든 음표에 채널 악기 적용")
                    .changed();
            }
            self.ensemble_button(ui, crate::ensemble_ui::Target::Track(self.track));
            if changed {
                self.clear_note_selection();
                self.history.mark("채널 설정 변경", None);
                self.dirty = true;
            }
            ui.collapsing("채널 시간 이동", |ui| {
                let id = ui.id().with(("shift-beats", self.track));
                let mut beats = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(1.);
                let mut include_controls = ui
                    .data(|d| d.get_temp::<bool>(id.with("controls")))
                    .unwrap_or(true);
                ui.checkbox(&mut include_controls, "채널 제어 명령도 이동");
                ui.weak("음수는 앞, 양수는 뒤로 이동합니다.");
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        DragValue::new(&mut beats)
                            .speed(0.125)
                            .range(-1e6..=1e6)
                            .max_decimals(6)
                            .suffix(" 박"),
                    );
                    if ui.button("이동 적용").clicked() {
                        match self.p.shift_track(self.track, beats, include_controls) {
                            Ok(true) => {
                                self.clear_note_selection();
                                self.history.mark("채널 시간 이동", None);
                                self.dirty = true;
                                self.status = crate::app::Status::Message(format!(
                                    "{} · {beats:+}박 이동",
                                    self.p.tracks[self.track].name
                                ));
                            }
                            Ok(false) => {
                                self.status = "이동할 이벤트나 시간 차이가 없습니다.".into()
                            }
                            Err(error) => {
                                self.status = crate::app::Status::Error(error.to_string())
                            }
                        }
                    }
                });
                ui.data_mut(|d| {
                    d.insert_temp(id, beats);
                    d.insert_temp(id.with("controls"), include_controls);
                });
            });
        });
    }
    pub fn output_wave(&self, ui: &mut Ui) {
        if self.reference.is_some() {
            ui.label("모듈 원음은 외부 플레이어에서 재생 중입니다.");
            return;
        }
        let Some(samples) = self.audio.waveform() else {
            feedback(ui, Feedback::Error, &self.audio.status);
            return;
        };
        let size = ui
            .available_rect_before_wrap()
            .intersect(ui.clip_rect())
            .size()
            .max(vec2(8., 32.));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let draw = ui.painter_at(rect);
        draw.rect_filled(rect, 4., WELL);
        let plot = rect.shrink(3.);
        let middle = plot.center().y;
        draw.hline(plot.x_range(), middle, (1., signal::GRID));
        let columns = (plot.width().ceil() as usize).clamp(1, samples.len());
        let mut line = Vec::with_capacity(columns * 2);
        for col in 0..columns {
            let start = col * samples.len() / columns;
            let end = (col + 1) * samples.len() / columns;
            let mut low = start;
            let mut high = start;
            for i in start + 1..end {
                if samples[i] < samples[low] {
                    low = i;
                }
                if samples[i] > samples[high] {
                    high = i;
                }
            }
            for i in [low.min(high), low.max(high)] {
                let x = plot.left() + i as f32 / (samples.len() - 1) as f32 * plot.width();
                line.push(pos2(x, middle - samples[i] * plot.height() * 0.5));
                if low == high {
                    break;
                }
            }
        }
        line.push(pos2(
            plot.right(),
            middle - samples[samples.len() - 1] * plot.height() * 0.5,
        ));
        draw.add(Shape::line(line, Stroke::new(1.5, MINT)));
    }
    pub fn wave(&mut self, ui: &mut Ui, view: &mut View) {
        let root = view
            .pinned
            .filter(|i| *i < self.p.patches.len())
            .unwrap_or_else(|| self.current_patch());
        let audition = (self.mode == 0).then(|| self.audition_note(root)).flatten();
        if let Some(note) = audition {
            crate::region_ui::follow(ui, view, root, note);
        }
        let id = crate::region_ui::selected(ui, view, root)
            .and_then(|i| self.p.patches[root].regions.get(i))
            .map(|r| r.target)
            .unwrap_or_else(|| {
                audition
                    .and_then(|n| self.p.patches[root].keymap.get(&n.key).copied())
                    .unwrap_or(root)
            });
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(view.pinned.is_some(), "뷰 고정")
                .clicked()
            {
                view.pinned = if view.pinned.is_some() {
                    None
                } else {
                    Some(root)
                }
            }
            self.ensemble_button(ui, crate::ensemble_ui::Target::Instrument(root));
            if ui
                .add_enabled(self.idle(), Button::new("음원 교체…"))
                .clicked()
                && let Some(path) =
                    crate::sample_import::dialog(self.file_dialog.clone()).pick_file()
            {
                self.read_file(
                    format!(
                        "음원 읽는 중 · {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    move || crate::sample_import::read(&path),
                    move |app, result| match result {
                        Ok(sample) => {
                            app.p.replace_sample(id, sample);
                            app.history.mark_assets("샘플 교체");
                            app.dirty = true;
                        }
                        Err(e) => app.status = Status::Error(e.to_string()),
                    },
                );
            }
            if ui
                .add_enabled(
                    !self.tr.playing && !self.layout_edit,
                    Button::new(if self.mic.is_some() {
                        "■ 샘플 녹음 완료"
                    } else {
                        "● 마이크"
                    }),
                )
                .clicked()
            {
                if let Some(m) = self.mic.take() {
                    let sample = m.finish();
                    if sample.frames() >= 4 {
                        self.p.replace_sample(self.mic_target, sample);
                        self.history.mark_assets("샘플 교체");
                        self.dirty = true
                    } else {
                        self.status = "녹음된 샘플이 없습니다".into()
                    }
                } else {
                    match Mic::start() {
                        Ok(m) => {
                            self.mic_target = id;
                            self.mic = Some(m)
                        }
                        Err(e) => self.status = Status::Error(e.to_string()),
                    }
                }
            }
        });
        crate::wave_tools::show(self, ui, id);
        let width = ui.available_width();
        if width >= 760. {
            let detail = (width * 0.31).clamp(240., 300.);
            let plot = width - detail - ui.spacing().item_spacing.x;
            let height = ui
                .available_rect_before_wrap()
                .intersect(ui.clip_rect())
                .height()
                .max(0.);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(plot, height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        self.wave_plot(ui, id, view);
                        CollapsingHeader::new("샘플 맵 · 음역과 강약")
                            .id_salt((view.id, root))
                            .default_open(!self.p.patches[root].regions.is_empty())
                            .show(ui, |ui| crate::region_ui::show(self, ui, view, root));
                    },
                );
                ui.allocate_ui_with_layout(vec2(detail, 0.), Layout::top_down(Align::Min), |ui| {
                    self.patch_settings(ui, id, root);
                });
            });
        } else {
            self.wave_plot(ui, id, view);
            CollapsingHeader::new("샘플 맵 · 음역과 강약")
                .id_salt((view.id, root))
                .default_open(!self.p.patches[root].regions.is_empty())
                .show(ui, |ui| crate::region_ui::show(self, ui, view, root));
            ui.separator();
            self.patch_settings(ui, id, root);
        }
    }
    fn patch_settings(&mut self, ui: &mut Ui, id: usize, root: usize) {
        ui.add_enabled_ui(!self.tr.playing, |ui| {
            if crate::patch_ui::instrument_tone(ui, &mut self.p.patches[root]) {
                self.history.mark_assets("악기 설정 변경");
                self.dirty = true;
            }
            let tracker = &mut self.p.patches[root].tracker;
            if let Some(settings) = tracker {
                if crate::tracker_ui::instrument(ui, settings) {
                    self.history.mark_assets("악기 설정 변경");
                    self.dirty = true;
                }
            } else if ui.small_button("트래커 악기 설정 추가").clicked() {
                *tracker = Some(Default::default());
                self.history.mark_assets("악기 설정 변경");
                self.dirty = true;
            }
            if crate::patch_ui::properties(ui, &mut self.p.patches[id]) {
                self.history.mark_assets("악기 설정 변경");
                self.dirty = true;
            }
        });
    }
    fn wave_plot(&mut self, ui: &mut Ui, id: usize, view: &mut View) {
        let colors = WaveformColors::of(ui);
        let p = &mut self.p.patches[id];
        let s = &self.p.samples[p.sample];
        let n = s.frames();
        ui.horizontal_wrapped(|ui| {
            ui.heading(&p.name);
            ui.label(format!("{} ch · {}", s.channels, s.source));
            ui.monospace(format!(
                "{:0.2} s   /   {:0.1} kHz",
                n as f64 / s.rate as f64,
                s.rate as f64 / 1000.
            ));
        });
        let (r, resp) = ui.allocate_exact_size(
            vec2(
                ui.available_width().max(50.),
                (ui.available_height() - 70.).clamp(92., 240.),
            ),
            Sense::click_and_drag(),
        );
        let draw = ui.painter_at(r);
        draw.rect_filled(r, 4., colors.background);
        let visible = ((n as f32 / view.zoom) as usize).max(1);
        let first = (view.offset * (n - visible) as f32) as usize;
        let x = |i: usize| r.left() + (i as f32 - first as f32) / visible as f32 * r.width();
        if p.mode == PlayMode::Loop {
            draw.rect_filled(
                Rect::from_x_y_ranges(x(p.points[1])..=x(p.points[2]), r.y_range()),
                0.,
                colors.loop_fill,
            );
        }
        for j in 0..9 {
            let xx = r.left() + j as f32 * r.width() / 8.;
            draw.vline(xx, r.y_range(), Stroke::new(1., colors.grid));
        }
        let columns = r.width().max(1.) as usize;
        let peaks = view
            .wave_cache
            .columns(ui.ctx(), s, first, visible, columns);
        let scale = r.height() * 0.43;
        if let Some(mut batch) = crate::acceleration::Batch::new(&draw, r) {
            for (j, &[lo, hi]) in peaks.iter().enumerate() {
                let xx = r.left() + j as f32;
                batch.rect(
                    Rect::from_min_max(
                        pos2(xx, r.center().y - hi * scale),
                        pos2(xx + 1., r.center().y - lo * scale + 1.),
                    ),
                    0.,
                    colors.trace,
                );
            }
            draw.add(batch.shape());
        } else {
            for (j, &[lo, hi]) in peaks.iter().enumerate() {
                let xx = r.left() + j as f32;
                draw.line_segment(
                    [
                        pos2(xx, r.center().y - hi * scale),
                        pos2(xx, r.center().y - lo * scale + 1.),
                    ],
                    Stroke::new(1., colors.trace),
                );
            }
        }
        let marks = if p.mode == PlayMode::Loop {
            vec![0, 1, 2, 3]
        } else {
            vec![0, 3]
        };
        for &i in &marks {
            let xx = x(p.points[i]).clamp(r.left(), r.right() - 1.);
            draw.vline(xx, r.y_range(), Stroke::new(1.5, colors.marker));
            draw.text(
                pos2(xx, r.top() + 2.),
                if i == 3 {
                    Align2::RIGHT_TOP
                } else {
                    Align2::LEFT_TOP
                },
                ["시작", "반복 시작", "반복 끝", "종료"][i],
                FontId::proportional(CAPTION),
                colors.marker,
            );
        }
        // Copy the mixer snapshot before painting so the callback can publish its next buffer.
        let positions = self
            .audio
            .cursors
            .lock()
            .map(|cursors| cursors.clone())
            .unwrap_or_default();
        let identity = std::sync::Arc::as_ptr(&s.pcm) as usize;
        for cursor in positions.iter().filter(|c| {
            c.sample_identity == identity
                && (c.patch == id || p.keymap.values().any(|child| *child == c.patch))
        }) {
            if (first..first + visible).contains(&cursor.frame) {
                draw.vline(
                    x(cursor.frame),
                    r.y_range(),
                    Stroke::new(2., colors.playhead),
                );
            }
        }
        if let Some(pos) = resp.interact_pointer_pos() {
            let mem = resp.id.with("handle");
            let index = if resp.drag_started() || resp.clicked() {
                let idx = *marks
                    .iter()
                    .min_by(|a, b| {
                        (x(p.points[**a]) - pos.x)
                            .abs()
                            .total_cmp(&(x(p.points[**b]) - pos.x).abs())
                    })
                    .unwrap();
                ui.data_mut(|d| d.insert_temp(mem, idx));
                idx
            } else {
                ui.data(|d| d.get_temp(mem)).unwrap_or(0)
            };
            if (resp.dragged() || resp.clicked()) && !self.tr.playing {
                let v = (first as f32 + (pos.x - r.left()) / r.width() * visible as f32) as usize;
                let lo = if index == 0 {
                    0
                } else {
                    p.points[index - 1] + 1
                };
                let hi = if index == 3 {
                    n
                } else {
                    p.points[index + 1].saturating_sub(1)
                };
                if lo <= hi {
                    p.points[index] = v.clamp(lo, hi);
                    self.history.mark_assets("악기 설정 변경");
                    self.dirty = true
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            if p.mode == PlayMode::Loop {
                if ui.button("루프 확대").clicked() {
                    let span = (p.points[2] - p.points[1]).max(1);
                    view.zoom = (n as f32 / (span as f32 * 1.2)).clamp(1., 128.);
                    let visible = (n as f32 / view.zoom) as usize;
                    view.offset = p.points[1].saturating_sub(span / 10) as f32
                        / n.saturating_sub(visible).max(1) as f32;
                    view.offset = view.offset.clamp(0., 1.);
                }
                if ui
                    .add_enabled(!self.tr.playing, Button::new("영점 맞춤"))
                    .clicked()
                {
                    let channels = usize::from(s.channels);
                    for marker in [1, 2] {
                        let lo = p.points[marker - 1] + 1;
                        let hi = p.points[marker + 1].saturating_sub(1);
                        let at = p.points[marker];
                        let range =
                            at.saturating_sub(256).max(lo).max(1)..=at.saturating_add(256).min(hi);
                        if let Some(f) = range
                            .filter(|&i| {
                                s.pcm[(i - 1) * channels].is_sign_positive()
                                    != s.pcm[i * channels].is_sign_positive()
                            })
                            .min_by_key(|i| i.abs_diff(at))
                        {
                            p.points[marker] = f;
                            self.history.mark_assets("악기 설정 변경");
                            self.dirty = true;
                        }
                    }
                }
                ui.label("루프 교차 프레임");
                if ui
                    .add_enabled(
                        !self.tr.playing,
                        DragValue::new(&mut p.crossfade).range(0..=(p.points[2] - p.points[1]) / 2),
                    )
                    .changed()
                {
                    self.history.mark_assets("악기 설정 변경");
                    self.dirty = true;
                }
            }
            ui.add(Slider::new(&mut view.zoom, 1.0..=128.).text("확대"));
            if view.zoom > 1. {
                ui.add(Slider::new(&mut view.offset, 0.0..=1.).text("위치"));
            }
        });
    }
    fn instrument_header(&mut self, ui: &mut Ui, show_octave: bool) {
        let q = self
            .map
            .keyboard_pitch("Q", self.surface_octave(self.current_patch(), self.track))
            .filter(|_| show_octave);
        let mut octave_choice = None;
        let p = &self.p.patches[self.current_patch()];
        let family = p.family;
        ui.horizontal_wrapped(|ui| {
            ui.strong(&p.name);
            badge(ui, family.label());
            if let Some(q) = q {
                octave_choice = q_octave_picker(ui, &self.shortcuts, q, p.keyboard_q_octave);
            }
            ui.add(Slider::new(&mut self.audition_strength, 0.0..=1.0).text("입력 세기"));
            if !p.techniques.is_empty() {
                let current = p.technique(self.tr.performance.technique(self.track));
                let mut next = current;
                ComboBox::from_id_salt("play-technique")
                    .selected_text(
                        p.techniques
                            .get(usize::from(current))
                            .map_or("기본", String::as_str),
                    )
                    .show_ui(ui, |ui| {
                        for (i, name) in p.techniques.iter().enumerate() {
                            ui.selectable_value(&mut next, i as u8, name);
                        }
                    });
                if next != current {
                    self.tr.controller(
                        self.track,
                        MixParameter::Technique,
                        f32::from(next),
                        &self.audio.tx,
                    );
                }
            }
        });
        if let Some(octave) = octave_choice {
            self.set_q_octave(octave);
        }
    }
    pub fn instrument(&mut self, ui: &mut Ui) {
        self.zone_mode(ui);
        if self.show_assigned_surfaces() {
            self.assigned_surfaces(ui);
            return;
        }
        let compact = ui
            .available_rect_before_wrap()
            .intersect(ui.clip_rect())
            .height()
            < 110.;
        if !compact {
            self.instrument_header(ui, true);
        }
        let instrument = self.current_patch();
        let active = self.surface_keys((self.mode != 0).then_some(self.track), instrument);
        let mut piano = |ui: &mut Ui| {
            if compact
                && let Some(q) = self
                    .map
                    .keyboard_pitch("Q", self.surface_octave(instrument, self.track))
                && let Some(octave) = q_octave_picker(
                    ui,
                    &self.shortcuts,
                    q,
                    self.p.patches[instrument].keyboard_q_octave,
                )
            {
                self.set_q_octave(octave);
            }
            let patch = &self.p.patches[instrument];
            let technique = patch.technique(self.tr.performance.technique(self.track));
            crate::piano::show(
                ui,
                instrument,
                patch,
                technique,
                self.piano_shortcuts(self.track, instrument),
                &active,
            )
        };
        let surface = if compact {
            ui.horizontal_top(piano).inner
        } else {
            piano(ui)
        };
        if let Some((response, zones)) = surface {
            self.surface_input(ui, response, zones, self.track, instrument);
        } else {
            ui.weak("현재 주법에 배정된 연주음이 없습니다.");
        }
        if compact {
            self.instrument_header(ui, false);
        }
    }
    pub fn inputs(&mut self, ui: &mut Ui) {
        ScrollArea::vertical()
            .id_salt("inputs")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.input_panel(ui);
                ui.strong("아미고 인스트루먼트");
                if self.server.is_none() {
                    if ui.button("연결 열기").clicked() {
                        self.launch_server()
                    }
                } else if let Some(s) = &self.server {
                    let count = self
                        .routes
                        .keys()
                        .filter(|name| name.starts_with("Phone "))
                        .count();
                    if count > 0 {
                        ui.small(format!("연결됨 · {count}대"));
                    } else {
                        ui.small("연결 대기 중");
                    }
                    if let Some(reason) = s.last_issue() {
                        ui.colored_label(
                            Palette::of(ui).warning,
                            format!("마지막 연결 문제 · {reason}"),
                        );
                    }
                    if let Some(err) = &s.discovery_error {
                        feedback(ui, Feedback::Error, format!("자동 검색 불가 · {err}"));
                    } else {
                        let nearby = s.pairing.nearby();
                        if nearby.is_empty() && count == 0 {
                            feedback(ui, Feedback::Waiting, "폰에서 뮤지션에 연결을 열어 주세요.");
                        } else if !nearby.is_empty() {
                            ui.label("근처 인스트루먼트");
                        }
                        for phone in nearby {
                            ui.label(phone);
                        }
                    }
                    ui.label("수동 연결 주소");
                    ui.monospace(&s.address);
                    ui.colored_label(Palette::of(ui).warning, format!("코드  {}", s.pin));
                    if ui.button("모든 연결 닫기").clicked() {
                        self.close_connections()
                    }
                }
            });
    }
    pub fn notes(&mut self, ui: &mut Ui) {
        let editable = self.idle() && !self.layout_edit;
        if self.mode == 2 {
            use crate::app::shortcuts::midi::Action as Cmd;
            ui.horizontal_wrapped(|ui| {
                for (label, cmd) in [
                    ("복사", Cmd::CopyBlocks),
                    ("잘라내기", Cmd::CutBlocks),
                    ("붙여넣기", Cmd::PasteBlocks),
                ] {
                    let available = if cmd == Cmd::PasteBlocks {
                        !self.note_clipboard.is_empty()
                    } else {
                        !self.note_selection.is_empty()
                    };
                    let button = ui.add_enabled(editable && available, Button::new(label));
                    self.shortcuts.tell(&button, &[cmd], 0);
                    if button.clicked() {
                        self.block_clipboard(ui, cmd);
                    }
                }
            });
        }
        ui.add_enabled_ui(editable, |ui| crate::note_tools::show(self, ui));
        if self.note_selection.len() > 1 {
            let anchor = self.p.tracks[self.track].notes[self.selected_note].len;
            let mut length = anchor;
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}개 음표 선택", self.note_selection.len()));
                let changed = ui
                    .add_enabled(
                        editable,
                        DragValue::new(&mut length)
                            .range(0.001..=1e5)
                            .speed(0.01)
                            .prefix("공통 길이 (박) ")
                            .update_while_editing(false),
                    )
                    .changed();
                let normalize = ui
                    .add_enabled(editable, Button::new("선택 음표 길이 맞추기"))
                    .clicked();
                if changed
                    || normalize
                        && self
                            .note_selection
                            .iter()
                            .any(|&i| self.p.tracks[self.track].notes[i].len != length)
                {
                    self.remember_channel_edit("선택 음표 길이 변경");
                    for &i in &self.note_selection {
                        self.p.tracks[self.track].notes[i].len = length;
                    }
                }
            });
            return;
        }
        let track = &mut self.p.tracks[self.track];
        ui.strong(&track.name);
        let mut changed = false;
        let mut note_action = "음표 편집";
        ui.add_enabled_ui(editable, |ui| {
            if ui.button("＋ 음표").clicked() {
                note_action = "음표 추가";
                self.selected_note = track.notes.len();
                track.notes.push(Note {
                    pitch_curve: None,
                    articulation: None,
                    at: self.tr.beat,
                    len: 1.,
                    key: 60,
                    strength: DIGITAL_STRENGTH,
                    patch: None,
                });
                changed = true;
            }
            if track.notes.is_empty() {
                feedback(ui, Feedback::Empty, "이 채널에 기록된 음표가 없습니다.");
                return;
            }
            self.selected_note = self.selected_note.min(track.notes.len() - 1);
            ui.horizontal_wrapped(|ui| {
                ui.label("음표 번호");
                if ui
                    .add(DragValue::new(&mut self.selected_note).range(0..=track.notes.len() - 1))
                    .changed()
                {
                    self.note_selection = std::collections::BTreeSet::from([self.selected_note]);
                }
                if ui.button("삭제").clicked() {
                    note_action = "음표 삭제";
                    track.notes.remove(self.selected_note);
                    self.selected_note =
                        self.selected_note.min(track.notes.len().saturating_sub(1));
                    changed = true;
                }
            });
            if let Some(note) = track.notes.get_mut(self.selected_note) {
                ui.push_id((self.track, self.selected_note), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (value, label, range) in [
                            (&mut note.at, "시작 박 ", 0.0..=1e6),
                            (&mut note.len, "길이 (박) ", 0.001..=1e5),
                        ] {
                            changed |= ui
                                .add(
                                    DragValue::new(value)
                                        .range(range)
                                        .speed(0.001)
                                        .clamp_existing_to_range(false)
                                        .max_decimals(9)
                                        .prefix(label)
                                        .custom_formatter(|v, _| v.to_string())
                                        .custom_parser(|s| {
                                            s.trim().parse::<f64>().ok().filter(|n| n.is_finite())
                                        })
                                        .update_while_editing(false),
                                )
                                .on_hover_text("클릭해서 박 단위 숫자 입력 · Enter로 적용")
                                .changed();
                        }
                        changed |= ui
                            .add(DragValue::new(&mut note.key).range(0..=127).prefix("음 "))
                            .changed();
                        ui.label(note_name(note.key));
                        let mut strength = note.strength;
                        if ui
                            .add(
                                DragValue::new(&mut strength)
                                    .range(0.0..=1.0)
                                    .speed(0.005)
                                    .prefix("세기 "),
                            )
                            .changed()
                        {
                            note.strength = strength;
                            changed = true;
                        }
                    })
                });
                if ui
                    .push_id(("note-pitch", self.track, self.selected_note), |ui| {
                        crate::note_pitch::show(ui, note, self.tr.beat, self.note_snap)
                    })
                    .inner
                {
                    changed = true;
                    note_action = "음높이 곡선 편집";
                }
                let instrument = if track.use_channel_patch {
                    track.patch
                } else {
                    note.patch.unwrap_or(track.patch)
                };
                if note.articulation.is_none()
                    && self.p.patches[instrument].tracker.is_some()
                    && ui.small_button("트래커 음표 표현 추가").clicked()
                {
                    note.articulation = Some(Default::default());
                    changed = true;
                }
                if let Some(a) = &mut note.articulation {
                    changed |= crate::tracker_ui::note(ui, a);
                }
            }
        });
        if changed {
            let index = self.selected_note;
            self.clear_note_selection();
            if index < self.p.tracks[self.track].notes.len() {
                self.selected_note = index;
                self.note_selection.insert(index);
            }
            self.history.mark(note_action, Some(self.track));
            self.dirty = true;
        }
    }
    pub fn controls(&mut self, ui: &mut Ui) {
        let channel = self.track;
        ui.strong(format!("곡 제어 · {}", self.p.tracks[channel].name));
        ui.collapsing("연주 컨트롤러", |ui| {
            use crate::app::shortcuts::midi::Action as Midi;
            for (param, action) in [
                (MixParameter::Pan, Midi::Pan),
                (MixParameter::Volume, Midi::Automation),
                (MixParameter::Dynamics, Midi::Dynamics),
                (MixParameter::Pressure, Midi::Pressure),
                (MixParameter::Wheel, Midi::Wheel),
                (MixParameter::Brightness, Midi::Brightness),
                (MixParameter::Bend, Midi::Bend),
                (MixParameter::Expression, Midi::Expression),
            ] {
                let mut value = self.tr.live_value(channel, param);
                let response =
                    ui.add(Slider::new(&mut value, 0.0..=param.max_percent()).text(param.label()));
                self.shortcuts.learn_menu(&response, action, channel + 1);
                if response.changed() {
                    self.tr.controller(channel, param, value, &self.audio.tx);
                }
            }
        });
        self.command_table(ui, crate::command_ui::CommandScope::Timeline);
    }
}

impl Studio {
    pub fn space_channels(&mut self, ui: &mut Ui) {
        let mut selected = self.track;
        for (i, track) in self.p.tracks.iter().enumerate() {
            let patch = &self.p.patches[track.patch].name;
            let mut label = format!("{:02}   {}", i + 1, track.name);
            if patch != &track.name {
                label.push_str(" · ");
                label.push_str(patch);
            }
            if list_row(ui, selected == i, true, |ui| row_label(ui, &label))
                .on_hover_text(&label)
                .clicked()
            {
                selected = i;
            }
        }
        self.select_track(selected);
    }
    pub fn space_editor(&mut self, ui: &mut Ui) {
        use crate::command_ui::{CommandEditor, CommandScope, position_action};
        use amm_runtime::spatial::Automation;
        let track = &self.p.tracks[self.track];
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("{:02}   {}", self.track + 1, track.name));
            ui.weak(format!("악기 · {}", self.p.patches[track.patch].name));
        });
        if ui
            .add_enabled(self.idle(), Button::new("이 박에 채널 위치 명령 추가…"))
            .on_hover_text("현재 재생 위치에 도착할 방위각·거리·높이와 변화 방식을 설정합니다.")
            .clicked()
        {
            let position = Automation::new(&self.p).at(&self.p, self.track, self.tr.beat);
            self.command_editor = Some(CommandEditor::new(
                CommandScope::Timeline,
                self.tr.beat,
                position_action(self.track, position),
            ));
        }
        let positions = self.p.tracks.iter().enumerate().map(|(i, t)| {
            if self.tr.playing {
                self.tr.spatial_position(&self.p, i)
            } else {
                t.position
            }
        });
        let mut next = if self.tr.playing {
            self.tr.spatial_position(&self.p, self.track)
        } else {
            track.position
        };
        let changed = ui
            .add_enabled_ui(!self.tr.playing, |ui| {
                crate::spatial_editor::edit(ui, self.track, &mut next, positions)
            })
            .inner;
        if changed {
            self.p.tracks[self.track].position = next;
            let _ = self
                .audio
                .tx
                .send(amm_runtime::mixer::Sound::ClearAnimatedPositions);
            self.audio.sync_channels(&self.p);
            self.history.mark("채널 공간 배치", None);
            self.dirty = true;
        }
    }
}
