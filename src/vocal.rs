//! 불러온 원음과 후보는 편집기 안에서만 유지한다. 사용자가 명시적으로 채택할 때만
//! 실제 악보에 새 트랙을 만들고 한 번의 실행 취소에 필요한 자산을 기록한다.
mod dsp;
mod hpss;
#[cfg(feature = "ace-lego")]
mod separate;

use crate::{
    app::Studio,
    arrange::audio,
    audio::Sound,
    audio_export::{Output, Wave, flac},
    busy::Task,
    formula_input::Number,
    i18n::tr,
    project::{Note, Project, Sample, note_name},
};
use amm_runtime::{
    SongTime,
    spatial::{Easing, Layout},
};
use anyhow::{Result, ensure};
use dsp::{Analysis, HOP, Settings};
use eframe::egui::{self, Ui};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

fn check(stop: &AtomicBool) -> Result<()> {
    ensure!(!stop.load(Ordering::Relaxed), "{}", tr("취소"));
    Ok(())
}

enum Outcome {
    Source(String, Sample),
    Analyzed(Analysis),
    Corrected(Sample),
    Parts(Vec<(String, Sample)>, String),
    Saved,
}

#[derive(Default)]
pub(crate) struct State {
    task: Option<Task<Outcome>>,
    source: Option<(String, Sample)>,
    preview: Option<u64>,
    preview_when_ready: bool,
    analysis: Option<Analysis>,
    selected: usize,
    input_patch: Option<usize>,
    settings: Settings,
    corrected: Option<Sample>,
    scale: usize,
    patch: Option<usize>,
    parts: Vec<(String, Sample)>,
    #[cfg(feature = "ace-lego")]
    targets: [bool; 12],
    #[cfg(feature = "ace-lego")]
    raw_stems: bool,
    message: String,
}

fn save(s: &Sample, dest: &Path, compressed: bool, stop: &AtomicBool) -> Result<()> {
    use tempfile::NamedTempFile;
    let mut file = NamedTempFile::new_in(dest.parent().unwrap_or(Path::new(".")))?;
    if compressed {
        ensure!(s.pcm.iter().all(|v| v.abs() <= 1.), "FLAC · > 0 dBFS → WAV");
        flac::write(
            file.as_file_mut(),
            s.channels as usize,
            s.rate,
            24,
            Default::default(),
            |write| {
                for block in s.pcm.chunks(4096 * s.channels as usize) {
                    check(stop)?;
                    let integer: Vec<_> = block
                        .iter()
                        .map(|v| (v * 8388608.).round().clamp(-8388608., 8388607.) as i32)
                        .collect();
                    write(&integer)?;
                }
                Ok(())
            },
        )?;
    } else {
        let layout = if s.channels == 1 {
            Layout::Mono
        } else {
            Layout::Stereo
        };
        let mut wav = Wave::new(
            file.as_file_mut(),
            Output {
                rate: s.rate,
                layout,
                ..Default::default()
            },
        )?;
        for block in s.pcm.chunks(8192) {
            check(stop)?;
            wav.floats(block)?;
        }
        wav.finish()?;
    }
    check(stop)?;
    file.persist_noclobber(dest)?;
    Ok(())
}

fn add_notes(p: &mut Project, patch: usize, start: f64, a: &Analysis) -> usize {
    let time = SongTime::new(p, 0);
    let zero = time.seconds(start);
    let beat = |i: usize| time.beat_at_seconds(zero + i as f64 * HOP);
    let t = p.track(tr("보컬"), patch);
    for r in &a.regions {
        let at = beat(r.first);
        p.tracks[t].notes.push(Note {
            at,
            len: beat(r.end) - at,
            key: r.key,
            strength: 0.8,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
    }
    t
}

fn completed(app: &mut Studio, t: usize) {
    app.history.mark_assets("보컬");
    app.audio.sync_channels(&app.p);
    app.audio.sync_effects(&app.p);
    app.clear_note_selection();
    app.select_track(t);
    app.dirty = true;
}

fn append(app: &mut Studio, items: &[(String, Sample)]) {
    let t = app.p.tracks.len();
    for (name, sample) in items {
        let patch = audio::store(&mut app.p, name, sample.clone(), 0);
        audio::place(&mut app.p, patch, app.tr.beat, None);
    }
    completed(app, t);
}

/// 다른 모드로 이동할 때 보컬 미리 듣기만 멈춘다. 오래 걸리는 분석은 유지하되
/// 돌아왔을 때 예전 작업이 갑자기 소리를 내지 않도록 자동 재생 요청은 취소한다.
pub(crate) fn leave(app: &mut Studio) {
    app.vocal.preview_when_ready = false;
    if let Some(id) = app.vocal.preview.take() {
        let _ = app.audio.tx.send(Sound::Off(id));
    }
}

fn stop_preview(app: &Studio, state: &mut State) {
    if let Some(id) = state.preview.take() {
        let _ = app.audio.tx.send(Sound::Off(id));
    }
}

fn listen(app: &mut Studio, state: &mut State, s: &Sample) {
    stop_preview(app, state);
    let id = app.next_preview_id();
    let patch = app.current_patch();
    let mut voice =
        crate::wave_tools::preview(&app.p.patches[patch], s, patch, id, 0..s.frames(), false);
    voice.patch.clip = None;
    voice.patch.synth = None;
    let _ = app.audio.tx.send(Sound::On(Box::new(voice)));
    state.preview = Some(id);
}

fn scale_name(k: usize) -> String {
    if k == 0 {
        return tr("반음계").into();
    }
    let root = note_name(60 + (k - 1) as u8 % 12);
    format!(
        "{} {}",
        root.trim_end_matches('4'),
        if k <= 12 { "Major" } else { "Minor" }
    )
}

// 그래프에는 검출한 주파수 궤적과 보정 목표를 겹쳐 표시한다. 가로 좌표는 녹음 시각이다.
fn plot(ui: &mut Ui, a: &mut Analysis, selected: &mut usize) -> bool {
    let mut changed = false;
    let span = a.curve.len();
    let active = &a.regions[*selected];
    let from = if span > 1500 {
        active.first.saturating_sub(500).min(span - 1500)
    } else {
        0
    };
    let to = (from + 1500).min(span);
    let center = active.pitch;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 174.), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let sx = |i: usize| rect.left() + rect.width() * (i as f32 - from as f32) / (to - from) as f32;
    let sy = |key: f32| rect.center().y + (center - key) * 6.;
    p.rect_filled(rect, 4., ui.visuals().extreme_bg_color);
    let grid = ui.visuals().widgets.noninteractive.bg_stroke;
    for key in 0..=127 {
        p.hline(rect.x_range(), sy(key as f32), grid);
    }
    for (i, r) in a.regions.iter_mut().enumerate() {
        if r.end <= from || r.first >= to {
            continue;
        }
        let bounds = egui::Rect::from_min_max(
            egui::pos2(sx(r.first), sy(r.key as f32) - 3.),
            egui::pos2(sx(r.end), sy(r.key as f32) + 3.),
        )
        .intersect(rect);
        if !bounds.is_positive() {
            continue;
        }
        let resp = ui.interact(
            bounds,
            ui.id().with(("pitch", i)),
            egui::Sense::click_and_drag(),
        );
        if resp.clicked() || resp.dragged() {
            *selected = i;
        }
        if resp.dragged()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let key = (center + (rect.center().y - pos.y) / 6.)
                .round()
                .clamp((r.pitch - 6.).ceil(), (r.pitch + 6.).floor()) as u8;
            changed |= key != r.key;
            r.key = key;
        }
        p.rect_filled(
            bounds,
            2.,
            ui.visuals()
                .selection
                .bg_fill
                .gamma_multiply(if *selected == i { 1. } else { 0.45 }),
        );
    }
    for (i, pair) in a.curve[from..to].windows(2).enumerate() {
        if pair[0] > 0. && pair[1] > 0. {
            p.line_segment(
                [
                    egui::pos2(sx(from + i), sy(pair[0])),
                    egui::pos2(sx(from + i + 1), sy(pair[1])),
                ],
                (1.4, ui.visuals().text_color()),
            );
        }
    }
    let i = *selected;
    // 검출된 유성 구간 안에서만 길이를 바꾼다. 경계 밖의 숨소리는 보정하지 않는다.
    let [min, max] = a.regions[i].detected;
    let r = &mut a.regions[i];
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "{}  {:+.1} ¢",
            note_name(r.key),
            100. * (r.pitch - r.key as f32)
        ));
        changed |= ui
            .add(
                Number::new(&mut r.key)
                    .range((r.pitch - 6.).ceil() as u8..=(r.pitch + 6.).floor() as u8),
            )
            .changed();
        ui.label(tr("시작"));
        changed |= ui
            .add(
                Number::new(&mut r.first)
                    .range(min..=r.end - 1)
                    .suffix(" ×10 ms"),
            )
            .changed();
        ui.label(tr("끝"));
        changed |= ui
            .add(
                Number::new(&mut r.end)
                    .range(r.first + 1..=max)
                    .suffix(" ×10 ms"),
            )
            .changed();
    });
    changed
}

impl State {
    fn start(&mut self, work: impl FnOnce(&AtomicBool) -> Result<Outcome> + Send + 'static) {
        if self.task.is_some() {
            return;
        }
        self.message.clear();
        match Task::interruptible("amigo-vocal", work) {
            Ok(job) => self.task = Some(job),
            Err(e) => self.message = e.to_string(),
        }
    }

    fn poll(&mut self, app: &mut Studio, ui: &mut Ui) {
        let Some(job) = &self.task else { return };
        let percent = job.progress.percent();
        let Some(result) = job.poll() else {
            ui.horizontal_wrapped(|ui| {
                let (_, rect) = ui.allocate_space(egui::vec2(38., 38.));
                crate::busy::paint(ui, rect, percent);
                if ui.button(tr("취소")).clicked() {
                    self.task = None;
                }
            });
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            return;
        };
        self.task = None;
        match result {
            Ok(Outcome::Source(name, s)) if s.frames() > 0 && (1..=2).contains(&s.channels) => {
                *self = Self {
                    input_patch: self.input_patch,
                    source: Some((name, s)),
                    ..Default::default()
                };
                #[cfg(feature = "ace-lego")]
                {
                    self.targets[0] = true;
                }
            }
            Ok(Outcome::Source(..)) => self.message = tr("모노 / 스테레오").into(),
            Ok(Outcome::Analyzed(a)) => {
                self.selected = 0;
                self.analysis = Some(a);
                self.corrected = None;
            }
            Ok(Outcome::Corrected(s)) => {
                if std::mem::take(&mut self.preview_when_ready) && app.idle() {
                    listen(app, self, &s);
                }
                self.corrected = Some(s)
            }
            Ok(Outcome::Parts(items, warnings)) => {
                self.parts = items;
                self.message = warnings;
            }
            Ok(Outcome::Saved) => self.message = tr("저장 완료").into(),
            Err(e) => self.message = format!("{e:#}"),
        }
    }

    fn controls(&mut self, app: &mut Studio, ui: &mut Ui, s: &Sample) {
        let Some(a) = &mut self.analysis else { return };
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} {}", tr("음표"), a.regions.len()));
            ui.add(
                Number::new(&mut self.selected)
                    .range(0..=a.regions.len() - 1)
                    .prefix("#"),
            );
            if ui.button(tr("자동 선택")).clicked() {
                self.scale = dsp::suggest(&a.regions);
            }
            if ui.available_rect_before_wrap().width() < 120. {
                ui.end_row();
            }
            egui::ComboBox::from_id_salt("vocal-scale")
                .truncate()
                .selected_text(scale_name(self.scale))
                .show_ui(ui, |ui| {
                    for k in 0..=24 {
                        ui.selectable_value(&mut self.scale, k, scale_name(k));
                    }
                });
            if ui.button(tr("자동 보정")).clicked() {
                for r in &mut a.regions {
                    r.key = dsp::nearest(r.pitch.round() as u8, self.scale);
                }
                changed = true;
            }
        });
        changed |= plot(ui, a, &mut self.selected);
        let before = self.settings;
        // 수식 슬라이더는 내부에서 한 줄을 차지하므로 좁은 폭에서는 직접 행을 나눈다.
        let mut sliders = |ui: &mut Ui| {
            if ui
                .button(tr("자동"))
                .on_hover_text(format!("{} · {}", tr("보정 강도"), tr("도달 시간")))
                .clicked()
            {
                let (amount, attack) = dsp::estimate_correction(&a.regions);
                self.settings.amount = amount;
                self.settings.attack = attack;
            }

            ui.add(
                Number::slider(&mut self.settings.amount, 0.0..=100.)
                    .text(tr("보정 강도"))
                    .suffix("%"),
            );
            ui.add(
                Number::slider(&mut self.settings.attack, 0.0..=500.)
                    .text(tr("도달 시간"))
                    .suffix(" ms"),
            );
            ui.add(
                Number::slider(&mut self.settings.vibrato, 0.0..=100.)
                    .text(tr("비브라토"))
                    .suffix("%"),
            );
        };
        if ui.available_rect_before_wrap().width() < 1050. {
            ui.vertical(|ui| {
                ui.spacing_mut().slider_width = ui
                    .spacing()
                    .slider_width
                    .min((ui.available_width() - 250.).max(48.));
                sliders(ui)
            });
        } else {
            ui.horizontal(sliders);
        }
        crate::command_ui::curve_picker(ui, &mut self.settings.ease);
        if changed || before != self.settings {
            self.corrected = None;
        }
        let mut render = false;
        ui.horizontal_wrapped(|ui| {
            render = ui.button(tr("보정 듣기")).clicked();
            let patch = *self.patch.get_or_insert_with(|| app.current_patch());
            if app.p.patches.get(patch).is_none_or(|q| q.clip.is_some()) {
                self.patch = Some(
                    app.p
                        .patches
                        .iter()
                        .position(|q| q.clip.is_none())
                        .unwrap_or(0),
                );
            }
            let patch = self.patch.as_mut().unwrap();
            if ui.available_rect_before_wrap().width() < 148. {
                ui.end_row();
            }
            egui::ComboBox::from_id_salt("vocal-patch")
                .truncate()
                .width(136.)
                .selected_text(&app.p.patches[*patch].name)
                .show_ui(ui, |ui| {
                    for (j, v) in app.p.patches.iter().enumerate() {
                        if v.clip.is_none() {
                            ui.selectable_value(patch, j, &v.name);
                        }
                    }
                });
            if ui
                .add_enabled(
                    app.p.patches[*patch].clip.is_none(),
                    egui::Button::new(tr("음표로 변환")),
                )
                .clicked()
            {
                let t = add_notes(&mut app.p, *patch, app.tr.beat, a);
                completed(app, t);
            }
        });
        if render {
            self.preview_when_ready = true;
            let a = a.clone();
            let s = s.clone();
            let settings = self.settings;
            self.start(move |stop| dsp::correct(s, &a, settings, stop).map(Outcome::Corrected));
        }
    }
}

pub(crate) fn ui(app: &mut Studio, ui: &mut Ui) {
    let mut state = std::mem::take(&mut app.vocal);
    state.poll(app, ui);
    if !state.message.is_empty() {
        ui.label(&state.message);
    }
    if state.preview.is_some() && (state.task.is_some() || !app.idle()) {
        stop_preview(app, &mut state);
    }
    let ready = app.idle() && state.task.is_none();
    ui.add_enabled_ui(ready, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("가져오기")).clicked()
                && let Some(path) = app.sample_dialog().pick_file()
            {
                stop_preview(app, &mut state);
                state.start(move |_| {
                    Ok(Outcome::Source(
                        path.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        crate::sample_import::read(&path)?,
                    ))
                });
            }
            let which = state
                .input_patch
                .filter(|&i| i < app.p.patches.len())
                .unwrap_or_else(|| app.current_patch());
            if ui.available_rect_before_wrap().width() < 154. {
                ui.end_row();
            }
            egui::ComboBox::from_id_salt("source-patch")
                .truncate()
                .width(142.)
                .selected_text(&app.p.patches[which].name)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.input_patch, None, tr("선택 악기"));
                    for (i, q) in app.p.patches.iter().enumerate() {
                        if q.synth.is_none() {
                            ui.selectable_value(&mut state.input_patch, Some(i), &q.name);
                        }
                    }
                });
            if ui
                .add_enabled(
                    app.p.patches[which].synth.is_none(),
                    egui::Button::new(tr("음원")),
                )
                .clicked()
            {
                stop_preview(app, &mut state);
                let q = &app.p.patches[which];
                if let Some(src) = app.p.samples.get(q.sample) {
                    let sample = src.clone();
                    let name = q.name.clone();
                    let range = q.points[0]..q.points[3];
                    state.start(move |_| {
                        use crate::project::Pcm;
                        let ch = sample.channels as usize;
                        let mut s = sample;
                        ensure!(
                            range.end <= s.frames() && !range.is_empty(),
                            "{}",
                            tr("음원")
                        );
                        if range != (0..s.frames()) {
                            s.pcm = Arc::new(Pcm::from_values(
                                s.pcm[range.start * ch..range.end * ch].to_vec(),
                            ));
                        }
                        Ok(Outcome::Source(name, s))
                    });
                }
            }
        });
        let Some((name, s)) = state.source.clone() else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} · {:.2} s · {:.2} ♩",
                name,
                s.frames() as f64 / s.rate as f64,
                app.tr.beat
            ));
            if ui.button(tr("원음 듣기")).clicked() {
                listen(app, &mut state, &s);
            }
            if ui.button(tr("정지")).clicked() {
                stop_preview(app, &mut state);
            }
            if ui.button(tr("자동 분석")).clicked() {
                let s = s.clone();
                state.start(move |stop| dsp::analyze(s, stop).map(Outcome::Analyzed));
            }
        });
        state.controls(app, ui, &s);
        let mut results = vec![];
        if let Some(sample) = state.corrected.clone() {
            results.push((format!("{name} · {}", tr("보컬")), sample));
        }
        #[cfg(feature = "ace-lego")]
        separate::controls(ui, &mut state, &s);
        if ui
            .button(format!("HPSS · {} + {}", tr("타악기"), tr("반주")))
            .clicked()
        {
            state.start(move |stop| {
                hpss::split(s, stop).map(|parts| Outcome::Parts(parts, String::new()))
            });
        }
        if state.parts.len() > 1 && ui.button(tr("전체 추가")).clicked() {
            append(app, &state.parts);
        }
        results.extend(state.parts.iter().cloned());
        for (label, sample) in results {
            ui.push_id(&label, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&label);
                    if ui.button(tr("미리 듣기")).clicked() {
                        listen(app, &mut state, &sample);
                    }
                    if ui.button(tr("새 채널")).clicked() {
                        append(app, &[(label.clone(), sample.clone())]);
                    }
                    for ext in ["wav", "flac"] {
                        if ui.button(ext.to_uppercase()).clicked()
                            && let Some(path) = app
                                .file_dialog
                                .clone()
                                .add_filter(ext, &[ext])
                                .set_file_name(format!(
                                    "{}.{ext}",
                                    crate::audio_export::file_label(&label)
                                ))
                                .save_file()
                        {
                            let sample = sample.clone();
                            state.start(move |stop| {
                                save(&sample, &path, ext == "flac", stop)?;
                                Ok(Outcome::Saved)
                            });
                        }
                    }
                })
            });
        }
    });
    app.vocal = state;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Pcm, PcmFormat};
    fn tone(hz: f64) -> Sample {
        let pcm = (0..48000)
            .flat_map(|i| {
                let v = if (4800..43200).contains(&i) {
                    (0.5 * (hz * std::f64::consts::TAU * i as f64 / 48000.).sin()) as f32
                } else {
                    0.
                };
                [v, -v]
            })
            .collect();
        Sample {
            rate: 48000,
            channels: 2,
            format: PcmFormat::F32,
            source: String::new(),
            pcm: Arc::new(Pcm::from_values(pcm)),
        }
    }
    #[test]
    fn pitch_silence_cancellation_and_tempo_map() -> Result<()> {
        let stop = AtomicBool::new(false);
        assert!(dsp::analyze(tone(0.), &stop).is_err());
        assert!(dsp::analyze(tone(440.), &AtomicBool::new(true)).is_err());
        let a = dsp::analyze(tone(440.), &stop)?;
        assert_eq!(a.regions.len(), 1);
        let r = &a.regions[0];
        assert!((r.pitch - 69.).abs() < 0.05);
        assert!(r.first.abs_diff(10) <= 2 && r.end.abs_diff(90) <= 2);
        let mut p = Project::studio();
        let t = add_notes(&mut p, 0, 4., &a);
        p.validate()?;
        let n = &p.tracks[t].notes[0];
        let time = SongTime::new(&p, 0);
        assert_eq!(n.key, 69);
        assert!((time.seconds(n.at) - time.seconds(4.) - 0.1).abs() < 0.03);
        assert!((time.seconds(n.at + n.len) - time.seconds(n.at) - 0.8).abs() < 0.04);
        Ok(())
    }
    #[test]
    fn correction_changes_pitch_preserving_time_phase_and_breaths() -> Result<()> {
        let stop = AtomicBool::new(false);
        let s = tone(450.);
        let a = dsp::analyze(s.clone(), &stop)?;
        let mut settings = Settings {
            amount: 0.,
            attack: 20.,
            vibrato: 90.,
            ease: Easing::Ease,
        };
        let dry = dsp::correct(s.clone(), &a, settings, &stop)?;
        assert!(Arc::ptr_eq(&dry.pcm, &s.pcm));
        settings.amount = 100.;
        for ease in Easing::ALL {
            settings.ease = ease;
            let corrected = dsp::correct(s.clone(), &a, settings, &stop)?;
            let post = dsp::analyze(corrected.clone(), &stop)?;
            let r = post.regions.iter().max_by_key(|r| r.end - r.first).unwrap();
            assert!((r.pitch - 69.).abs() < 0.08, "{ease:?} {}", r.pitch);
            assert_eq!(corrected.frames(), s.frames());
            assert_eq!(&corrected.pcm[..8000], &s.pcm[..8000]);
            assert_eq!(&corrected.pcm[88000..], &s.pcm[88000..]);
            assert!(
                corrected
                    .pcm
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .all(|pair| pair[0].is_finite() && pair[0] == -pair[1])
            );
        }
        Ok(())
    }
    #[test]
    fn save_candidates_never_replaces_a_file() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = tone(256.);
        for flac in [true, false] {
            let path = dir.path().join(if flac { "tone.flac" } else { "tone.wav" });
            let stop = AtomicBool::new(false);
            save(&s, &path, flac, &stop)?;
            assert!(save(&tone(0.), &path, flac, &stop).is_err());
            let loaded = crate::sample_import::read(&path)?;
            assert_eq!(
                (s.frames(), s.channels, s.rate),
                (loaded.frames(), loaded.channels, loaded.rate)
            );
            assert!(
                s.pcm
                    .iter()
                    .zip(loaded.pcm.iter())
                    .all(|(a, b)| (a - b).abs() < 0.000001)
            );
        }
        Ok(())
    }

    #[test]
    fn harmonics_vibrato_and_automatic_settings() -> Result<()> {
        let mut phase = 0f64;
        let mut values = vec![];
        for key in [60., 64., 67., 72.] {
            for n in 0..24000 {
                let x = n as f64 / 48000.;
                let hz = 440.
                    * 2f64.powf((key - 69. + 0.2 * (x * std::f64::consts::TAU * 5.).sin()) / 12.);
                phase += std::f64::consts::TAU * hz / 48000.;
                values.push(
                    (0.22 * phase.sin() + 0.34 * (phase * 2.).sin() + 0.17 * (phase * 3.).sin())
                        as f32,
                );
            }
            values.extend([0.; 4800]);
        }
        let s = Sample {
            rate: 48000,
            channels: 1,
            format: PcmFormat::F32,
            source: String::new(),
            pcm: Arc::new(Pcm::from_values(values)),
        };
        let a = dsp::analyze(s, &AtomicBool::new(false))?;
        assert_eq!(
            a.regions.iter().map(|n| n.key).collect::<Vec<_>>(),
            [60, 64, 67, 72]
        );
        assert_eq!(dsp::suggest(&a.regions), 1);
        let (strength, attack) = dsp::estimate_correction(&a.regions);
        assert!((45.0..=58.).contains(&strength) && (65.0..=85.).contains(&attack));
        Ok(())
    }

    #[test]
    fn hpss_reconstructs_stereo_and_isolates_transient() -> Result<()> {
        let mut s = tone(300.);
        let mut p = s.pcm.to_vec();
        p[48000] += 0.9;
        s.pcm = Arc::new(Pcm::from_values(p));
        let result = hpss::split(s.clone(), &AtomicBool::new(false))?;
        let transient = &result[0].1.pcm;
        let steady = &result[1].1.pcm;
        assert!(transient[48000] > 0.6);
        assert!(transient[19000..30000].iter().all(|x| x.abs() < 0.01));
        assert!(
            s.pcm
                .iter()
                .enumerate()
                .all(|(i, x)| (transient[i] + steady[i] - x).abs() < 1e-6)
        );
        Ok(())
    }

    #[test]
    #[ignore = "opens local audio and input devices"]
    fn editor_preview_and_append_undo() -> Result<()> {
        let ctx = egui::Context::default();
        let mut editor = Studio::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        editor.mode = crate::layout::VOCAL_MODE;
        let original = tone(450.);
        let analysis = dsp::analyze(original.clone(), &AtomicBool::new(false))?;
        let corrected = dsp::correct(
            original.clone(),
            &analysis,
            Settings::default(),
            &AtomicBool::new(false),
        )?;
        editor.vocal.source = Some(("테스트".into(), original.clone()));
        editor.vocal.analysis = Some(analysis.clone());
        editor.vocal.corrected = Some(corrected.clone());
        editor.vocal.parts = hpss::split(original.clone(), &AtomicBool::new(false))?;
        crate::i18n::check_layouts(&ctx, &[(320., 640.), (520., 640.), (960., 640.)], |u| {
            let width = u.available_width();
            egui::ScrollArea::vertical().show(u, |u| {
                ui(&mut editor, u);
                assert!(
                    u.min_rect().right() <= width + 1.,
                    "{} / {width} · {}",
                    u.min_rect().right(),
                    tr("보컬")
                );
            });
        });
        let mut state = std::mem::take(&mut editor.vocal);
        listen(&mut editor, &mut state, &original);
        assert!(state.preview.is_some());
        state.preview_when_ready = true;
        editor.vocal = state;
        leave(&mut editor);
        assert!(editor.vocal.preview.is_none() && !editor.vocal.preview_when_ready);
        let before = (editor.p.samples.len(), editor.p.tracks.len());
        editor.tr.beat = 5.;
        append(&mut editor, &[("보컬".into(), corrected)]);
        editor.p.validate()?;
        assert_eq!(editor.p.tracks[before.1].notes[0].at, 5.);
        editor.history.finish(&editor.p);

        let undo = editor.history.restore(0)?;
        assert_eq!(before, (undo.samples.len(), undo.tracks.len()));
        let after = editor.history.target(true).unwrap();
        let redo = editor.history.restore(after)?;
        assert_eq!(
            (before.0 + 1, before.1 + 1),
            (redo.samples.len(), redo.tracks.len())
        );
        redo.validate()
    }
}
