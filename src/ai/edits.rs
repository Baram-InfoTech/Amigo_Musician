//! 승인 전에는 원본과 이력을 건드리지 않는다. 모든 인덱스는 수정 전 악보 기준이다.
use super::wire::*;
use crate::project::{Action, Control, MixParameter, Note, Project};
use amm_runtime::{ensemble::Settings, spatial::Easing};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;

pub fn track(p: &Project, id: &str) -> Result<usize> {
    let i = id
        .strip_prefix('T')
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|i| i.checked_sub(1))
        .filter(|i| *i < p.tracks.len())
        .context("없는 채널 ID")?;
    ensure!(format!("T{}", i + 1) == id, "잘못된 채널 ID");
    Ok(i)
}

pub fn range(start: f64, end: f64) -> Result<()> {
    ensure!(
        0. <= start && start < end && end <= 1_000_000.,
        "잘못된 박 범위"
    );
    Ok(())
}

fn ensemble(p: &Project, i: usize, players: u8) -> Result<Settings> {
    ensure!(
        (1..=amm_runtime::ensemble::MAX_PLAYERS).contains(&players),
        "앙상블은 1~16명입니다"
    );
    let t = &p.tracks[i];
    let mut settings = t
        .ensemble
        .or(p.patches[t.patch].ensemble)
        .unwrap_or_default();
    settings.players = players;
    Ok(settings)
}

fn easing(c: &Curve) -> Result<Easing> {
    Ok(serde_json::from_value(serde_json::to_value(c)?)?)
}

// 같은 박의 다중 채널 명령을 덮어쓰면 다른 채널도 바뀌므로 중복은 거절한다.
fn point(p: &mut Project, i: usize, at: f64, action: Action) -> Result<()> {
    ensure!((0. ..=1_000_000.).contains(&at), "잘못된 제어 위치");
    ensure!(
        !p.control_events().any(|(beat, a)| (beat - at).abs() < 1e-8
            && a.targets().is_some_and(|t| t.contains(&i))
            && matches!(
                (a, &action),
                (
                    Action::Mix {
                        parameter: MixParameter::Volume,
                        ..
                    },
                    Action::Mix { .. }
                ) | (Action::Ensemble { .. }, Action::Ensemble { .. })
            )),
        "같은 위치에 이미 해당 자동화가 있습니다"
    );
    if at == 0. {
        p.song_info.initial_controls.push(action)
    } else {
        p.controls.push(Control { beat: at, action })
    }
    Ok(())
}

pub fn build(base: &Project, d: &Draft) -> Result<Project> {
    ensure!(
        !d.label.trim().is_empty()
            && d.label.chars().count() <= 64
            && !d.label.chars().any(char::is_control),
        "시안 이름은 1~64자 한 줄입니다"
    );
    ensure!(
        (1..=128).contains(&d.edits.len()),
        "한 번에 1~128개 작업을 지정하세요"
    );
    let mut p = base.clone();
    let mut changed = BTreeSet::new();
    let mut deleted = BTreeSet::new();
    for edit in &d.edits {
        match edit {
            Edit::Volume { track: id, percent } => {
                ensure!(
                    *percent <= crate::project::MAX_VOLUME,
                    "볼륨은 0~200%입니다"
                );
                p.tracks[track(base, id)?].volume = *percent;
            }
            Edit::Ensemble { track: id, players } => {
                let i = track(base, id)?;
                p.tracks[i].ensemble = Some(ensemble(&p, i, *players)?);
            }
            Edit::VolumePoint {
                track: id,
                at,
                percent,
                easing: c,
            } => {
                let i = track(base, id)?;
                point(
                    &mut p,
                    i,
                    *at,
                    Action::Mix {
                        tracks: vec![i],
                        parameter: MixParameter::Volume,
                        percent: *percent,
                        easing: easing(c)?,
                    },
                )?;
            }
            Edit::EnsemblePoint {
                track: id,
                at,
                players,
                easing: c,
            } => {
                let i = track(base, id)?;
                let settings = ensemble(&p, i, *players)?;
                point(
                    &mut p,
                    i,
                    *at,
                    Action::Ensemble {
                        tracks: vec![i],
                        settings,
                        easing: easing(c)?,
                    },
                )?;
            }
            Edit::AddNote {
                track: id,
                at,
                len,
                key,
                strength,
            } => {
                let i = track(base, id)?;
                range(*at, *at + *len)?;
                p.tracks[i].notes.push(Note {
                    at: *at,
                    len: *len,
                    key: *key,
                    strength: *strength,
                    articulation: None,
                    pitch_curve: None,
                    patch: None,
                });
            }
            Edit::UpdateNote {
                track: id, index, ..
            }
            | Edit::DeleteNote { track: id, index } => {
                let i = track(base, id)?;
                ensure!(
                    *index < base.tracks[i].notes.len() && changed.insert((i, *index)),
                    "없는 음표 또는 중복 편집"
                );
                if let Edit::UpdateNote {
                    at,
                    len,
                    key,
                    strength,
                    ..
                } = edit
                {
                    let n = &mut p.tracks[i].notes[*index];
                    n.at = at.unwrap_or(n.at);
                    n.len = len.unwrap_or(n.len);
                    n.key = key.unwrap_or(n.key);
                    n.strength = strength.unwrap_or(n.strength);
                    range(n.at, n.at + n.len)?;
                } else {
                    deleted.insert((i, *index));
                }
            }
        }
    }
    for (i, index) in deleted.into_iter().rev() {
        p.tracks[i].notes.remove(index);
    }
    let (_, conflict) =
        crate::project::phrases::sync(&mut p, &base.tracks, &base.song_info.phrases);
    ensure!(
        !conflict,
        "연결된 구절끼리 충돌합니다. 한 구절만 편집하세요"
    );
    ensure!(
        p.tracks != base.tracks
            || p.controls != base.controls
            || p.song_info.initial_controls != base.song_info.initial_controls,
        "변경 사항 없음"
    );
    p.validate()?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn apply(p: &Project, edits: serde_json::Value) -> Result<Project> {
        build(
            p,
            &serde_json::from_value(json!({"revision":"test","label":"검증","edits":edits}))?,
        )
    }
    #[test]
    fn atomic_edits_use_original_indices_and_validate_automation() -> Result<()> {
        let base = Project::studio();
        let p = apply(
            &base,
            json!([
            {"op":"add_note","track":"T1","at":0,"len":2,"key":60,"strength":0.8},
            {"op":"add_note","track":"T1","at":2,"len":2,"key":64,"strength":0.7}]),
        )?;
        let before = p.tracks.clone();
        let next = apply(
            &p,
            json!([
            {"op":"delete_note","track":"T1","index":0},
            {"op":"update_note","track":"T1","index":1,"key":67,"at":1},
            {"op":"volume_point","track":"T1","at":0,"percent":95,"easing":"Jump"},
            {"op":"ensemble_point","track":"T1","at":8,"players":8,"easing":"EaseInOut"}]),
        )?;
        assert_eq!(p.tracks, before);
        assert_eq!(next.tracks[0].notes.len(), 1);
        assert_eq!(next.tracks[0].notes[0].key, 67);
        assert_eq!(next.tracks[0].notes[0].strength, 0.7);
        assert_eq!(next.song_info.initial_controls.len(), 1);
        assert!(matches!(
            next.controls[0].action,
            Action::Ensemble {
                easing: Easing::EaseInOut,
                ..
            }
        ));
        for bad in [
            json!({"op":"delete_note","track":"T1","index":1}),
            json!({"op":"ensemble","track":"T1","players":17}),
            json!({"op":"update_note","track":"T1","index":0,"len":0}),
            json!({"op":"update_note","track":"T1","index":0,"strength":2}),
            json!({"op":"volume_point","track":"T1","at":0,"percent":45,"easing":"Jump"}),
            json!({"op":"volume","track":"T01","percent":65}),
            json!({"op":"volume","track":"T1","percent":55,"script":"no"}),
        ] {
            assert!(
                apply(
                    &next,
                    json!([{"op":"volume","track":"T1","percent":50},bad])
                )
                .is_err(),
                "{bad}"
            );
            assert_eq!(next.tracks[0].volume, 100);
        }
        Ok(())
    }

    #[test]
    fn linked_phrases_propagate_on_copy_only() -> Result<()> {
        use crate::project::phrases::{Phrase, Slot};
        let mut p = Project::studio();
        p.song_info.phrases.push(Phrase {
            name: "verse".into(),
            beats: 4.,
            slots: vec![Slot { track: 0, at: 0. }, Slot { track: 1, at: 8. }],
        });
        let next = apply(
            &p,
            json!([{"op":"add_note","track":"T1","at":1,"len":2,"key":60,"strength":0.8}]),
        )?;
        assert_eq!(next.tracks[1].notes[0].at, 9.);
        assert!(p.tracks[1].notes.is_empty());
        Ok(())
    }
}
