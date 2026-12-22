//! 편곡은 별도 재생 순서를 만들지 않는다. 음표 클립은 기존 구절, 녹음은 원음 높이의
//! 원샷 음표다. 편집기·플레이어·게임 런타임이 같은 악보와 믹서를 읽는다.
pub(crate) mod audio;
mod capture;
mod view;
use crate::{
    app::{Status, Studio},
    formula_input::Number,
    i18n::tr,
    project::{
        Family, Note, PlayMode, Project, Sample,
        phrases::{self, Slot},
    },
};
use amm_runtime::{SongTime, spatial::Easing};
use anyhow::{Context, Result, ensure};
pub(crate) use capture::Recording;
use eframe::egui::{self, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub(crate) enum Id {
    Phrase(usize, usize),
    Audio(usize, usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Move,
    Copy,
    Link,
    Delete,
    Unlink,
}

pub(crate) struct State {
    selected: Option<Id>,
    bars: usize,
    zoom: f32,
    snap: f64,
    tab: usize,
    inputs: capture::Settings,
    fade: Easing,
    new_track: bool,
    drag: Option<(Id, f32)>,
    focus: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            selected: None,
            bars: 1,
            zoom: 48.,
            snap: 0.25,
            tab: 0,
            inputs: Default::default(),
            fade: Easing::Linear,
            new_track: true,
            drag: None,
            focus: true,
        }
    }
}

fn location(p: &Project, id: Id) -> Option<(Slot, f64)> {
    match id {
        Id::Phrase(g, i) => {
            let group = p.song_info.phrases.get(g)?;
            Some((*group.slots.get(i)?, group.beats))
        }
        Id::Audio(track, i) => {
            let n = p.tracks.get(track)?.notes.get(i)?;
            let q = audio::patch(p, track, n)?;
            Some((
                Slot { track, at: n.at },
                audio::length(&SongTime::new(p, 0), n.at, audio::duration(p, q)),
            ))
        }
    }
}

fn edit(p: &mut Project, id: Id, op: Op, dest: Slot) -> Result<Option<Id>> {
    let (src, len) = location(p, id).context(tr("선택"))?;
    ensure!(
        dest.track < p.tracks.len() && dest.at.is_finite() && dest.at >= 0.,
        "{}",
        tr("시작 박")
    );
    if let Id::Audio(t, i) = id {
        return audio::edit(p, t, i, op, dest);
    }
    let Id::Phrase(g, i) = id else { unreachable!() };
    let mut groups = p.song_info.phrases.clone();
    let mut selected = None;
    match op {
        Op::Delete | Op::Unlink => {
            groups[g].slots.remove(i);
            if groups[g].slots.is_empty() {
                groups.remove(g);
            }
        }
        Op::Move => {
            groups[g].slots[i] = dest;
            selected = Some(id);
        }
        Op::Link => {
            selected = Some(Id::Phrase(g, groups[g].slots.len()));
            groups[g].slots.push(dest);
        }
        Op::Copy => {
            let mut copy = groups[g].clone();
            copy.slots = vec![dest];
            selected = Some(Id::Phrase(groups.len(), 0));
            groups.push(copy);
        }
    }
    // 먼저 목적지를 검증한다. 자기 자신의 일부와 겹치는 이동은 허용하되
    // 대상의 기존 음표나 다른 구절을 덮어쓰지 않는다.
    let paste = matches!(op, Op::Move | Op::Copy | Op::Link);
    if paste {
        // 채널의 기본 악기가 녹음이면 패치가 없는 음표가 녹음 전체를 발음한다.
        ensure!(
            !p.tracks[src.track]
                .notes
                .iter()
                .any(|n| src.contains(n, len) && p.clip_patch(&p.tracks[dest.track], n).is_some())
                && phrases::valid(&groups, p.tracks.len())
                && !p.tracks[dest.track]
                    .notes
                    .iter()
                    .any(|n| dest.contains(n, len)
                        && !(op == Op::Move && src.track == dest.track && src.contains(n, len))),
            "{}",
            tr("빈 구간에만 배치할 수 있습니다")
        );
    }
    let notes = &mut p.tracks[src.track].notes;
    let mut batch = Vec::new();
    if paste {
        batch.extend(
            notes
                .iter()
                .filter(|n| src.contains(n, len))
                .cloned()
                .map(|mut n| {
                    n.at = dest.at + (n.at - src.at);
                    n
                }),
        );
    }
    if matches!(op, Op::Move | Op::Delete) {
        notes.retain(|n| !src.contains(n, len));
    }
    if paste {
        p.tracks[dest.track].notes.extend(batch);
    }
    p.song_info.phrases = groups;
    Ok(selected)
}

fn changed(app: &mut Studio, assets: bool) {
    if assets {
        app.history.mark_assets("편곡");
    } else {
        app.history.mark("편곡", None);
    }
    app.clear_note_selection();
    app.dirty = true;
}
fn tracks_added(app: &Studio) {
    app.audio.sync_channels(&app.p);
    app.audio.sync_effects(&app.p);
}
fn cursor(app: &Studio) -> Slot {
    Slot {
        track: app.track,
        at: app.tr.beat,
    }
}
fn select(app: &mut Studio, id: Id) {
    if let Some((s, _)) = location(&app.p, id) {
        app.select_track(s.track);
        if app.idle() {
            app.tr.beat = s.at;
        }
    }
}
impl State {
    pub(crate) fn clear_selection(&mut self) {
        self.selected = None;
        self.drag = None;
    }
    fn run(&mut self, app: &mut Studio, op: Op, dest: Slot) {
        let Some(id) = self.selected else { return };
        match edit(&mut app.p, id, op, dest) {
            Ok(next) => {
                changed(app, false);
                self.selected = next;
                if let Some(id) = next {
                    select(app, id);
                }
            }
            Err(e) => app.status = Status::Error(tr(&e.to_string()).to_string()),
        }
    }
    fn toolbar(&mut self, app: &mut Studio, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut t = app.track;
            egui::ComboBox::from_id_salt("arr-track")
                .width(164.)
                .selected_text(&app.p.tracks[t].name)
                .show_ui(ui, |ui| {
                    for (i, c) in app.p.tracks.iter().enumerate() {
                        ui.selectable_value(&mut t, i, format!("{:02} · {}", i + 1, c.name));
                    }
                });
            app.select_track(t);
            ui.label(tr("시작 박"));
            ui.add(Number::new(&mut app.tr.beat).range(0.0..=1e6).speed(0.25));
            ui.label(tr("마디"));
            ui.add(Number::new(&mut self.bars).range(1..=128));
            if ui.button(tr("구절 등록")).clicked() {
                let s = cursor(app);
                let len = self.bars as f64 * app.rhythm.bar_beats();
                match phrases::place(&mut app.p, None, s, len, false) {
                    Ok(g) => {
                        app.p.song_info.phrases[g].name = format!("{} {}", tr("클립"), g + 1);
                        self.selected = Some(Id::Phrase(g, 0));
                        changed(app, false);
                    }
                    Err(e) => app.status = Status::Error(tr(&e.to_string()).to_string()),
                }
            }
            ui.label(tr("스냅"));
            egui::ComboBox::from_id_salt("arr-snap")
                .width(56.)
                .selected_text(format!("{}", self.snap))
                .show_ui(ui, |ui| {
                    for d in [0.0625, 0.125, 0.25, 0.5, 1., app.rhythm.bar_beats()] {
                        ui.selectable_value(&mut self.snap, d, d.to_string());
                    }
                });
            ui.label(tr("확대"));
            ui.add(Number::new(&mut self.zoom).range(2.0..=256.));
        });
        ui.horizontal_wrapped(|ui| {
            for (i, k) in ["클립", "오디오", "자동화", "녹음"].iter().enumerate() {
                ui.selectable_value(&mut self.tab, i, tr(k));
            }
        });
        if self.tab == 0 {
            ui.horizontal_wrapped(|ui| {
                let Some(id) = self.selected else {
                    ui.weak(tr("클립을 선택하거나 음표가 있는 구간을 등록하세요."));
                    return;
                };
                let Some((s, b)) = location(&app.p, id) else {
                    return;
                };
                ui.label(format!(
                    "{:02} · {:.2} – {:.2}",
                    s.track + 1,
                    s.at,
                    s.at + b
                ));
                for (op, k) in [
                    (Op::Move, "이동"),
                    (Op::Copy, "사본 배치"),
                    (Op::Link, "연결 배치"),
                    (Op::Unlink, "연결 해제"),
                    (Op::Delete, "삭제"),
                ] {
                    if matches!(id, Id::Audio(..)) && matches!(op, Op::Link | Op::Unlink) {
                        continue;
                    }
                    if ui.button(tr(k)).clicked() {
                        self.run(app, op, cursor(app));
                        break;
                    }
                }
                if ui.button(tr("선택 해제")).clicked() {
                    self.selected = None;
                }
            });
        }
    }
}
pub(crate) fn show(app: &mut Studio, ui: &mut Ui) {
    if app.p.tracks.get(app.track).is_none() {
        return;
    }
    let mut state = std::mem::take(&mut app.arrange);
    if state
        .selected
        .is_some_and(|id| location(&app.p, id).is_none())
    {
        state.selected = None;
    }
    if app.recording.is_some() {
        capture::monitor(app, &mut state, ui);
    } else {
        ui.add_enabled_ui(app.idle(), |ui| state.toolbar(app, ui));
        match state.tab {
            1 => {
                ui.add_enabled_ui(app.idle(), |ui| audio::controls(app, &mut state, ui));
            }
            2 => {
                ui.checkbox(&mut state.focus, tr("구간"));
                let range = state.focus.then_some((
                    app.tr.beat,
                    state.bars as f64 * app.rhythm.bar_beats(),
                    state.snap,
                ));
                app.automation(ui, range);
            }
            3 => {
                ui.add_enabled_ui(app.idle(), |ui| state.inputs.ui(app, state.bars, ui));
            }
            _ => {}
        }
    }
    ui.separator();
    view::lanes(app, &mut state, ui);
    app.arrange = state;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Action, Control};
    fn sound() -> Sample {
        Sample::from_i16(
            8000,
            (0..8000).map(|i| ((i % 80) * 100 - 4000) as i16).collect(),
        )
    }
    fn render(p: Project) -> Vec<f32> {
        let mut player =
            amm_runtime::Player::from_project(p, 8000, amm_runtime::spatial::Layout::Stereo)
                .unwrap();
        player.play();
        let mut out = vec![0.; 32000];
        player.render(&mut out);
        out
    }
    #[test]
    fn phrases_move_copy_link_preserve_unrelated_notes() -> Result<()> {
        let mut p = Project::studio();
        for at in [0., 0.25, 6.] {
            p.tracks[0].notes.push(Note {
                at,
                key: 60,
                len: 0.5,
                patch: None,
                articulation: None,
                pitch_curve: None,
                strength: 0.8,
            });
        }
        phrases::place(&mut p, None, Slot { track: 0, at: 0. }, 1., false)?;
        let src = Id::Phrase(0, 0);
        let original = p.tracks[0].notes.clone();
        assert!(edit(&mut p, src, Op::Move, Slot { track: 0, at: 6. }).is_err());
        assert_eq!(p.tracks[0].notes, original);
        edit(&mut p, src, Op::Link, Slot { track: 1, at: 4. })?;
        let copy = edit(&mut p, src, Op::Copy, Slot { track: 1, at: 8. })?.unwrap();
        let old = p.tracks.clone();
        p.tracks[0].notes[0].key = 63;
        let groups = p.song_info.phrases.clone();
        assert_eq!(phrases::sync(&mut p, &old, &groups), (true, false));
        assert_eq!(
            p.tracks[1].notes.iter().find(|n| n.at == 4.).unwrap().key,
            63
        );
        assert_eq!(
            p.tracks[1].notes.iter().find(|n| n.at == 8.).unwrap().key,
            60
        );
        edit(&mut p, copy, Op::Move, Slot { track: 2, at: 1. })?;
        assert_eq!(p.tracks[2].notes[1].at, 1.25);
        edit(&mut p, copy, Op::Delete, Slot { track: 2, at: 1. })?;
        assert!(p.tracks[2].notes.is_empty());
        p.validate()
    }
    #[test]
    fn fixed_duration_survives_tempo_edits_and_midi_export() -> Result<()> {
        let mut p = Project::studio();
        let midi = amm_runtime::midi::write(&p, Default::default())?;
        let q = audio::store(&mut p, "recording", sound(), 0);
        let id = audio::place(&mut p, q, 12., None);
        let Id::Audio(t, _) = id else { unreachable!() };
        assert!(phrases::place(&mut p, None, Slot { track: t, at: 12. }, 4., false).is_err());
        p.bpm = 240.;
        assert_eq!(p.playback_end(), 17.);
        p.bpm = 60.;
        assert_eq!(p.playback_end(), 14.);
        p.bpm = Project::studio().bpm;
        assert_eq!(amm_runtime::midi::write(&p, Default::default())?, midi);
        Ok(())
    }
    #[test]
    fn clip_trim_tempo_and_crossfade_roundtrip() -> Result<()> {
        let mut p = Project::studio();
        p.bpm = 120.;
        p.controls.push(Control {
            beat: 1.,
            action: Action::Tempo(60.),
        });
        let q = audio::store(&mut p, "take", sound(), 0);
        let id = audio::place(&mut p, q, 0., None);
        let Id::Audio(t, i) = id else { unreachable!() };
        assert_eq!(p.tracks[t].notes[i].len, 1.5);
        edit(&mut p, id, Op::Copy, Slot { track: t, at: 1. })?;
        let full = render(p.clone());
        assert!(full.iter().any(|v| v.abs() > 0.0001));
        let mut history = crate::edit_history::History::new(&p);
        let base = history.node_id();
        history.mark_assets("편곡");
        audio::trim(&mut p, t, 1, 800, 7200);
        let second = p.tracks[t].notes[1].patch.unwrap();
        assert_ne!(q, second);
        assert_eq!(p.patches[q].points[0], 0);
        assert_eq!(p.patches[q].sample, p.patches[second].sample);
        let frames = audio::overlap(&p, &SongTime::new(&p, 0), (t, 0), (t, 1)).unwrap();
        assert_eq!(frames, [4000; 2]);
        for easing in Easing::ALL {
            audio::cross(&mut p, (t, 0), (t, 1), frames, easing);
            let left = p.patches[q].clip.unwrap();
            let right = p.patches[second].clip.unwrap();
            for frame in 0..4000 {
                let a = left.level(4000. + frame as f64, 8000);
                let b = right.level(frame as f64, 6400);
                assert!((a + b - 1.).abs() < 1e-6);
            }
        }
        audio::cross(&mut p, (t, 0), (t, 1), frames, Easing::Ease);
        history.finish(&p);
        let head = history.node_id();
        assert_eq!(render(history.restore(base)?), full);
        let mixed = render(history.restore(head)?);
        assert_ne!(mixed, full);
        let path = tempfile::tempdir()?;
        let file = path.path().join("audio.amm");
        p.save(&file)?;
        let read = Project::open(&file)?;
        assert_eq!(read.patches[q].clip, p.patches[q].clip);
        assert_eq!(render(read), mixed);
        let midi = amm_runtime::midi::write(&p, Default::default())?;
        assert!(!midi.is_empty());
        Ok(())
    }
}
