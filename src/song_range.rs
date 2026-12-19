//! Ripple edits on the whole score. A clip uses the same channel and instrument
//! indices as its source, so it stays local to that document and history node.
use super::Studio;
use crate::formula_input::Number;
use crate::project::{Action, Control, Note, Project, phrases::Phrase};
use amm_runtime::fx::InsertPoint;
use anyhow::{Result, ensure};
use eframe::egui::{self, Ui};

#[derive(Default)]
pub(crate) struct RangeEditor {
    pub span: [f64; 2],
    clip: Option<(usize, Clip)>,
}

struct Clip {
    len: f64,
    notes: Vec<Vec<Note>>,
    controls: Vec<Control>,
    phrases: Vec<Phrase>,
    curves: Vec<Vec<InsertPoint>>,
    tempo: f64,
}

fn curves(p: &mut Project) -> impl Iterator<Item = &mut Vec<InsertPoint>> {
    let c = &mut p.song_info.console;
    c.master_curves
        .iter_mut()
        .chain(c.return_curves.iter_mut().flatten())
        .chain(c.tracks.iter_mut().flat_map(|r| &mut r.curves))
        .chain(c.groups.iter_mut().flat_map(|g| &mut g.curves))
}

pub(super) fn end(p: &Project) -> f64 {
    p.tracks
        .iter()
        .flat_map(|t| &t.notes)
        .map(|n| {
            n.at + n.len.max(
                n.pitch_curve
                    .as_ref()
                    .and_then(|c| c.last())
                    .map_or(0., |pt| pt.beat),
            )
        })
        .chain(p.controls.iter().map(|c| c.beat))
        .chain(
            p.song_info
                .phrases
                .iter()
                .flat_map(|g| g.slots.iter().map(|s| s.at + g.beats)),
        )
        .fold(p.tracker_end.unwrap_or(0.), f64::max)
}

fn tempo_before(p: &Project, at: f64) -> f64 {
    p.song_info
        .initial_controls
        .iter()
        .map(|a| (0., a))
        .chain(
            p.controls
                .iter()
                .filter(|c| c.beat < at)
                .map(|c| (c.beat, &c.action)),
        )
        .filter_map(|(b, a)| {
            if let Action::Tempo(v) = a {
                Some((b, *v))
            } else {
                None
            }
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(p.bpm, |v| v.1)
}

fn tempo(at: f64, bpm: f64) -> Control {
    Control {
        beat: at,
        action: Action::Tempo(bpm),
    }
}

// Split boundary notes rather than moving the attack and leaving a sustain
// running through the inserted music. Curve points are relative to the attack.
fn split(notes: &mut Vec<Note>, beat: f64) {
    let mut tails = Vec::new();
    for note in notes
        .iter_mut()
        .filter(|n| n.at < beat && n.at + n.len > beat)
    {
        let mut tail = note.clone();
        tail.at = beat;
        tail.len = note.at + note.len - beat;
        note.len = beat - note.at;
        if let Some(points) = note.pitch_curve.take() {
            let mut left = Vec::new();
            let mut right = Vec::new();
            let pitch = amm_runtime::pitch::at(&points, note.len).round() as i16;
            tail.key = (i16::from(note.key) + pitch).clamp(0, 127) as u8;
            let delta = i16::from(tail.key) - i16::from(note.key);
            for &point in points.iter() {
                if point.beat <= note.len {
                    left.push(point);
                } else {
                    right.push(amm_runtime::pitch::Point {
                        beat: point.beat - note.len,
                        semitones: (point.semitones - delta).clamp(-127, 127),
                        ..point
                    });
                }
            }
            if let Some(next) = points.iter().find(|v| v.beat > note.len)
                && left.last().is_none_or(|v| v.beat < note.len)
            {
                left.push(amm_runtime::pitch::Point {
                    beat: note.len,
                    semitones: pitch,
                    ..*next
                });
            }
            note.pitch_curve = (!left.is_empty()).then(|| left.into());
            tail.pitch_curve = (!right.is_empty()).then(|| right.into());
        }
        tails.push(tail);
    }
    notes.extend(tails);
}

fn extract<T>(list: &mut Vec<T>, [a, b]: [f64; 2], time: impl Fn(&mut T) -> &mut f64) -> Vec<T> {
    let mut clip = Vec::new();
    for mut item in std::mem::take(list) {
        let t = time(&mut item);
        if (a..b).contains(t) {
            *t -= a;
            clip.push(item);
        } else {
            if *t >= b {
                *t = a + (*t - b);
            }
            list.push(item);
        }
    }
    clip
}

fn insert<T: Clone>(
    list: &mut Vec<T>,
    clip: &[T],
    at: f64,
    len: f64,
    time: impl Fn(&mut T) -> &mut f64,
) {
    for item in list.iter_mut() {
        let t = time(item);
        if *t >= at {
            *t += len;
        }
    }
    list.extend(clip.iter().cloned().map(|mut item| {
        *time(&mut item) += at;
        item
    }));
}

fn jump(action: &mut Action, map: impl Fn(f64) -> f64) {
    if let Action::Jump { target, .. } = action {
        *target = map(*target);
    }
}

fn cut(p: &mut Project, [a, b]: [f64; 2]) -> Result<Clip> {
    ensure!(
        0. <= a && a < b && b <= end(p).max(4.),
        "잘라낼 시작·끝 박을 확인하세요."
    );
    let len = b - a;
    let before = tempo_before(p, a);
    let after = tempo_before(p, b);
    let notes = p
        .tracks
        .iter_mut()
        .map(|t| {
            split(&mut t.notes, a);
            split(&mut t.notes, b);
            t.notes.sort_by(|x, y| x.at.total_cmp(&y.at));
            extract(&mut t.notes, [a, b], |n| &mut n.at)
        })
        .collect();
    let mut controls = extract(&mut p.controls, [a, b], |c| &mut c.beat);
    for c in &mut controls {
        jump(&mut c.action, |v| (v - a).clamp(0., len));
    }
    let shift = |v: f64| if v >= b { a + (v - b) } else { v.min(a) };
    for action in p
        .song_info
        .initial_controls
        .iter_mut()
        .chain(p.controls.iter_mut().map(|c| &mut c.action))
    {
        jump(action, shift);
    }
    if before != after && end(p) > a {
        p.controls.insert(0, tempo(a, after));
    }
    p.controls.sort_by(|x, y| x.beat.total_cmp(&y.beat));
    p.tracker_end = p.tracker_end.map(shift);
    let mut phrases = Vec::new();
    p.song_info.phrases.retain_mut(|g| {
        g.slots
            .retain(|s| s.at + g.beats <= a || s.at >= b || (s.at >= a && s.at + g.beats <= b));
        let slots = extract(&mut g.slots, [a, b], |s| &mut s.at);
        if !slots.is_empty() {
            phrases.push(Phrase {
                name: g.name.clone(),
                beats: g.beats,
                slots,
            });
        }
        !g.slots.is_empty()
    });
    let curves = curves(p)
        .map(|list| extract(list, [a, b], |pt| &mut pt.beat))
        .collect();
    p.validate()?;
    Ok(Clip {
        len,
        notes,
        controls,
        phrases,
        curves,
        tempo: before,
    })
}

impl Clip {
    fn paste(&self, p: &mut Project, at: f64) -> Result<()> {
        ensure!(
            at.is_finite()
                && at >= 0.
                && self.notes.len() == p.tracks.len()
                && self.curves.len() == curves(p).count(),
            "끼워넣을 위치와 채널 구성을 확인하세요."
        );
        let len = self.len;
        let resume = tempo_before(p, at);
        let has_tail = end(p) > at;
        for (t, notes) in p.tracks.iter_mut().zip(&self.notes) {
            split(&mut t.notes, at);
            insert(&mut t.notes, notes, at, len, |n| &mut n.at);
            t.notes.sort_by(|x, y| x.at.total_cmp(&y.at));
        }
        let shift = |v: f64| if v >= at { v + len } else { v };
        for action in p
            .song_info
            .initial_controls
            .iter_mut()
            .chain(p.controls.iter_mut().map(|c| &mut c.action))
        {
            jump(action, shift);
        }
        let first = p.controls.len();
        insert(&mut p.controls, &self.controls, at, len, |c| &mut c.beat);
        for c in &mut p.controls[first..] {
            jump(&mut c.action, |v| v + at);
        }
        if self.tempo != resume {
            p.controls.insert(0, tempo(at, self.tempo));
        }
        if has_tail && tempo_before(p, at + len) != resume {
            p.controls.insert(0, tempo(at + len, resume));
        }
        p.controls.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        p.tracker_end = p.tracker_end.map(shift);
        p.song_info.phrases.retain_mut(|g| {
            g.slots.retain(|s| s.at >= at || s.at + g.beats <= at);
            for s in &mut g.slots {
                s.at = shift(s.at);
            }
            !g.slots.is_empty()
        });
        for mut g in self.phrases.clone() {
            for s in &mut g.slots {
                s.at += at;
            }
            p.song_info.phrases.push(g);
        }
        for (dst, src) in curves(p).zip(&self.curves) {
            insert(dst, src, at, len, |pt| &mut pt.beat);
            dst.sort_by(|x, y| x.beat.total_cmp(&y.beat));
        }
        p.validate()
    }
}

impl Studio {
    pub(super) fn range_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(crate::i18n::tr("구간"), |ui| {
            ui.set_max_width(330.);
            ui.strong(crate::i18n::tr("모든 채널 · 구간 편집"));
            ui.label(crate::i18n::paragraph(
                ui,
                "기록 타임라인의 마디 눈금을 드래그하거나 박을 입력하세요.",
            ));
            let max = end(&self.p).max(4.);
            let selected = self.selected_note_span();
            let span = &mut self.song_range.span;
            for (label, beat) in ["시작", "끝"].into_iter().zip(span.iter_mut()) {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.add(
                        Number::new(beat)
                            .speed(0.25)
                            .range(0.0..=max)
                            .max_decimals(6)
                            .suffix(crate::i18n::tr(" 박")),
                    );
                    if ui.button(crate::i18n::tr("현재 박으로")).clicked() {
                        *beat = self.tr.beat.min(max);
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        selected.is_some(),
                        egui::Button::new(crate::i18n::tr("선택 음표 범위")),
                    )
                    .clicked()
                {
                    *span = selected.unwrap();
                }
                if ui.button(crate::i18n::tr("곡 전체")).clicked() {
                    *span = [0., max];
                }
                if ui.button(crate::i18n::tr("해제")).clicked() {
                    *span = [0.; 2];
                }
            });
            let [a, b] = *span;
            let ready = self.can_import()
                && !self.tr.record
                && !self.ai_reviewing()
                && !self.history.has_pending_edits();
            ui.separator();
            let label = format!("잘라내고 이어붙이기 · {:.2}박", (b - a).max(0.));
            let remove = ui
                .add_enabled(ready && a < b && b <= max, egui::Button::new(label))
                .clicked();
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("끼워넣을 위치"));
                ui.add_enabled(
                    ready,
                    Number::new(&mut self.tr.beat)
                        .speed(0.25)
                        .range(0.0..=1e6)
                        .suffix(crate::i18n::tr(" 박")),
                );
            });
            let clip = self
                .song_range
                .clip
                .as_ref()
                .filter(|(node, _)| *node == self.history.node_id());
            let label = clip.map_or_else(
                || "현재 위치에 끼워넣기".into(),
                |(_, c)| format!("현재 위치에 끼워넣기 · {:.2}박", c.len),
            );
            let paste = ui
                .add_enabled(ready && clip.is_some(), egui::Button::new(label))
                .clicked();
            ui.weak(crate::i18n::paragraph(
                ui,
                "잘라낸 뒤 다른 편집 전에 위치를 정하세요.",
            ));
            ui.weak(crate::i18n::paragraph(
                ui,
                "경계에 걸친 음은 나누고 잘린 구절의 연결은 해제합니다. 가사 시각은 유지됩니다.",
            ));
            if remove || paste {
                if let Err(e) = self.edit_range(remove) {
                    self.status = super::Status::Error(e.to_string());
                }
                ui.close();
            }
        });
    }

    fn edit_range(&mut self, remove: bool) -> Result<()> {
        let mut next = self.p.clone();
        let (label, message, taken) = if remove {
            let c = cut(&mut next, self.song_range.span)?;
            self.tr.beat = self.song_range.span[0];
            self.song_range.span = [0.; 2];
            (
                "전 채널 구간 잘라내기",
                "구간을 잘랐습니다. 원하는 위치에서 구간 → 현재 위치에 끼워넣기를 선택하세요.",
                Some(c),
            )
        } else {
            let Some((node, clip)) = &self.song_range.clip else {
                anyhow::bail!("잘라낸 구간이 없습니다.")
            };
            ensure!(
                *node == self.history.node_id(),
                "잘라낸 뒤 편집 시점이 바뀌었습니다."
            );
            clip.paste(&mut next, self.tr.beat)?;
            self.song_range.span = [self.tr.beat, self.tr.beat + clip.len];
            (
                "전 채널 구간 끼워넣기",
                "모든 채널에 구간을 끼워넣었습니다.",
                None,
            )
        };
        self.p = next;
        self.history.mark(label, None);
        self.history.finish(&self.p);
        if let Some(c) = taken {
            self.song_range.clip = Some((self.history.node_id(), c));
        }
        self.clear_note_selection();
        self.timeline_index = None;
        self.audio.sync_effects(&self.p);
        self.dirty = true;
        self.status = message.into();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Family, phrases::Slot};
    fn note(at: f64, len: f64) -> Note {
        Note {
            at,
            len,
            key: 60,
            strength: 0.7,
            patch: None,
            pitch_curve: None,
            articulation: None,
        }
    }
    fn score() -> Project {
        let mut p = Project::empty();
        let id = p.add("piano", 22050, vec![123; 100], 60, Family::Keys);
        p.track("a", id);
        p.track("b", id);
        p.tracks[0].notes = vec![note(0., 2.), note(2., 1.), note(4., 1.), note(8., 2.)];
        p.tracks[1].notes = vec![note(1., 5.)];
        p.controls = vec![
            tempo(2., 80.),
            tempo(4., 90.),
            Control {
                beat: 9.,
                action: Action::Jump {
                    target: 5.,
                    times: 1,
                },
            },
        ];
        p.tracker_end = Some(12.);
        p.song_info.phrases = vec![Phrase {
            name: "a".into(),
            beats: 2.,
            slots: vec![Slot { at: 2., track: 0 }, Slot { at: 8., track: 0 }],
        }];
        p
    }
    #[test]
    fn ripple_whole_song_splits_held_notes_and_retargets_controls() -> Result<()> {
        let mut p = score();
        let clip = cut(&mut p, [2., 4.])?;
        assert_eq!(clip.notes[1], vec![note(0., 2.)]);
        assert_eq!(p.tracks[1].notes, vec![note(1., 1.), note(2., 2.)]);
        assert_eq!(
            p.tracks[0].notes,
            vec![note(0., 2.), note(2., 1.), note(6., 2.)]
        );
        assert_eq!(p.tracker_end, Some(10.));
        assert_eq!(tempo_before(&p, 3.), 90.);
        assert!(matches!(
            p.controls.last().unwrap().action,
            Action::Jump { target: 3., .. }
        ));
        clip.paste(&mut p, 1.)?;
        assert_eq!(
            p.tracks[0].notes,
            vec![
                note(0., 1.),
                note(1., 1.),
                note(3., 1.),
                note(4., 1.),
                note(8., 2.)
            ]
        );
        assert_eq!(p.tracker_end, Some(12.));
        assert_eq!(tempo_before(&p, 2.), 80.);
        assert_eq!(tempo_before(&p, 3.5), p.bpm);
        assert_eq!(tempo_before(&p, 5.), 90.);
        assert!(matches!(
            p.controls.last().unwrap().action,
            Action::Jump { target: 5., .. }
        ));
        assert_eq!(p.song_info.phrases[0].slots[0].at, 8.);
        assert_eq!(p.song_info.phrases[1].slots[0].at, 1.);
        Ok(())
    }
    #[test]
    fn whole_cut_includes_silence_and_preserves_channel_slots() -> Result<()> {
        let mut p = score();
        let old = p.tracks.clone();
        let clip = cut(&mut p, [0., 12.])?;
        assert!(p.tracks.iter().all(|t| t.notes.is_empty()));
        clip.paste(&mut p, 0.)?;
        assert_eq!(p.tracks, old);
        assert_eq!(p.tracker_end, Some(12.));
        assert!(cut(&mut p, [2., 2.]).is_err());
        Ok(())
    }
}
