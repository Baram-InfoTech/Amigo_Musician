use super::*;
use crate::project::ClipEnvelope;

pub(super) fn patch(p: &Project, t: usize, n: &Note) -> Option<usize> {
    p.clip_patch(&p.tracks[t], n)
}
pub(super) fn duration(p: &Project, id: usize) -> f64 {
    let q = &p.patches[id];
    (q.points[3] - q.points[0]) as f64 / p.samples[q.sample].rate as f64
}
pub(super) fn length(time: &SongTime, at: f64, seconds: f64) -> f64 {
    time.beat_at_seconds(time.seconds(at) + seconds) - at
}
pub(crate) fn store(p: &mut Project, name: &str, s: Sample, group: u64) -> usize {
    let id = p.add_sample(name, s, 60, Family::Keys);
    let q = &mut p.patches[id];
    q.clip = Some(ClipEnvelope {
        take_group: group,
        ..Default::default()
    });
    q.mode = PlayMode::OneShot;
    q.attack = 0.;
    q.release = 0.;
    q.fade_on_release = Some(false);
    id
}
fn can_place(p: &Project, dest: Slot) -> bool {
    !p.tracks[dest.track].use_channel_patch
        && !p.song_info.phrases.iter().any(|g| {
            g.slots
                .iter()
                .any(|s| s.track == dest.track && s.at <= dest.at && dest.at < s.at + g.beats)
        })
}
pub(crate) fn place(p: &mut Project, patch: usize, at: f64, track: Option<usize>) -> Id {
    let len = length(&SongTime::new(p, 0), at, duration(p, patch));
    let name = p.patches[patch].name.clone();
    let t = track.unwrap_or_else(|| p.track(&name, patch));
    let notes = &mut p.tracks[t].notes;
    notes.push(Note {
        at,
        len,
        key: p.patches[patch].root,
        strength: 1.,
        patch: Some(patch),
        pitch_curve: None,
        articulation: None,
    });
    Id::Audio(t, notes.len() - 1)
}
pub(super) fn edit(p: &mut Project, t: usize, i: usize, op: Op, dest: Slot) -> Result<Option<Id>> {
    if op == Op::Delete {
        p.tracks[t].notes.remove(i);
        return Ok(None);
    }
    ensure!(
        matches!(op, Op::Copy | Op::Move) && can_place(p, dest),
        "{}",
        tr("빈 구간에만 배치할 수 있습니다")
    );
    let mut n = p.tracks[t].notes[i].clone();
    let q = patch(p, t, &n).context(tr("오디오"))?;
    n.patch = Some(q);
    n.at = dest.at;
    n.len = length(&SongTime::new(p, 0), n.at, duration(p, q));
    if op == Op::Move {
        p.tracks[t].notes.remove(i);
    }
    let notes = &mut p.tracks[dest.track].notes;
    notes.push(n);
    Ok(Some(Id::Audio(dest.track, notes.len() - 1)))
}

// 다른 클립과 같은 패치를 참조할 때만 설정을 분리한다. 원본 PCM은 계속 한 벌이다.
fn own(p: &mut Project, t: usize, i: usize) -> usize {
    let q = patch(p, t, &p.tracks[t].notes[i]).unwrap();
    let shared = p.tracks.iter().enumerate().any(|(k, track)| {
        track
            .notes
            .iter()
            .enumerate()
            .any(|(j, n)| (k, j) != (t, i) && patch(p, k, n) == Some(q))
    });
    if !shared {
        return q;
    }
    let copy = p.patches.len();
    p.patches.push(p.patches[q].clone());
    p.tracks[t].notes[i].patch = Some(copy);
    copy
}

pub(super) fn trim(p: &mut Project, t: usize, i: usize, a: usize, b: usize) {
    let id = own(p, t, i);
    let q = &mut p.patches[id];
    q.points = [a, a, b, b];
    let c = q.clip.as_mut().unwrap();
    c.fade_in = c.fade_in.min(b - a);
    c.fade_out = c.fade_out.min(b - a);
    let at = p.tracks[t].notes[i].at;
    p.tracks[t].notes[i].len = length(&SongTime::new(p, 0), at, duration(p, id));
}

fn import(app: &mut Studio, new: bool) {
    let dest = cursor(app);
    if !new && !can_place(&app.p, dest) {
        app.status = Status::Error(tr("빈 구간에만 배치할 수 있습니다").into());
        return;
    }
    let Some(path) = app.sample_dialog().pick_file() else {
        return;
    };
    let name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    app.read_file(
        tr("오디오").into(),
        move || crate::sample_import::read(&path),
        move |app, result| match result {
            Ok(s) if s.frames() > 0 => {
                let q = store(&mut app.p, &name, s, 0);
                let id = place(&mut app.p, q, dest.at, (!new).then_some(dest.track));
                if new {
                    tracks_added(app);
                }
                app.arrange.selected = Some(id);
                app.arrange.tab = 1;
                app.select_track(if let Id::Audio(t, _) = id {
                    t
                } else {
                    dest.track
                });
                changed(app, true);
            }
            Ok(_) => app.status = Status::Error(tr("음원").into()),
            Err(e) => app.status = Status::Error(e.to_string()),
        },
    );
}
pub(super) fn controls(app: &mut Studio, state: &mut State, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.new_track, tr("새 채널"));
        if ui.button(tr("가져오기")).clicked() {
            import(app, state.new_track);
        }
        ui.menu_button(tr("음원"), |ui| {
            egui::ScrollArea::vertical()
                .max_height(180.)
                .show(ui, |ui| {
                    let mut add = None;
                    for (idx, q) in app
                        .p
                        .patches
                        .iter()
                        .enumerate()
                        .filter(|(_, q)| q.clip.is_some())
                    {
                        if ui.button(&q.name).clicked() {
                            add = Some(idx);
                            ui.close();
                        }
                    }
                    if let Some(q) = add {
                        let s = cursor(app);
                        if state.new_track || can_place(&app.p, s) {
                            let id =
                                place(&mut app.p, q, s.at, (!state.new_track).then_some(s.track));
                            if state.new_track {
                                tracks_added(app);
                            }
                            state.selected = Some(id);
                            select(app, id);
                            changed(app, false);
                        } else {
                            app.status = Status::Error(tr("빈 구간에만 배치할 수 있습니다").into());
                        }
                    }
                });
        });
    });
    let Some(Id::Audio(t, i)) = state.selected else {
        return;
    };
    let p = &app.p;
    let Some(n) = p.tracks.get(t).and_then(|t| t.notes.get(i)) else {
        return;
    };
    let Some(id) = patch(p, t, n) else { return };
    let q = &p.patches[id];
    let sample = &p.samples[q.sample];
    let rate = sample.rate as f64;
    let [start, _, _, end] = q.points;
    let mut a = start as f64 / rate;
    let mut b = end as f64 / rate;
    let envelope = q.clip.unwrap();
    if p.tracks[t].use_channel_patch {
        // 잠긴 채널은 음표별 패치를 무시하므로 다른 클립에 잘못 적용하지 않는다.
        ui.weak(tr("모든 음표에 채널 악기 적용"));
        return;
    }
    let mut take = id;
    let mut apply = false;
    ui.horizontal_wrapped(|ui| {
        if envelope.take_group != 0 {
            ui.label(tr("테이크"));
            egui::ComboBox::from_id_salt("take")
                .selected_text(&q.name)
                .show_ui(ui, |ui| {
                    for (j, opt) in p.patches.iter().enumerate() {
                        if opt
                            .clip
                            .is_some_and(|o| o.take_group == envelope.take_group)
                        {
                            ui.selectable_value(&mut take, j, &opt.name);
                        }
                    }
                });
        }
        ui.label(format!("{} ({})", tr("구간"), tr("초")));
        let frame = 1. / rate;
        let max = sample.frames() as f64 / rate;
        let left = ui.add(Number::new(&mut a).speed(0.001).range(0.0..=b - frame));
        let right = ui.add(Number::new(&mut b).speed(0.001).range(a + frame..=max));
        apply = left.changed() || right.changed();
    });
    if take != id {
        let at = n.at;
        let len = length(&SongTime::new(p, 0), at, duration(p, take));
        let note = &mut app.p.tracks[t].notes[i];
        note.patch = Some(take);
        note.len = len;
        changed(app, false);
    } else if apply {
        let a = ((a * rate).round() as usize).min(sample.frames() - 1);
        let b = ((b * rate).round() as usize).clamp(a + 1, sample.frames());
        trim(&mut app.p, t, i, a, b);
        changed(app, true);
    }
    fades(app, state, ui, t, i);
}

// 시간축의 겹침을 초로 구한 뒤 각 원본의 샘플레이트로 환산한다.
// 첫 음보다 먼저 끝나는 내포 구간은 안전하게 제외한다.
pub(super) fn overlap(
    p: &Project,
    time: &SongTime,
    a: (usize, usize),
    b: (usize, usize),
) -> Option<[usize; 2]> {
    let bounds = |(t, i): (usize, usize)| {
        let n = &p.tracks[t].notes[i];
        let id = patch(p, t, n)?;
        let start = time.seconds(n.at);
        Some((
            start,
            start + duration(p, id),
            f64::from(p.samples[p.patches[id].sample].rate),
        ))
    };
    let (a0, a1, ar) = bounds(a)?;
    let (b0, b1, br) = bounds(b)?;
    if b0 <= a0 || b0 >= a1 || b1 < a1 - 1e-8 {
        return None;
    }
    let frames = [ar, br].map(|r| ((a1 - b0) * r).round() as usize);
    frames.iter().all(|n| *n > 1).then_some(frames)
}
pub(super) fn cross(
    p: &mut Project,
    a: (usize, usize),
    b: (usize, usize),
    frames: [usize; 2],
    curve: Easing,
) {
    let left = own(p, a.0, a.1);
    let right = own(p, b.0, b.1);
    let out = p.patches[left].clip.as_mut().unwrap();
    out.fade_out = frames[0];
    out.out_curve = curve;
    let input = p.patches[right].clip.as_mut().unwrap();
    input.fade_in = frames[1];
    input.in_curve = curve;
}

fn fades(app: &mut Studio, state: &mut State, ui: &mut Ui, t: usize, i: usize) {
    let p = &app.p;
    let id = patch(p, t, &p.tracks[t].notes[i]).unwrap();
    let q = &p.patches[id];
    let mut env = q.clip.unwrap();
    let rate = p.samples[q.sample].rate as f64;
    let max = duration(p, id);
    // 보간 미리보기를 포함한 설정 한 묶음씩 배치해 작은 창에서도 조작할 수 있게 한다.
    for (label, size, curve) in [
        ("페이드 인", &mut env.fade_in, &mut env.in_curve),
        ("페이드 아웃", &mut env.fade_out, &mut env.out_curve),
    ] {
        ui.push_id(label, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(label));
                let mut secs = *size as f64 / rate;
                if ui
                    .add(
                        Number::new(&mut secs)
                            .speed(0.005)
                            .range(0.0..=max)
                            .suffix(tr("초")),
                    )
                    .changed()
                {
                    *size = (secs * rate).round() as usize;
                }
                crate::command_ui::curve_picker(ui, curve);
            });
        });
    }
    let mut target = None;
    ui.horizontal_wrapped(|ui| {
        ui.menu_button(tr("크로스페이드"), |ui| {
            let time = SongTime::new(p, 0);
            let mut count = 0;
            for (track, lane) in p.tracks.iter().enumerate() {
                if lane.use_channel_patch {
                    continue;
                }
                for (j, n) in lane.notes.iter().enumerate() {
                    if let Some(f) = overlap(p, &time, (t, i), (track, j)) {
                        let q = patch(p, track, n).unwrap();
                        if ui
                            .button(format!(
                                "{:02} · {} · {:.2}",
                                track + 1,
                                p.patches[q].name,
                                n.at
                            ))
                            .clicked()
                        {
                            target = Some(((track, j), f));
                            ui.close();
                        }
                        count += 1;
                    }
                }
            }
            if count == 0 {
                ui.weak(tr("다음 클립과 끝부분을 겹치세요."));
            }
        });
        crate::command_ui::curve_picker(ui, &mut state.fade);
    });
    if let Some((b, frames)) = target {
        cross(&mut app.p, (t, i), b, frames, state.fade);
        changed(app, true);
    } else if Some(env) != q.clip {
        let q = own(&mut app.p, t, i);
        app.p.patches[q].clip = Some(env);
        changed(app, true);
    }
}
