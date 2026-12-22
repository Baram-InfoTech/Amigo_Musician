//! 공연 중에는 편집 중인 악보를 건드리지 않는다. 실제 도달한 전환만 기록하고,
//! 사용자가 채택할 때 독립적인 음표와 음량·패닝 자동화로 펼친다.
use crate::{
    app::{Status, Studio},
    formula_input::Number,
    i18n::tr,
    project::{Action, Control, MixParameter, Note, Project},
};
use amm_runtime::{
    spatial::Easing,
    stage::{self, Clip, Notice, Remote, Request, Scene},
};
use eframe::egui::{self, Ui};
use std::collections::BTreeMap;
use std::time::Duration;
#[derive(Default)]
pub(crate) struct State {
    revision: usize,
    adjustments: Vec<stage::Adjustment>,
    remote: Option<Remote>,
    events: Vec<Notice>,
    take: Vec<Notice>,
    end: f64,
    record: bool,
    selected: usize,
    track: usize,
    grid: Option<f64>,
    start: f64,
    bars: usize,
    editor: bool,
    pub(crate) suggestion: Vec<Scene>,
    gains: BTreeMap<usize, f32>,
    pub(crate) intensity: Option<f32>,
    game: bool,
}
impl State {
    pub(crate) fn gain(&self, t: usize) -> f32 {
        self.gains.get(&t).copied().unwrap_or(1.)
    }
    fn poll(&mut self, now: f64) {
        if let Some(r) = &self.remote {
            for c in r.changes.try_iter() {
                if self.record {
                    self.adjustments.push(c)
                }
            }
            for e in r.events.try_iter() {
                if self.record && !e.queued {
                    self.take.push(e)
                }
                if e.stinger {
                    self.events.retain(|v| !v.stinger || v.scene != e.scene);
                } else if e.queued {
                    self.events
                        .retain(|v| !v.queued || e.track.is_some() && v.track != e.track);
                } else {
                    self.events
                        .retain(|v| !v.queued || v.track != e.track || v.at > e.at + 1e-7);
                }
                self.events.push(e);
            }
            // 선행 렌더가 끝나도 실제 재생 바늘이 경계를 넘을 때까지 이전 장면을 표시한다.
            let mut seen = std::collections::HashSet::new();
            let mut all = false;
            self.events.reverse();
            self.events.retain(|e| {
                if e.queued || e.at > now || e.stinger {
                    return true;
                }
                if all {
                    return false;
                }
                if let Some(t) = e.track {
                    seen.insert(t)
                } else {
                    all = true;
                    true
                }
            });
            self.events.reverse();
        }
    }
    fn status(&self, clip: Option<&Clip>, s: usize, t: usize, now: f64) -> (u32, f32) {
        let mut out = (0, 0.);
        for v in &self.events {
            if v.track.is_some_and(|i| i != t) {
                continue;
            }
            if v.queued || v.at > now + 1e-6 {
                if v.scene == Some(s) {
                    out.0 = 1
                } else if out.0 == 2 && !v.stinger {
                    out.0 = 3
                }
            } else if v.scene == Some(s) {
                if let Some(c) = clip {
                    let progress = (now - v.at) / c.beats;
                    out = if progress >= 1. && (!c.repeat || v.stinger) {
                        (0, 0.)
                    } else {
                        (2, progress.fract() as f32)
                    };
                }
            } else if !v.stinger {
                out = (0, 0.)
            }
        }
        out
    }
}
fn control(app: &mut Studio, track: Option<usize>, kind: i32, value: f32) {
    let s = app.p.song_info.scenes.get(app.live.selected);
    let (beats, easing) = s.map_or((0., Easing::Linear), |s| (s.fade, s.easing));
    if let Some(r) = &app.live.remote {
        let _ = r.requests.try_send(Request::Control {
            track,
            kind,
            value,
            beats,
            easing,
        });
    }
}
pub(crate) fn pad_volume(app: &mut Studio, track: usize, value: f32) {
    if track >= app.p.tracks.len() {
        return;
    }
    app.live.gains.insert(track, value);
    control(app, Some(track), 0, value);
}
pub(crate) fn hotkey(
    app: &mut Studio,
    action: crate::app::shortcuts::midi::Action,
    t: usize,
    value: f32,
) {
    use crate::app::shortcuts::midi::Action as A;
    if action == A::Intensity {
        app.live.intensity = Some(value);
        control(app, None, 4, value);
    } else if action == A::LaunchClip {
        pad(app, Some(app.live.selected), Some(t));
    } else {
        launch(app, Some(app.live.selected), None, action == A::Accent);
    }
}
pub(crate) fn play(app: &mut Studio, rec: bool) {
    if rec && app.live.take.is_empty() {
        app.live.record = true;
    }
    if app.p.song_info.scenes.is_empty() {
        app.status = Status::Error(tr("장면을 먼저 추가하세요.").into());
        return;
    }
    pad(app, Some(app.live.selected), None);
}
pub(crate) fn pad(app: &mut Studio, scene: Option<usize>, track: Option<usize>) {
    launch(app, scene, track, false)
}
fn launch(app: &mut Studio, scene: Option<usize>, track: Option<usize>, stinger: bool) {
    if app.mode != crate::layout::LIVE_MODE
        || scene.is_some_and(|i| {
            app.p
                .song_info
                .scenes
                .get(i)
                .is_none_or(|s| s.clips.is_empty() || track.is_some_and(|t| s.cell(t).is_none()))
        })
    {
        return;
    }
    let starting = app.live.remote.is_none();
    let grid = if starting {
        0.
    } else {
        app.live.grid.unwrap_or_else(|| app.rhythm.bar_beats())
    };
    let req = Request::Launch {
        scene,
        track,
        grid,
        stinger,
    };
    if starting {
        if !app.idle() || scene.is_none() || stinger {
            return;
        }
        if app.live.record {
            app.live.revision = app.history.node_id();
            app.live.adjustments.clear();
        }
        let (remote, ports) = stage::bridge();
        if remote.requests.try_send(req).is_err() {
            return;
        }
        if let Err(e) = app.audio.prepare_song(&app.p, 0., Some(ports)) {
            app.status = Status::Error(e.to_string());
            return;
        }
        app.live.events.clear();
        app.live.remote = Some(remote);
        app.tr.beat = 0.;
        app.tr.playing = true;
        for (t, gain) in app.live.gains.clone() {
            control(app, Some(t), 0, gain);
        }
        if let Some(i) = app.live.intensity {
            control(app, None, 4, i)
        }
    } else if let Err(e) = app.live.remote.as_ref().unwrap().requests.try_send(req) {
        app.status = Status::Error(e.to_string());
        return;
    }
    if !stinger
        && track.is_none()
        && let Some(s) = scene
    {
        app.live.selected = s
    }
}
pub(crate) fn finish(app: &mut Studio) {
    let s = &mut app.live;
    if s.remote.is_some() {
        s.poll(app.tr.beat);
        s.remote = None;
        if s.record {
            s.end = app.tr.beat;
            s.take.retain(|e| e.at < s.end);
            s.record = false;
        }
        s.events.clear();
    }
}

// 1마디마다 음높이 분포·발음 밀도·채널 배치를 비교해 변화가 큰 곳에 경계를 둔다.
// 빈 구간은 생략한다. 긴 녹음은 한 번만 시작하며 분석 결과는 사용자가 확인 후 채택한다.
fn suggest(p: &Project, bar: f64) -> Vec<Scene> {
    let mut bars = BTreeMap::<usize, ([f64; 24], std::collections::BTreeSet<usize>)>::new();
    for (t, track) in p.tracks.iter().enumerate() {
        for n in &track.notes {
            let (hist, tracks) = bars.entry((n.at / bar).floor() as usize).or_default();
            let v = f64::from(n.strength).max(0.01);
            hist[n.key as usize % 12] += v;
            hist[12 + t % 12] += v;
            tracks.insert(t);
        }
    }
    let mut result = Vec::new();
    let mut prev = [0.; 24];
    let mut first = 0;
    for (i, (mut hist, tracks)) in bars {
        let norm = hist.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
        for v in &mut hist {
            *v /= norm
        }
        let sim = hist.iter().zip(prev).map(|(a, b)| a * b).sum::<f64>();
        if result.is_empty() || i - first >= 4 || sim < 0.56 {
            if result.len() >= 256 {
                break;
            }
            result.push(Scene::new(format!(
                "{} {:02}",
                tr("장면"),
                result.len() + 1
            )));
            first = i;
        }
        prev = hist;
        let s = result.last_mut().unwrap();
        for t in tracks {
            if s.cell(t).is_none() {
                s.clips.push(Clip::range(t, first as f64 * bar, bar));
            }
        }
        for c in &mut s.clips {
            c.beats = (i + 1 - first) as f64 * bar;
        }
    }
    result
}
fn expand(
    p: &mut Project,
    take: &[Notice],
    adjustments: &[stage::Adjustment],
    end: f64,
    bar: f64,
) -> bool {
    let base = (p.playback_end() / bar).ceil() * bar;
    let mut notes: Vec<(usize, Note)> = vec![];
    let mut commands = vec![];
    for (i, e) in take.iter().enumerate() {
        let Some(s) = e.scene.and_then(|s| p.song_info.scenes.get(s)) else {
            continue;
        };
        for c in s
            .clips
            .iter()
            .filter(|c| e.track.is_none_or(|t| t == c.track))
        {
            let Some(track) = p.tracks.get(c.track) else {
                return false;
            };
            let stop = take[i + 1..]
                .iter()
                .find(|x| !x.stinger && x.track.is_none_or(|t| t == c.track))
                .map_or(end, |x| x.at)
                .min(end);
            let stop = if e.stinger || !c.repeat {
                stop.min(e.at + c.beats)
            } else {
                stop
            };
            if stop <= e.at {
                continue;
            }
            let mut at = e.at;
            let source: Vec<_> = track
                .notes
                .iter()
                .filter(|n| n.at >= c.start && n.at < c.start + c.beats)
                .collect();
            if source.is_empty() {
                continue;
            }
            if !e.stinger {
                let mut gain = 1.;
                let mut intensity = 1.;
                let mut point = |beat: f64, parameter, percent, easing| {
                    commands.push(Control {
                        beat: base + beat,
                        action: Action::Mix {
                            easing,
                            tracks: vec![c.track],
                            parameter,
                            percent,
                        },
                    });
                };
                point(at, MixParameter::Pan, 50. + c.pan * 50., Easing::Jump);
                let volume = |level: f32, v: f32| {
                    c.gain
                        * 100.
                        * level
                        * if c.threshold == 0. {
                            1.
                        } else {
                            ((v - c.threshold) / 0.1 + 1.).clamp(0., 1.)
                        }
                };
                let mut changes = adjustments
                    .iter()
                    .filter(|item| item.track.is_none_or(|t| t == c.track) && item.at < stop)
                    .peekable();
                while let Some(item) = changes.next_if(|item| item.at <= at) {
                    if item.kind == 0 {
                        gain = item.value
                    } else {
                        intensity = item.value
                    }
                }
                let fade = s.fade.min(stop - at);
                if fade > 0. {
                    point(at, MixParameter::Volume, 0., Easing::Jump);
                }
                let next = changes.peek().map_or(stop, |x| x.at);
                point(
                    (at + fade).min(next),
                    MixParameter::Volume,
                    volume(gain, intensity),
                    if fade > 0. { s.easing } else { Easing::Jump },
                );
                while let Some(item) = changes.next() {
                    point(
                        item.at,
                        MixParameter::Volume,
                        volume(gain, intensity),
                        Easing::Jump,
                    );
                    if item.kind == 0 {
                        gain = item.value
                    } else {
                        intensity = item.value
                    }
                    let until = changes.peek().map_or(stop, |x| x.at);
                    point(
                        (item.at + item.beats).min(until),
                        MixParameter::Volume,
                        volume(gain, intensity),
                        item.easing,
                    );
                }
            }
            while at < stop - 1e-7 {
                for &n in &source {
                    let start = at + (n.at - c.start);
                    if start >= stop - 1e-7 {
                        continue;
                    }
                    let mut copy = n.clone();
                    copy.at = base + start;
                    copy.len = n.len.min(stop - start);
                    notes.push((c.track, copy));
                    if notes.len() > 1_000_000 {
                        return false;
                    }
                }
                if e.stinger || !c.repeat {
                    break;
                }
                at += c.beats;
            }
        }
    }
    if notes.is_empty() {
        return false;
    }
    for (t, n) in notes {
        p.tracks[t].notes.push(n)
    }
    for track in &mut p.tracks {
        track.notes.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    p.controls.extend(commands);
    true
}
fn changed(app: &mut Studio) {
    app.history.mark("라이브", None);
    app.dirty = true;
    app.clear_note_selection();
}
fn tempo(p: &Project) -> f64 {
    p.control_events()
        .filter_map(|(at, a)| {
            if let Action::Tempo(v) = a
                && at == 0.
            {
                Some(*v)
            } else {
                None
            }
        })
        .last()
        .unwrap_or(p.bpm)
}
fn toolbar(app: &mut Studio, ui: &mut Ui) {
    let bar = app.rhythm.bar_beats();
    let idle = app.idle();
    ui.horizontal_wrapped(|ui| {
        ui.heading(tr("라이브"));
        if ui
            .add_enabled(idle, egui::Button::new("▶"))
            .on_hover_text(tr("장면 실행"))
            .clicked()
        {
            play(app, false);
        }
        ui.monospace(format!("{:.1} · {:.0} BPM", app.tr.beat, tempo(&app.p)));
        ui.label(tr("실행 단위"));
        let units = [
            (Some(0.), tr("즉시")),
            (Some(0.25), "¼"),
            (Some(0.5), "½"),
            (Some(1.), tr("1박")),
            (None, tr("다음 마디")),
            (Some(bar * 2.), "×2"),
            (Some(bar * 4.), "×4"),
            (Some(-1.), tr("클립 종료")),
        ];
        let label = units
            .iter()
            .find(|(g, _)| *g == app.live.grid)
            .map_or("–", |v| v.1);
        if ui.available_rect_before_wrap().width() < 120. {
            ui.end_row();
        }
        egui::ComboBox::from_id_salt("launch-grid")
            .width(110.)
            .truncate()
            .selected_text(label)
            .show_ui(ui, |ui| {
                for (g, label) in units {
                    ui.selectable_value(&mut app.live.grid, g, label);
                }
            });
        if ui
            .add_enabled(
                app.live.remote.is_some(),
                egui::Button::new(format!("■ {}", tr("전체 정지"))),
            )
            .clicked()
        {
            app.stop()
        }
        ui.toggle_value(&mut app.live.game, tr("게임 상태"));
    });
    ui.horizontal_wrapped(|ui| {
        if !idle {
            ui.disable();
        }
        ui.add_enabled(
            app.live.take.is_empty(),
            egui::Checkbox::new(&mut app.live.record, tr("공연 녹음")),
        );
        if ui.button(tr("실행 취소")).clicked() {
            app.history_step(false);
        }
        if ui.button(tr("다시 실행")).clicked() {
            app.history_step(true);
        }
        if ui
            .add_enabled(
                !app.live.take.is_empty() && app.live.revision == app.history.node_id(),
                egui::Button::new(tr("편곡에 추가")),
            )
            .clicked()
        {
            if expand(
                &mut app.p,
                &app.live.take,
                &app.live.adjustments,
                app.live.end,
                bar,
            ) {
                changed(app);
                app.live.take.clear();
                app.live.adjustments.clear()
            } else {
                app.status = Status::Error(tr("편곡에 추가할 공연을 먼저 녹음하세요.").into())
            }
        }
        if !app.live.take.is_empty() && ui.button(tr("공연 기록 지우기")).clicked() {
            app.live.take.clear();
            app.live.adjustments.clear()
        }
    });
    if idle && app.live.take.is_empty() {
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("＋ {}", tr("장면 추가"))).clicked()
                && app.p.song_info.scenes.len() < 1024
            {
                let i = app.p.song_info.scenes.len();
                app.p
                    .song_info
                    .scenes
                    .push(Scene::new(format!("{} {:02}", tr("장면"), i + 1)));
                app.live.selected = i;
                app.live.editor = true;
                changed(app);
            }
            if ui.button(tr("장면 자동 구성")).clicked() {
                app.live.suggestion = suggest(&app.p, bar);
                if app.live.suggestion.is_empty() {
                    app.status = Status::Error(tr("음표 없음").to_owned())
                }
            }
            if !app.live.suggestion.is_empty() && app.p.song_info.scenes.len() < 1024 {
                egui::CollapsingHeader::new(format!(
                    "{} × {}",
                    app.live.suggestion.len(),
                    tr("장면")
                ))
                .show(ui, |ui| {
                    for scene in &app.live.suggestion {
                        ui.label(format!(
                            "{} · {:.2} → {:.2} · {} × {}",
                            scene.name,
                            scene.clips[0].start,
                            scene.clips[0].start + scene.duration(),
                            scene.clips.len(),
                            tr("클립")
                        ));
                    }
                });
                if ui.button(tr("자동 구성 적용")).clicked() {
                    app.live.selected = app.p.song_info.scenes.len();
                    let n = 1024 - app.live.selected;
                    app.p
                        .song_info
                        .scenes
                        .extend(std::mem::take(&mut app.live.suggestion).into_iter().take(n));
                    changed(app);
                }
                if ui.button(tr("취소")).clicked() {
                    app.live.suggestion.clear()
                }
            }
            if !app.p.song_info.scenes.is_empty() {
                ui.toggle_value(&mut app.live.editor, tr("클립 편집"));
            }
        });
    }
    if app.live.game {
        ui.horizontal_wrapped(|ui| {
            let mut value = app.live.intensity.unwrap_or(1.);
            if ui
                .add(Number::slider(&mut value, 0.0..=1.).text(tr("긴장도")))
                .changed()
            {
                app.live.intensity = Some(value);
                control(app, None, 4, value)
            }
            for i in 0..app.p.song_info.scenes.len() {
                if ui
                    .add(egui::Button::new(&app.p.song_info.scenes[i].name).truncate())
                    .clicked()
                {
                    pad(app, Some(i), None)
                }
            }
        });
    }
}

fn insert(app: &mut Studio, row: usize, clip: Clip) {
    let s = &mut app.p.song_info.scenes[row];
    s.clips.retain(|c| c.track != clip.track);
    s.clips.push(clip);
    changed(app);
}
fn inspector(app: &mut Studio, ui: &mut Ui) {
    let row = app.live.selected;
    let bar = app.rhythm.bar_beats();
    let count = app.p.song_info.scenes.len();
    let names: Vec<_> = app
        .p
        .song_info
        .scenes
        .iter()
        .map(|s| s.name.clone())
        .collect();
    let s = &mut app.p.song_info.scenes[row];
    let before = s.clone();
    let mut remove = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("장면 이름"));
        let mut name = s.name.clone();
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(135.))
            .changed()
            && !name.trim().is_empty()
            && name.len() <= 512
        {
            s.name = name
        }
        ui.label(tr("전환 길이"));
        ui.add(
            Number::new(&mut s.fade)
                .range(0.0..=64.)
                .speed(0.05)
                .suffix(tr("박")),
        );
        if ui.available_rect_before_wrap().width() < 255. {
            ui.end_row();
        }
        ui.label(tr("다음 장면"));
        if ui.available_rect_before_wrap().width() < 150. {
            ui.end_row();
        }
        egui::ComboBox::from_id_salt("next-scene")
            .width(138.)
            .truncate()
            .selected_text(
                s.follow
                    .and_then(|i| names.get(i))
                    .map_or("—", |s| s.as_str()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut s.follow, None, "—");
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut s.follow, Some(i), n.as_str());
                }
            });
        ui.checkbox(&mut s.equal_power, tr("등전력"))
            .on_hover_text("√x ↔ √(1−x)");
        if s.follow.is_some() {
            ui.label(tr("반복 횟수"));
            ui.add(Number::new(&mut s.cycles).range(1..=128));
            let mut enabled = s.alternate.is_some();
            if ui
                .checkbox(&mut enabled, format!("{} ≥", tr("긴장도")))
                .changed()
            {
                s.alternate = enabled.then_some((0.7, row));
            }
            if let Some((v, next)) = &mut s.alternate {
                ui.add(Number::new(v).range(0.0..=1.).speed(0.01));
                if ui.available_rect_before_wrap().width() < 150. {
                    ui.end_row();
                }
                egui::ComboBox::from_id_salt("high-intensity")
                    .width(138.)
                    .truncate()
                    .selected_text(&names[*next])
                    .show_ui(ui, |ui| {
                        for (i, n) in names.iter().enumerate() {
                            ui.selectable_value(next, i, n.as_str());
                        }
                    });
            }
        } else {
            s.alternate = None;
        }
        if ui.button(tr("장면 삭제")).clicked() {
            remove = true;
        }
    });
    crate::command_ui::curve_picker(ui, &mut s.easing);
    let t = app.live.track;
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("clip-track")
            .width(150.)
            .truncate()
            .selected_text(&app.p.tracks[t].name)
            .show_ui(ui, |ui| {
                for (i, track) in app.p.tracks.iter().enumerate() {
                    ui.selectable_value(
                        &mut app.live.track,
                        i,
                        format!("{:02} {}", i + 1, track.name),
                    );
                }
            });
        if let Some(i) = s.clips.iter().position(|c| c.track == t) {
            let c = &mut s.clips[i];
            ui.label(tr("시작 박"));
            ui.add(Number::new(&mut c.start).range(0.0..=1e8).speed(0.25));
            ui.label(tr("길이"));
            ui.add(Number::new(&mut c.beats).range(1. / 64.0..=1e6).speed(0.25));
            ui.checkbox(&mut c.repeat, tr("반복"));
            ui.label(tr("음량"));
            ui.add(Number::new(&mut c.gain).range(0.0..=2.).speed(0.01));
            ui.label(tr("패닝"));
            ui.add(Number::new(&mut c.pan).range(-1.0..=1.).speed(0.01));
            ui.label(tr("긴장도"));
            ui.add(Number::new(&mut c.threshold).range(0.0..=1.).speed(0.01));
            if ui.button(tr("클립 제거")).clicked() {
                s.clips.remove(i);
            }
        } else {
            ui.label(tr("시작 박"));
            ui.add(
                Number::new(&mut app.live.start)
                    .range(0.0..=1e8)
                    .speed(0.25),
            );
            app.live.bars = app.live.bars.max(1);
            ui.add(
                Number::new(&mut app.live.bars)
                    .range(1..=128)
                    .suffix(tr("마디")),
            );
            if ui.button(tr("자동 입력")).clicked() {
                let notes = &app.p.tracks[t].notes;
                if let Some(next) = notes
                    .iter()
                    .map(|n| n.at)
                    .filter(|&at| at >= app.tr.beat)
                    .min_by(f64::total_cmp)
                {
                    app.live.start = (next / bar).floor() * bar;
                    let mut span: Vec<_> = notes
                        .iter()
                        .filter(|n| n.at >= app.live.start && n.at < app.live.start + 8. * bar)
                        .collect();
                    span.sort_by(|a, b| a.at.total_cmp(&b.at));
                    let mut end = next;
                    for n in span {
                        if n.at > end + bar {
                            break;
                        }
                        end = end.max(n.at + n.len);
                    }
                    app.live.bars = ((end - app.live.start) / bar).ceil().clamp(1., 128.) as usize;
                }
            }
            if ui.button(tr("클립 추가")).clicked() {
                s.clips
                    .push(Clip::range(t, app.live.start, bar * app.live.bars as f64));
            }
        }
    });
    if remove {
        app.p.song_info.scenes.remove(row);
        for scene in &mut app.p.song_info.scenes {
            scene.alternate = scene
                .alternate
                .filter(|&(_, i)| i != row)
                .map(|(v, i)| (v, if i > row { i - 1 } else { i }));
            scene.follow = scene
                .follow
                .filter(|&i| i != row)
                .map(|i| if i > row { i - 1 } else { i })
        }
        app.live.selected = row.min(count.saturating_sub(2));
        changed(app);
    } else if s != &before {
        changed(app)
    }
    let mut add = None;
    if !remove {
        ui.horizontal_wrapped(|ui| {
            for phrase in &app.p.song_info.phrases {
                if let Some(slot) = phrase.slots.first() {
                    let clip = Clip::range(slot.track, slot.at, phrase.beats);
                    let res = ui.button(format!("⠿ {}", phrase.name));
                    res.dnd_set_drag_payload(clip.clone());
                    if res.clicked() {
                        add = Some(clip)
                    }
                }
            }
            let trk = &app.p.tracks[t];
            for n in trk
                .notes
                .iter()
                .filter(|n| app.p.clip_patch(trk, n).is_some())
                .take(64)
            {
                let clip = Clip::range(t, n.at, n.len.clamp(1. / 64., 1e6));
                let res = ui.button(format!("⠿ {} · {:.2}", tr("오디오"), n.at));
                res.dnd_set_drag_payload(clip.clone());
                if res.clicked() {
                    add = Some(clip)
                }
            }
        });
        if let Some(c) = add {
            insert(app, row, c)
        }
    }
}
// 드래그로 클립 순서가 바뀌어도 열은 채널 번호를 따른다. 행마다 한 번만 인덱싱한다.
fn index_row<'a>(row: &mut [Option<&'a Clip>], scene: &'a Scene) {
    row.fill(None);
    for clip in &scene.clips {
        if let Some(slot) = row.get_mut(clip.track) {
            slot.get_or_insert(clip);
        }
    }
}

fn board(app: &mut Studio, ui: &mut Ui) {
    use crate::ui_theme::{AMBER, PLUM};
    let idle = app.idle() && app.live.take.is_empty();
    // 서버가 열려 있어도 실제 라이브 패드가 없으면 화면 전송용 문자열을 만들지 않는다.
    let publish = app.server.is_some() && app.live_pad.has_peers();
    let mut cells = vec![];
    let mut launch_event = None;
    let mut drop = None;
    let count = app.p.tracks.len();
    let now = app.tr.beat;
    let w = 122.;
    egui::ScrollArea::both()
        .id_salt("launch-board")
        .show(ui, |ui| {
            egui::Grid::new("live-grid")
                .spacing([5., 6.])
                .show(ui, |ui| {
                    ui.strong(tr("장면"));
                    for (t, ch) in app.p.tracks.iter().enumerate() {
                        ui.add_sized(
                            [w, 24.],
                            egui::Label::new(format!("{:02} {}", t + 1, ch.name)).truncate(),
                        )
                        .on_hover_text(&ch.name);
                    }
                    ui.end_row();
                    let mut clips = vec![None; count];
                    for (row, s) in app.p.song_info.scenes.iter().enumerate() {
                        index_row(&mut clips, s);
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(!s.clips.is_empty(), egui::Button::new("▶"))
                                .on_hover_text(tr("장면 실행"))
                                .clicked()
                            {
                                launch_event = Some((Some(row), None, false))
                            }
                            if ui
                                .add_sized(
                                    [100., 30.],
                                    egui::Button::selectable(row == app.live.selected, &s.name)
                                        .truncate(),
                                )
                                .on_hover_text(&s.name)
                                .clicked()
                            {
                                app.live.selected = row;
                                app.live.editor = true;
                            }
                            if app.live.game
                                && ui
                                    .add_enabled(app.live.remote.is_some(), egui::Button::new("✦"))
                                    .on_hover_text(tr("스팅어"))
                                    .clicked()
                            {
                                launch_event = Some((Some(row), None, true))
                            }
                        });
                        for (t, &c) in clips.iter().enumerate() {
                            let (state, progress) = app.live.status(c, row, t, now);
                            let name = if let Some(c) = c {
                                format!(
                                    "{:.2} · {:.2} {}",
                                    c.start,
                                    c.beats,
                                    if c.repeat { "↻" } else { "▶" }
                                )
                            } else {
                                "＋".into()
                            };
                            if publish && c.is_some() {
                                cells.push((
                                    row,
                                    t,
                                    format!("{} · {}", s.name, app.p.tracks[t].name),
                                    state,
                                ));
                            }
                            let marker = match state {
                                1 => "◷ ",
                                2 => "▶ ",
                                3 => "◼ ",
                                _ => "",
                            };
                            let title = format!("{marker}{name}");
                            let b = match state {
                                2 => egui::Button::new(egui::RichText::new(title).color(PLUM))
                                    .fill(AMBER),
                                0 => egui::Button::new(title).corner_radius(6.),
                                _ => egui::Button::new(title)
                                    .corner_radius(6.)
                                    .fill(ui.visuals().selection.bg_fill)
                                    .stroke(egui::Stroke::new(1., AMBER)),
                            };
                            let r = ui.add_sized([w, 41.], b);
                            if state >= 2 {
                                let rect = r.rect.shrink(4.);
                                ui.painter().line_segment(
                                    [
                                        rect.left_bottom(),
                                        rect.left_bottom()
                                            + egui::vec2(rect.width() * progress, 0.),
                                    ],
                                    egui::Stroke::new(2., if state == 2 { PLUM } else { AMBER }),
                                );
                            }
                            if idle {
                                if let Some(c) = c {
                                    r.dnd_set_drag_payload(c.clone())
                                }
                                if let Some(clip) = r.dnd_release_payload::<Clip>() {
                                    drop = Some((
                                        row,
                                        Clip {
                                            track: t,
                                            ..(*clip).clone()
                                        },
                                    ));
                                }
                                if r.secondary_clicked() || c.is_none() && r.clicked() {
                                    app.live.selected = row;
                                    app.live.track = t;
                                    app.live.editor = true;
                                }
                            }
                            if c.is_some() && r.clicked() {
                                launch_event = Some((
                                    if state == 2 || state == 1 {
                                        None
                                    } else {
                                        Some(row)
                                    },
                                    Some(t),
                                    false,
                                ));
                            }
                        }
                        ui.end_row();
                    }
                    ui.label(tr("정지"));
                    for t in 0..count {
                        if ui.add_sized([w, 24.], egui::Button::new("■")).clicked() {
                            launch_event = Some((None, Some(t), false))
                        }
                    }
                    ui.end_row();
                    ui.label(tr("음량"));
                    for t in 0..count {
                        let mut value = app.live.gain(t);
                        ui.push_id(t, |ui| {
                            ui.set_max_width(w);
                            ui.spacing_mut().slider_width = 66.;
                            if ui
                                .add(Number::slider(&mut value, 0.0..=1.).fixed_decimals(2))
                                .changed()
                            {
                                pad_volume(app, t, value)
                            }
                        });
                    }
                    ui.end_row();
                });
        });
    if let Some((row, c)) = drop {
        insert(app, row, c);
    }
    if let Some((s, t, stinger)) = launch_event {
        launch(app, s, t, stinger)
    }
    if publish {
        crate::live_pad::publish(
            app,
            app.p.tracks.iter().map(|t| t.name.clone()).collect(),
            app.p
                .song_info
                .scenes
                .iter()
                .map(|s| s.name.clone())
                .collect(),
            cells,
            now,
            tempo(&app.p),
        );
    }
}
pub(crate) fn ui(app: &mut Studio, ui: &mut Ui) {
    if app.p.tracks.is_empty() {
        return;
    }
    app.live.poll(app.tr.beat);
    app.live.track = app.live.track.min(app.p.tracks.len() - 1);
    app.live.selected = app
        .live
        .selected
        .min(app.p.song_info.scenes.len().saturating_sub(1));
    ui.ctx()
        .request_repaint_after(Duration::from_millis(if app.tr.playing { 24 } else { 90 }));
    egui::ScrollArea::vertical()
        .id_salt("live-tools")
        .max_height(ui.available_height() * 0.55)
        .show(ui, |ui| {
            toolbar(app, ui);
            // 도구 막대의 실행 취소가 방금 선택한 장면이나 채널을 없앨 수도 있다.
            app.live.selected = app
                .live
                .selected
                .min(app.p.song_info.scenes.len().saturating_sub(1));
            app.live.track = app.live.track.min(app.p.tracks.len().saturating_sub(1));
            crate::live_pad::ui(app, ui);
            if app.live.editor
                && !app.p.song_info.scenes.is_empty()
                && app.idle()
                && app.live.take.is_empty()
            {
                inspector(app, ui)
            }
        });
    ui.separator();
    if app.p.song_info.scenes.is_empty() {
        ui.label(tr("장면을 먼저 추가하세요."));
    }
    board(app, ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit_history::{Companion, History};
    #[test]
    fn board_rows_match_clip_lookup_after_reorder_and_clear_empty_channels() {
        let mut full = Scene::new("A".into());
        full.clips = vec![Clip::range(2, 0., 4.), Clip::range(0, 1., 4.)];
        let mut sparse = Scene::new("B".into());
        sparse.clips.push(Clip::range(1, 8., 4.));
        let mut row = [None; 3];
        for scene in [&full, &sparse] {
            index_row(&mut row, scene);
            for (t, &clip) in row.iter().enumerate() {
                assert_eq!(clip, scene.cell(t));
            }
        }
    }

    #[test]
    fn take_expands_once_and_survives_history_and_amm() -> anyhow::Result<()> {
        let mut song = Project::studio();
        assert!(suggest(&song, 4.).is_empty());
        song.tracks[0].notes.push(Note {
            at: 0.5,
            len: 1.,
            key: 60,
            strength: 0.9,
            patch: None,
            articulation: None,
            pitch_curve: None,
        });
        let mut history = History::new(&song);
        let proposed = suggest(&song, 4.);
        assert!(song.song_info.scenes.is_empty());
        song.song_info.scenes = proposed;
        let s = &mut song.song_info.scenes[0];
        s.fade = 0.25;
        s.equal_power = true;
        s.follow = Some(0);
        s.alternate = Some((0.8, 0));
        history.mark("라이브", None);
        history.finish(&song);
        let take = [
            Notice {
                scene: Some(0),
                at: 0.,
                track: None,
                queued: false,
                stinger: false,
            },
            Notice {
                scene: None,
                at: 5.,
                track: Some(0),
                queued: false,
                stinger: false,
            },
        ];
        let changes = [stage::Adjustment {
            kind: 0,
            at: 2.,
            track: Some(0),
            value: 0.3,
            easing: Easing::Back,
            beats: 1.,
        }];
        assert!(expand(&mut song, &take, &changes, 8., 4.));
        assert_eq!(song.tracks[0].notes.len(), 3);
        // 기본 재생 여백까지 5박인 곡의 다음 마디인 8박에서 공연이 시작된다.
        assert_eq!(song.tracks[0].notes[2].at, 12.5);
        assert_eq!(song.tracks[0].notes[2].len, 0.5);
        assert!(song.controls.iter().any(|c| matches!(
            c.action,
            Action::Mix {
                easing: Easing::Back,
                ..
            }
        )));
        history.mark("라이브", None);
        history.finish(&song);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("take.amm");
        song.save(&path)?;
        history.record_file().save(&path.with_extension("amr"))?;
        let copy = Project::open(&path)?;
        assert_eq!(copy.song_info.scenes, song.song_info.scenes);
        let Companion::Matched(mut history) = History::read_companion(&path, &copy)? else {
            panic!("AMR mismatch")
        };
        assert_eq!(history.restore(1)?.tracks[0].notes.len(), 1);
        assert!(history.restore(0)?.song_info.scenes.is_empty());
        assert_eq!(history.restore(2)?.tracks[0].notes, song.tracks[0].notes);
        Ok(())
    }

    #[test]
    #[ignore = "opens local audio and input devices"]
    fn live_editor_layouts() {
        let ctx = egui::Context::default();
        let mut app = Studio::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        app.mode = crate::layout::LIVE_MODE;
        let mut s = Scene::new("아주 길게 표시되는 첫 장면 이름".into());
        s.clips.push(Clip::range(0, 0., 4.));
        s.follow = Some(0);
        s.alternate = Some((0.6, 0));
        app.p.song_info.scenes.push(s);
        app.live.editor = true;
        app.live.game = true;
        crate::i18n::check_layouts(&ctx, &[(410., 520.), (680., 500.), (1180., 790.)], |u| {
            let width = u.available_width();
            ui(&mut app, u);
            assert!(
                u.min_rect().right() <= width + 1.,
                "{} / {width} · {}",
                u.min_rect().right(),
                tr("라이브")
            );
        });
    }
}
