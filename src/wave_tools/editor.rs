//! 파형 패널 내부의 편집 도구. 여러 탭이 같은 음원을 표시해도 선택·확대·미리 듣기는 독립적이다.
use super::{Clip, Filter, Operation, plot::Plot, process, slice_kit};
use crate::formula_input::Number;
use crate::{
    app::{Status, Studio},
    audio::Sound,
    display_cache::Wave,
    project::{Patch, PlayMode, Sample, note_name},
    ui_components::badge,
    ui_theme::Palette,
};
use amm_runtime::{mixer::NoteOn, spatial::Easing};
use eframe::egui::*;
use std::{
    ops::Range,
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Edit,
    Fade,
    Analyze,
    Stretch,
    Gain,
    Filter,
    Split,
}

#[derive(Clone)]
pub(crate) struct Editor {
    id: usize,
    plot: Plot,
    view_id: u64,
    visible: bool,
    tool: Tool,
    beats: u16,
    slices: usize,
    length: f64,
    semi: f64,
    curve: Easing,
    gain: f32,
    filter: Filter,
    hz: f32,
    pub(super) pitch: Option<u8>,
    looping: bool,
    audition: Option<(Instant, u64)>,
    millis: bool,
}

pub(crate) fn open(app: &mut Studio, id: usize, view_id: u64, cache: Wave) -> Option<Box<Editor>> {
    let p = &app.p.patches[id];
    let frames = app.p.samples[p.sample].frames();
    if frames == 0 {
        app.status = Status::Error("비어 있는 음원입니다.".into());
        return None;
    }
    let plot = Plot::new(p.points[0]..p.points[3], frames, cache);
    app.wave_focus = Some(view_id);
    crate::compute::prepare();
    app.status = "드래그로 선택 · 더블클릭 전체 선택 · Ctrl+휠 확대 · 휠 이동".into();
    Some(Box::new(Editor {
        id,
        plot,
        view_id,
        visible: false,
        tool: Tool::Edit,
        beats: 4,
        slices: 8,
        length: 100.,
        semi: 0.,
        curve: Easing::Linear,
        gain: 0.,
        filter: Filter::Low,
        hz: 3000.,
        pitch: None,
        looping: false,
        audition: None,
        millis: false,
    }))
}

// 원래 악기의 이펙트, 릴리스, 루프 등은 잠시 우회한다. PCM은 복사하지 않는다.
pub(crate) fn preview(
    p: &Patch,
    s: &Sample,
    id: usize,
    voice: u64,
    range: Range<usize>,
    repeat: bool,
) -> NoteOn {
    let mut patch = p.clone();
    patch.points = [range.start, range.start, range.end, range.end];
    patch.mode = if repeat {
        PlayMode::Loop
    } else {
        PlayMode::OneShot
    };
    patch.attack = 0.;
    patch.crossfade = 0;
    patch.gain = 1.;
    patch.default_level = 1.;
    patch.dynamic = None;
    patch.ensemble = None;
    patch.sample_loops = None;
    patch.tracker = None;
    patch.tone = None;
    patch.macro_fx = None;
    patch.soundfont = None;
    // Off로 이 미리 듣기만 즉시 해제한다. 동시에 누른 건반은 계속 울려야 한다.
    patch.fade_on_release = Some(true);
    patch.release = 0.004;
    NoteOn {
        member: None,
        identity: (id, p.root),
        articulation: None,
        pitch_curve: None,
        id: voice,
        channel: None,
        patch_id: id,
        patch,
        sample: s.clone(),
        key: p.root,
        velocity: 1.,
    }
}

impl Editor {
    fn stop(&mut self, tx: &Sender<Sound>) {
        if let Some((_, voice)) = self.audition.take() {
            let _ = tx.send(Sound::Off(voice));
        }
    }
    pub(crate) fn finish_frame(&mut self, tx: &Sender<Sound>) {
        if !std::mem::take(&mut self.visible) {
            self.stop(tx);
        }
    }
    fn play(&mut self, app: &mut Studio) {
        if self.audition.is_some() {
            self.stop(&app.audio.tx);
            return;
        }
        if !app.audio.output_available() {
            app.status = Status::Error("오디오 출력 장치를 확인하세요.".into());
            return;
        }
        let voice = app.next_preview_id();
        let p = &app.p.patches[self.id];
        let mut range = self.plot.range.clone();
        if range.is_empty() {
            range.end = self.plot.frames;
        }
        if range.is_empty() {
            return;
        }
        let sound = preview(
            p,
            &app.p.samples[p.sample],
            self.id,
            voice,
            range,
            self.looping,
        );
        if app.audio.tx.send(Sound::On(Box::new(sound))).is_ok() {
            self.audition = Some((Instant::now(), voice));
        }
    }
    fn cursor(&mut self, app: &Studio, s: &Sample) -> Option<usize> {
        let list = app.audio.cursors.try_lock().ok()?;
        if let Some((since, voice)) = self.audition {
            if let Some(c) = list.iter().find(|c| c.voice == voice) {
                return Some(c.frame);
            }
            if since.elapsed() > Duration::from_millis(300) {
                self.audition = None;
            }
        }
        // 같은 음원을 건반으로 연주할 때도 위치를 보여주되, 패널의 재생 상태와 섞지 않는다.
        let pcm = std::sync::Arc::as_ptr(&s.pcm) as usize;
        list.iter()
            .rev()
            .find(|c| c.patch == self.id && c.sample_identity == pcm)
            .map(|c| c.frame)
    }

    fn select_buttons(&mut self, ui: &mut Ui, p: &Patch) {
        if ui
            .button(crate::i18n::tr("전체 선택"))
            .on_hover_text("Ctrl+A")
            .clicked()
        {
            self.plot.range = 0..self.plot.frames;
        }
        if ui.button(crate::i18n::tr("재생 구간")).clicked() {
            self.plot.range = p.points[0]..p.points[3];
        }
        if p.mode == PlayMode::Loop && ui.button(crate::i18n::tr("반복 구간")).clicked() {
            self.plot.range = p.points[1]..p.points[2];
        }
    }
    fn amplitude_button(&mut self, ui: &mut Ui) {
        ui.allocate_ui(vec2(88., ui.spacing().interact_size.y), |ui| {
            ComboBox::from_id_salt("amplitude")
                .width(88.)
                .selected_text(format!(
                    "{} ×{}",
                    crate::i18n::tr("진폭"),
                    self.plot.amplitude
                ))
                .show_ui(ui, |ui| {
                    for scale in [1, 2, 4, 8, 16] {
                        ui.selectable_value(
                            &mut self.plot.amplitude,
                            scale,
                            format!("{} ×{scale}", crate::i18n::tr("진폭")),
                        );
                    }
                })
                .response
                .on_hover_text(crate::i18n::tr(
                    "세로 배율만 조절합니다. 음량은 바뀌지 않습니다.",
                ));
        });
    }
    // PCM 교체 후에는 편집 결과만 선택한다. 잘라내기는 잘라낸 자리에 커서를 남긴다.
    pub(super) fn after_edit(&mut self, frames: usize, range: Range<usize>) {
        self.pitch = None;
        self.plot.after_edit(frames, range);
    }

    fn clipboard_buttons(&self, ui: &mut Ui, app: &Studio) -> Option<Action> {
        let idle = app.idle();
        let clip = app.wave_clipboard.as_ref();
        let r = &self.plot.range;
        let mut action = None;
        let can_cut =
            !r.is_empty() && (r.len() == self.plot.frames || self.plot.frames - r.len() >= 4);
        if ui
            .add_enabled(idle && !r.is_empty(), Button::new(crate::i18n::tr("복사")))
            .on_hover_text(crate::i18n::tr(
                "Ctrl+C · 선택한 파형을 다른 악기에서도 사용합니다.",
            ))
            .clicked()
        {
            action = Some(Action::Copy);
        }
        if ui
            .add_enabled(idle && can_cut, Button::new(crate::i18n::tr("잘라내기")))
            .on_hover_text(crate::i18n::tr(
                "Ctrl+X · 복사하고 뒤 소리를 앞으로 당깁니다.",
            ))
            .clicked()
        {
            action = Some(Action::Process(Operation::Cut));
        }
        let label = if r.is_empty() {
            "현재 커서에 삽입"
        } else {
            "선택 구간을 교체"
        };
        let paste = match (clip.is_some(), r.is_empty()) {
            (false, _) => "붙여넣기",
            (true, true) => "붙여넣기 · 삽입",
            (true, false) => "붙여넣기 · 교체",
        };
        if ui
            .add_enabled(idle && clip.is_some(), Button::new(crate::i18n::tr(paste)))
            .on_hover_text(format!("Ctrl+V · {}", crate::i18n::tr(label)))
            .on_disabled_hover_text(crate::i18n::tr("먼저 파형을 복사하세요."))
            .clicked()
        {
            action = Some(Action::Process(Operation::Paste));
        }
        action
    }

    fn source_info(ui: &mut Ui, p: &Patch, s: &Sample, clip: Option<&Clip>) {
        if let Some(clip) = clip {
            ui.colored_label(
                Palette::of(ui).accent,
                format!("{:.1} ms", clip.duration_ms()),
            )
            .on_hover_text(format!(
                "{} · {}",
                crate::i18n::tr("클립보드"),
                clip.description()
            ));
        }
        ui.separator();
        let spec = format!(
            "{} · {} Hz · {:.3} s",
            if s.channels == 1 {
                crate::i18n::tr("모노").to_owned()
            } else {
                format!("{} ch", s.channels)
            },
            s.rate,
            s.frames() as f64 / s.rate as f64
        );
        ui.add(Label::new(format!("{}   ·   {spec}", p.name)).truncate())
            .on_hover_text(format!("{} · {spec}\n{}", p.name, s.source));
    }

    fn zoom_buttons(&mut self, ui: &mut Ui) {
        if ui
            .button("−")
            .on_hover_text(crate::i18n::tr("축소"))
            .clicked()
        {
            self.plot.zoom(0.5, 0.5);
        }
        if ui
            .button("＋")
            .on_hover_text(crate::i18n::tr("확대"))
            .clicked()
        {
            self.plot.zoom(2., 0.5);
        }
        if ui.button(crate::i18n::tr("선택 확대")).clicked() {
            self.plot.fit();
        }
        if ui.button(crate::i18n::tr("전체 보기")).clicked() {
            self.plot.view = 0..self.plot.frames;
        }
    }

    pub(crate) fn show(&mut self, app: &mut Studio, ui: &mut Ui, id: usize) -> bool {
        self.visible = true;
        let p = &app.p.patches[id];
        let s = &app.p.samples[p.sample];
        let n = s.frames();
        if n == 0 {
            self.stop(&app.audio.tx);
            return true;
        }
        let changed = self.id != id || self.plot.source_changed(s);
        if changed || !app.idle() {
            self.stop(&app.audio.tx);
            self.pitch = None;
        }
        if self.id != id || n != self.plot.frames {
            self.id = id;
            self.plot = Plot::new(p.points[0]..p.points[3], n, Wave::default());
        }
        let cursor = self.cursor(app, s);
        let before = self.plot.range.clone();
        // 여러 편집 탭 중 마지막으로 클릭한 곳만 클립보드 명령을 한 번 처리한다.
        let hovered = ui.rect_contains_pointer(ui.clip_rect());
        if hovered && ui.input(|i| i.pointer.primary_pressed()) {
            app.wave_focus = Some(self.view_id);
        }

        let keys = ui.is_enabled()
            && app.wave_focus == Some(self.view_id)
            && app.idle()
            && !ui.input(|i| i.pointer.primary_down())
            && !ui.ctx().text_edit_focused()
            && !Popup::is_any_open(ui.ctx())
            && ui.ctx().memory(|m| m.top_modal_layer().is_none());
        let pressed = |k: Key, mods: Modifiers| {
            keys && ui.input(|i| {
                i.events.iter().any(|event| match event {
                    Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } => *key == k && modifiers.matches_exact(mods),
                    _ => false,
                })
            })
        };
        let mut action = if keys {
            ui.input(|i| i.events.iter().find_map(clipboard_key))
        } else {
            None
        };
        let mut play = hovered && pressed(Key::Space, Modifiers::NONE);
        if pressed(Key::A, Modifiers::COMMAND) {
            self.plot.range = 0..n;
        }
        // 낮은 도크에서도 클립보드와 실제 파형이 한 화면에 들어가도록 한다.
        let short = ui.clip_rect().height() < 185.;
        let compact = ui.clip_rect().height() < 255. || ui.available_width() < 540.;
        let mut close = false;
        ui.spacing_mut().item_spacing.y = 4.;
        let top = ui.cursor().top();
        let colors = Palette::of(ui);
        ui.horizontal_wrapped(|ui| {
            close = ui
                .button(crate::i18n::tr("← 편집 완료"))
                .on_hover_text(crate::i18n::tr("기본 파형과 악기 설정으로 돌아갑니다."))
                .clicked();
            let button = Button::new(
                RichText::new(if self.audition.is_some() {
                    crate::i18n::tr("■ 정지")
                } else {
                    crate::i18n::tr("▸ 듣기")
                })
                .strong()
                .color(colors.accent),
            )
            .fill(colors.selected);
            play |= ui
                .add_enabled(app.idle(), button)
                .on_hover_text(crate::i18n::tr(
                    "Space · 선택 구간 또는 커서부터 끝까지 듣기",
                ))
                .clicked();
            if ui
                .toggle_value(&mut self.looping, crate::i18n::tr("반복 듣기"))
                .on_hover_text(crate::i18n::tr(
                    "반복점을 바꾸지 않고 선택 구간만 되풀이합니다.",
                ))
                .changed()
                && self.audition.is_some()
            {
                play = true;
                self.stop(&app.audio.tx);
            }
            ui.separator();
            if !compact {
                self.select_buttons(ui, p);
                ui.separator();
            }
            if short {
                action = self.clipboard_buttons(ui, app).or(action);
            } else {
                self.zoom_buttons(ui);
            }
            if let Some((kbps, selected)) =
                crate::mix_ui::sample_menu(ui, app.idle(), !self.plot.range.is_empty())
            {
                action = Some(Action::Export(kbps, selected));
            }
            if !compact {
                self.amplitude_button(ui);
            }
        });
        if close {
            self.stop(&app.audio.tx);
            if app.wave_focus == Some(self.view_id) {
                app.wave_focus = None;
            }
            app.status = "파형 편집을 마쳤습니다.".into();
            return true;
        }
        if !short {
            ui.horizontal_wrapped(|ui| {
                action = self.clipboard_buttons(ui, app).or(action);
                Self::source_info(ui, p, s, app.wave_clipboard.as_ref());
            });
        }
        // 도크의 ScrollArea 내부 높이는 무한대이므로 실제 패널의 높이를 사용한다.
        let remaining = ui.clip_rect().height() - (ui.cursor().top() - top);
        let h = if compact {
            // 좁은 창은 구간 버튼 한 줄을 파형 아래로 내린다.
            (remaining - 132.).max(98.)
        } else {
            (remaining - 100.).max(124.)
        };
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), h),
            Layout::top_down(Align::Min),
            |ui| self.plot.show(ui, s, p, cursor),
        );
        if short {
            ui.horizontal_wrapped(|ui| {
                self.zoom_buttons(ui);
                Self::source_info(ui, p, s, app.wave_clipboard.as_ref());
            });
        }
        if compact {
            ui.horizontal_wrapped(|ui| {
                self.select_buttons(ui, p);
                self.amplitude_button(ui);
            });
        }
        let action = ui
            .add_enabled_ui(app.idle(), |ui| {
                ui.push_id(("wave-tools", id), |ui| self.tools(ui, p, s))
                    .inner
            })
            .inner
            .or(action);
        if self.plot.range != before {
            self.stop(&app.audio.tx);
            self.pitch = None;
        }
        if let Some(action) = action {
            self.execute(app, ui.ctx(), action);
        } else if play && app.idle() {
            self.play(app);
        }
        false
    }
}

// winit은 표준 키를 Copy/Cut/Paste로 치환한다. PCM은 앱 내부에만 두고
// 시스템 클립보드에는 출처 표시만 써서 외부 텍스트를 붙일 때의 오작동을 막는다.
const CLIP_LABEL: &str = "아미고 뮤지션 · 파형 구간";
fn clipboard_key(event: &Event) -> Option<Action> {
    let key = match event {
        Event::Copy => Key::C,
        Event::Cut => Key::X,
        Event::Paste(text) if text == CLIP_LABEL => Key::V,
        Event::Key {
            key: Key::Delete,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } if modifiers.is_none() => return Some(Action::Process(Operation::Delete)),
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } if (modifiers.ctrl || modifiers.command) && !modifiers.shift && !modifiers.alt => *key,
        _ => return None,
    };
    match key {
        Key::C => Some(Action::Copy),
        Key::X => Some(Action::Process(Operation::Cut)),
        Key::V => Some(Action::Process(Operation::Paste)),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Action {
    Export(u16, bool),
    Copy,
    Process(Operation),
    Split,
    Loop,
    Root(u8),
}

fn boundary(
    ui: &mut Ui,
    label: &str,
    value: &mut usize,
    lo: usize,
    hi: usize,
    rate: u32,
    millis: bool,
) {
    ui.label(crate::i18n::tr(label));
    if millis {
        // 표시 자릿수 때문에 편집하지 않은 경계가 반올림되지 않도록 한다.
        let scale = 1000. / rate as f64;
        let mut ms = *value as f64 * scale;
        if ui
            .add(
                Number::new(&mut ms)
                    .derived(format!("{} * 1000 / {rate}", *value), scale)
                    .id_salt((rate, label))
                    .range(lo as f64 * scale..=hi as f64 * scale)
                    .speed(scale)
                    .fixed_decimals(3),
            )
            .changed()
        {
            *value = ((ms / scale).round() as usize).clamp(lo, hi);
        }
    } else {
        ui.add(Number::new(value).id_salt(label).range(lo..=hi));
    }
}

impl Editor {
    fn tools(&mut self, ui: &mut Ui, p: &Patch, s: &Sample) -> Option<Action> {
        let n = s.frames();
        let r = &mut self.plot.range;
        ui.horizontal_wrapped(|ui| {
            badge(ui, crate::i18n::tr("선택"));
            ui.selectable_value(&mut self.millis, false, crate::i18n::tr("프레임"));
            ui.selectable_value(&mut self.millis, true, "ms");
            ui.separator();
            boundary(ui, "시작", &mut r.start, 0, r.end, s.rate, self.millis);
            boundary(ui, "끝", &mut r.end, r.start, n, s.rate, self.millis);
            ui.separator();
            if ui
                .add_enabled(
                    !Range::is_empty(r),
                    Button::new(crate::i18n::tr("영점 맞춤")),
                )
                .on_hover_text(crate::i18n::tr("선택 양 끝을 가까운 영점으로 이동합니다."))
                .clicked()
            {
                if let Some(f) = super::crossing(s, r.start, 0, r.end - 1) {
                    r.start = f;
                }
                if let Some(f) = super::crossing(s, r.end, r.start + 1, n) {
                    r.end = f;
                }
            }
            ui.weak(if r.start == r.end {
                "커서부터 재생".to_string()
            } else {
                format!(
                    "길이 {:.3} ms · {} f",
                    r.len() as f64 * 1000. / s.rate as f64,
                    r.len()
                )
            });
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for (tool, name) in [
                (Tool::Edit, "구간 편집"),
                (Tool::Gain, "음량"),
                (Tool::Stretch, "길이 · 음높이"),
                (Tool::Filter, "필터"),
                (Tool::Fade, "페이드"),
                (Tool::Analyze, "반복 · 분석"),
                (Tool::Split, "분할"),
            ] {
                ui.selectable_value(&mut self.tool, tool, name);
            }
        });
        let len = r.len();
        let unlocked = p.sample_loops.is_none();
        let deletable = len > 0 && n - len >= 4;
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            let mut button = |ui: &mut Ui, title: &str, enabled: bool, op: Operation| {
                if ui
                    .add_enabled(enabled, Button::new(crate::i18n::tr(title)))
                    .clicked()
                {
                    action = Some(Action::Process(op));
                }
            };
            match self.tool {
                Tool::Edit => {
                    button(ui, "구간만 남기기", len >= 4 && len < n, Operation::Trim);
                    button(ui, "삭제", deletable, Operation::Delete);
                    button(ui, "무음", len > 0, Operation::Silence);
                    button(ui, "역재생", len >= 4, Operation::Reverse);
                    button(ui, "정규화", len >= 4, Operation::Normalize);
                    if s.channels > 1
                        && ui
                            .add_enabled(
                                len == n && len >= 4,
                                Button::new(crate::i18n::tr("모노 변환")),
                            )
                            .on_hover_text(crate::i18n::tr("모든 채널의 평균으로 합칩니다."))
                            .on_disabled_hover_text(crate::i18n::tr("음원 전체를 선택하세요."))
                            .clicked()
                    {
                        action = Some(Action::Process(Operation::Mono));
                    }
                }
                Tool::Gain => {
                    ui.add(
                        Number::slider(&mut self.gain, -60.0..=24.)
                            .suffix(" dB")
                            .fixed_decimals(1),
                    )
                    .on_hover_text(crate::i18n::tr(
                        "선택한 소리만 줄이거나 키웁니다. 범위를 넘는 피크는 ±1로 제한합니다.",
                    ));
                    for (label, gain) in [("−6 dB", -6.), ("0 dB", 0.), ("+6 dB", 6.)] {
                        if ui.button(label).clicked() {
                            self.gain = gain;
                        }
                    }
                    button(
                        ui,
                        "음량 적용",
                        len > 0 && self.gain != 0.,
                        Operation::Gain(self.gain),
                    );
                    ui.weak(format!("×{:.2}", 10f32.powf(self.gain / 20.)));
                }
                Tool::Filter => {
                    ComboBox::from_id_salt("pcm-filter")
                        .width(133.)
                        .selected_text(crate::i18n::tr(self.filter.label()))
                        .show_ui(ui, |ui| {
                            for f in Filter::ALL {
                                ui.selectable_value(
                                    &mut self.filter,
                                    f,
                                    crate::i18n::tr(f.label()),
                                );
                            }
                        });
                    let ceiling = (s.rate as f32 * 0.49).min(22000.);
                    if self.filter.frequency() {
                        self.hz = self.hz.min(ceiling);
                        ui.add(
                            Number::slider(&mut self.hz, 10f32.min(ceiling)..=ceiling)
                                .logarithmic(true)
                                .suffix(" Hz")
                                .max_decimals(1),
                        );
                    }
                    button(
                        ui,
                        "필터 적용",
                        len > 0,
                        Operation::Filter(self.filter, self.hz),
                    );
                    ui.weak(match self.filter {
                        Filter::Low => "높은 소리 줄이기",
                        Filter::High => "낮은 소리 줄이기",
                        Filter::Notch => "지정 주파수 줄이기",
                        Filter::Dc => "파형 중심을 0으로",
                        Filter::Invert => "파형 위아래 뒤집기",
                    });
                }
                Tool::Fade => {
                    button(ui, "페이드 인", len >= 4, Operation::Fade(true, self.curve));
                    button(
                        ui,
                        "페이드 아웃",
                        len >= 4,
                        Operation::Fade(false, self.curve),
                    );
                    crate::command_ui::curve_picker(ui, &mut self.curve);
                }
                Tool::Analyze => {
                    button(ui, "반복점 찾기", unlocked && len >= 512, Operation::Loop);
                    button(ui, "기준음 추정", len >= 4, Operation::Pitch);
                    button(ui, "BPM 추정", len >= 4, Operation::Attacks(false));
                    if ui
                        .add_enabled(
                            unlocked && len >= 4,
                            Button::new(crate::i18n::tr("선택을 반복점으로")),
                        )
                        .clicked()
                    {
                        action = Some(Action::Loop);
                    }
                    if let Some(note) = self.pitch
                        && ui
                            .button(format!("{} 기준음 적용", note_name(note)))
                            .clicked()
                    {
                        action = Some(Action::Root(note));
                    }
                    ui.separator();
                    ui.add(
                        Number::new(&mut self.beats)
                            .range(1..=512)
                            .suffix(&format!(" {}", crate::i18n::tr("박"))),
                    );
                    if len > 0 {
                        ui.weak(format!(
                            "{:.2} BPM",
                            60. * self.beats as f64 * s.rate as f64 / len as f64
                        ))
                        .on_hover_text(crate::i18n::tr("선택 구간이 입력한 박 수일 때의 템포"));
                    }
                }
                Tool::Stretch => {
                    ui.add(
                        Number::slider(&mut self.length, 50.0..=200.)
                            .suffix("%")
                            .max_decimals(1),
                    )
                    .on_hover_text(crate::i18n::tr(
                        "음높이를 유지하며 선택한 구간의 길이를 조정합니다.",
                    ));
                    ui.add(
                        Number::new(&mut self.semi)
                            .range(-12.0..=12.)
                            .speed(0.1)
                            .suffix(&format!(" {}", crate::i18n::tr("반음"))),
                    );
                    let ratio = self.length / 100.;
                    let enough = (len as f64 * ratio).round() >= 128.
                        && (len as f64 / 2f64.powf(self.semi / 12.)).round() >= 128.;
                    if enough {
                        ui.weak(format!(
                            "→ {:.1} ms",
                            len as f64 * ratio * 1000. / s.rate as f64
                        ));
                    } else {
                        ui.weak(crate::i18n::tr("128프레임 이상 필요"));
                    }
                    button(
                        ui,
                        "구간 적용",
                        enough && (ratio != 1. || self.semi != 0.),
                        Operation::Resize(ratio, self.semi),
                    );
                    button(
                        ui,
                        "변환 악기 추가",
                        enough,
                        Operation::Stretch(ratio, self.semi),
                    );
                    if ui.button(crate::i18n::tr("초기화")).clicked() {
                        self.length = 100.;
                        self.semi = 0.;
                    }
                }
                Tool::Split => {
                    button(
                        ui,
                        "타격점 분할 악기 추가",
                        len >= 4,
                        Operation::Attacks(true),
                    );
                    ui.add(
                        Number::new(&mut self.slices)
                            .range(2..=48)
                            .suffix(crate::i18n::tr(" 등분")),
                    );
                    if ui
                        .add_enabled(
                            len >= self.slices * 4,
                            Button::new(crate::i18n::tr("분할 악기 추가")),
                        )
                        .on_hover_text(crate::i18n::tr(
                            "같은 음원을 나누어 C4부터 반음씩 배치합니다.",
                        ))
                        .clicked()
                    {
                        action = Some(Action::Split);
                    }
                }
            }
        });
        if !unlocked && self.tool == Tool::Analyze {
            ui.weak(crate::i18n::paragraph(
                ui,
                "별도 트래커 루프가 있어 반복점 설정은 잠겨 있습니다.",
            ));
        }
        action
    }

    fn execute(&mut self, app: &mut Studio, ctx: &Context, action: Action) {
        if matches!(action, Action::Copy | Action::Process(Operation::Cut)) {
            let range = self.plot.range.clone();
            if range.is_empty() {
                app.status = "먼저 복사할 구간을 선택하세요.".into();
                return;
            }
            if matches!(action, Action::Process(Operation::Cut))
                && range.len() != self.plot.frames
                && self.plot.frames - range.len() < 4
            {
                app.status = Status::Error("자른 뒤 네 프레임 이상 남겨 주세요.".into());
                return;
            }
            let clip = Clip::new(&app.p.samples[app.p.patches[self.id].sample], range);
            app.status = Status::Message(format!("파형 복사 · {}", clip.description()));
            app.wave_clipboard = Some(clip);
            ctx.copy_text(CLIP_LABEL.into());
            if matches!(action, Action::Copy) {
                return;
            }
        }
        self.stop(&app.audio.tx);
        self.pitch = None;
        let Range { start, end } = self.plot.range;
        let id = self.id;
        let label = match action {
            Action::Copy => return,
            Action::Export(kbps, selected) => {
                app.export_sample(id, selected.then_some(start..end), kbps);
                return;
            }
            Action::Process(op) => {
                process(app, self.view_id, id, start, end, op);
                return;
            }
            Action::Split => {
                app.patch = slice_kit(&mut app.p, id, start, end, self.slices);
                "분할 악기 추가"
            }
            Action::Loop => {
                let p = &mut app.p.patches[id];
                p.points = [p.points[0].min(start), start, end, p.points[3].max(end)];
                p.mode = PlayMode::Loop;
                p.crossfade = p.crossfade.min((end - start) / 2);
                "선택 구간 반복 설정"
            }
            Action::Root(note) => {
                app.p.patches[id].root = note;
                "기준음 적용"
            }
        };
        app.history.mark_assets(label);
        app.dirty = true;
        app.status = Status::Message(format!("{label} 완료"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amm_runtime::mixer::Mixer;

    #[test]
    fn clipboard_supports_winit_and_key_events_but_not_unrelated_text() {
        let key = |key, repeat| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::CTRL,
        };
        for event in [Event::Copy, key(Key::C, false)] {
            assert!(matches!(clipboard_key(&event), Some(Action::Copy)));
        }
        for event in [Event::Cut, key(Key::X, false)] {
            assert!(matches!(
                clipboard_key(&event),
                Some(Action::Process(Operation::Cut))
            ));
        }
        for event in [Event::Paste(CLIP_LABEL.into()), key(Key::V, false)] {
            assert!(matches!(
                clipboard_key(&event),
                Some(Action::Process(Operation::Paste))
            ));
        }
        assert!(clipboard_key(&Event::Paste("다른 텍스트".into())).is_none());
        assert!(clipboard_key(&key(Key::V, true)).is_none());
    }
    #[test]
    fn preview_stop_leaves_other_notes_playing() {
        let project = crate::project::Project::studio();
        let p = &project.patches[0];
        let s = &project.samples[p.sample];
        let mut mixer = Mixer::new(s.rate, 2);
        for repeat in [true, false] {
            mixer.apply(
                [1, 2].map(|id| Sound::On(Box::new(preview(p, s, 0, id, 100..10000, repeat)))),
            );
            mixer.render_output(256, |_, _| {});
            mixer.apply([Sound::Off(1)]);
            mixer.render_output(512, |_, _| {});
            assert_eq!(
                mixer.cursors().map(|c| c.voice).collect::<Vec<_>>(),
                vec![2]
            );
            mixer.apply([Sound::Clear]);
        }
    }
    #[test]
    fn audition_uses_only_selected_frames_and_never_modifies_patch() {
        let project = crate::project::Project::studio();
        let p = &project.patches[0];
        let s = &project.samples[p.sample];
        let old = p.points;
        for repeat in [false, true] {
            let mut mixer = Mixer::new(s.rate, 2);
            mixer.apply([Sound::On(Box::new(preview(p, s, 0, 1, 4096..4608, repeat)))]);
            assert_eq!(mixer.cursors().next().unwrap().frame, 4096);
            let mut peak = 0f32;
            mixer.render_output(256, |_, f| peak = peak.max(f[0].abs()));
            assert!(peak > 0.);
            assert!((4096..4608).contains(&mixer.cursors().next().unwrap().frame));
            mixer.render_output(1024, |_, _| {});
            assert_eq!(mixer.cursors().next().map(|c| c.frame).is_some(), repeat);
            assert_eq!(p.points, old);
        }
    }
}
