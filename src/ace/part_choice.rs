//! Compare complete, editable takes against the same score. No model calls here.
#[path = "auto_regions.rs"]
pub(in crate::app::ace) mod auto_regions;
use super::{Draft, Mode, credits, pitched};
use crate::app::ace::selection::Selection;
use crate::{
    audio_export::{Export, Format, Output},
    project::{Action, Note, Project, Sample},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
#[cfg(any(test, feature = "ace-flash"))]
use {super::Progress, serde_json::json, std::sync::mpsc::Sender};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rating {
    pub total: f64,
    harmony: f64,
    separation: f64,
    motion: f64,
    register: f64,
    space: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    Flash,
    Lego,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub name: String,
    pub selected: Model,
    pub flash: Rating,
    pub lego: Rating,
}

// Integrate exact beat overlaps rather than scoring just the note attacks.
// Input is monophonic. The accompaniment may be polyphonic and unsorted.
fn rate(
    notes: &[Note],
    backing: &[(f64, f64, u8)],
    beats: f64,
    center: Option<u8>,
    sparse: Option<bool>,
) -> Rating {
    let mut events: Vec<_> = backing
        .iter()
        .flat_map(|&(at, len, key)| [(at, key, 1), (at + len, key, -1)])
        .collect();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut events = events.into_iter().peekable();
    let mut active = [0i32; 128];
    let mut played = 0.;
    let mut pairs = 0.;
    let mut stable = 0.;
    let mut crowded = 0.;
    for n in notes {
        let mut t = n.at;
        let end = t + n.len;
        played += n.len;
        while t < end {
            while let Some(&(at, key, change)) = events.peek() {
                if at > t {
                    break;
                }
                active[key as usize] += change;
                events.next();
            }
            let next = events.peek().map_or(end, |e| end.min(e.0));
            let duration = next - t;
            let mut clash = false;
            for (key, &count) in active.iter().enumerate().filter(|(_, c)| **c > 0) {
                let distance = n.key.abs_diff(key as u8);
                let overlap = duration * f64::from(count);
                pairs += overlap;
                if matches!(distance % 12, 0 | 3 | 4 | 5 | 7 | 8 | 9) {
                    stable += overlap;
                }
                clash |= distance <= 1;
            }
            if clash {
                crowded += duration;
            }
            t = next;
        }
    }
    let harmony = if pairs > 0. { stable / pairs } else { 0.5 };
    let separation = 1. - crowded / played;
    let smooth = notes
        .windows(2)
        .filter(|w| (1..=7).contains(&w[0].key.abs_diff(w[1].key)))
        .count();
    let motion = if notes.len() > 1 {
        smooth as f64 / (notes.len() - 1) as f64
    } else {
        0.5
    };
    let mut keys: Vec<_> = notes.iter().map(|n| n.key).collect();
    keys.sort_unstable();
    let register = center.map_or(0.5, |c| {
        (1. - f64::from(c.abs_diff(keys[keys.len() / 2])) / 12.).max(0.)
    });
    // Older requests did not record the response setting. Prefer moderate
    // occupancy in that case, without inferring an instruction from prose.
    let target = match sparse {
        Some(true) => 0.35,
        Some(false) => 0.8,
        None => 0.55,
    };
    let space = (1. - (played / beats - target).abs()).max(0.);
    let total = 35. * harmony + 15. * separation + 20. * motion + 15. * register + 15. * space;
    Rating {
        total,
        harmony,
        separation,
        motion,
        register,
        space,
    }
}

#[derive(Deserialize)]
struct Request {
    mode: Mode,
    tracks: Vec<usize>,
    parts: Vec<Value>,
    range: Option<[f64; 2]>,
}

fn request(dir: &Path, lego: bool) -> Result<Request> {
    // This is the application's strict JSON worker manifest.
    let r: Request = serde_json::from_slice(&fs::read(dir.join("request.json"))?)?;
    ensure!(
        r.mode == Mode::Complete
            && r.tracks.len() >= 2
            && r.tracks.len() == r.parts.len()
            && r.parts.iter().all(|v| if lego {
                v["task"] == "lego"
            } else {
                v["abc"] == true
            }),
        "선택한 폴더가 해당 엔진의 여러 채널 완성 결과가 아닙니다."
    );
    Ok(r)
}

#[cfg(any(test, feature = "ace-flash"))]
pub(super) fn locate(root: &Path, chosen: Option<&Path>, lego: bool) -> Result<PathBuf> {
    if let Some(path) = chosen {
        return Ok(path.to_owned());
    }
    fs::read_dir(root)?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_ok_and(|k| k.is_dir())
                && e.file_name().to_string_lossy().starts_with("Part-")
        })
        .map(|e| e.path())
        .filter(|p| p.join("added.amm").is_file() && request(p, lego).is_ok())
        .max()
        .context("저장 위치에 해당 엔진의 여러 채널 완성 결과가 없습니다.")
}

fn same_assets(base: &Project, other: &Project) -> Result<bool> {
    let Some(patches) = other.patches.get(..base.patches.len()) else {
        return Ok(false);
    };
    let Some(samples) = other.samples.get(..base.samples.len()) else {
        return Ok(false);
    };
    Ok(
        serde_json::to_vec(&base.patches)? == serde_json::to_vec(patches)?
            && serde_json::to_vec(&base.samples)? == serde_json::to_vec(samples)?
            && base
                .samples
                .iter()
                .zip(samples)
                .all(|(a, b)| a.pcm == b.pcm),
    )
}

// Remove each original note exactly once, including simultaneous notes.
// Refuse any candidate that would replace existing material or change its mix.
pub(super) fn additions(
    base: &Project,
    score: &Project,
    ids: &[usize],
    [start, end]: [f64; 2],
) -> Result<Vec<Vec<Note>>> {
    ensure!(
        base.bpm == score.bpm
            && base.controls == score.controls
            && base.song_info == score.song_info
            && base.tracker_end == score.tracker_end
            && base.mute_all_channels == score.mute_all_channels
            && score.tracks.len() >= base.tracks.len()
            && same_assets(base, score)?,
        "현재 곡의 템포, 제어 또는 내장 악기가 후보와 다릅니다."
    );
    for (id, t) in score.tracks.iter().enumerate() {
        if !ids.contains(&id) {
            ensure!(
                base.tracks.get(id) == Some(t),
                "현재 곡의 {}번 채널이 후보와 다릅니다.",
                id + 1
            );
        }
    }
    let mut added = Vec::new();
    for (i, &id) in ids.iter().enumerate() {
        ensure!(!ids[..i].contains(&id), "중복 대상 채널입니다.");
        let mut track = score
            .tracks
            .get(id)
            .context("후보의 채널 번호를 확인하세요.")?
            .clone();
        ensure!(
            !track.mute && track.volume > 0 && (!score.tracks.iter().any(|t| t.solo) || track.solo),
            "후보의 음소거와 솔로 설정을 확인하세요."
        );
        let mut notes = std::mem::take(&mut track.notes);
        if let Some(old) = base.tracks.get(id) {
            track.notes.clone_from(&old.notes);
            ensure!(&track == old, "기존 채널 설정이 다릅니다.");
            let mut original = old.notes.iter().collect::<Vec<_>>();
            original.sort_by(|a, b| a.at.total_cmp(&b.at));
            notes.sort_by(|a, b| a.at.total_cmp(&b.at));
            let mut original = original.into_iter().peekable();
            notes.retain(|n| original.next_if(|p| *p == n).is_none());
            ensure!(
                original.next().is_none(),
                "후보에서 기존 음표가 변경되었습니다."
            );
            ensure!(
                super::fit_notes(notes.clone(), &old.notes, [start, end])
                    .iter()
                    .zip(&notes)
                    .filter(|(a, b)| (a.at - b.at).abs() < 1e-6 && (a.len - b.len).abs() < 1e-6)
                    .count()
                    == notes.len()
                    && !base.song_info.phrases.iter().any(|g| g
                        .slots
                        .iter()
                        .any(|s| s.track == id && s.at < end && s.at + g.beats > start)),
                "기존 음표 또는 연결된 구절과 겹치는 후보입니다."
            );
        }
        notes.sort_by(|a, b| a.at.total_cmp(&b.at));
        ensure!(
            !notes.is_empty()
                && notes.iter().all(|n| n.at >= start
                    && n.at + n.len <= end + 1e-6
                    && n.len > 0.
                    && n.key <= 127
                    && n.strength > 0.
                    && n.patch.is_none())
                && notes
                    .windows(2)
                    .all(|w| w[0].at + w[0].len <= w[1].at + 1e-6),
            "후보의 추가 음표와 작곡 구간을 확인하세요."
        );
        added.push(notes);
    }
    Ok(added)
}

#[cfg(any(test, feature = "ace-flash"))]
pub(super) fn combine(
    base: Project,
    revision: (u64, usize),
    output: &Path,
    dirs: [PathBuf; 2],
    tx: &Sender<Progress>,
) -> Result<(PathBuf, Draft)> {
    let step = |s: &str| {
        let _ = tx.send(Progress::Step(s.into()));
    };
    step("두 후보의 원본 악보와 악기 대조 중");
    base.validate()?;
    ensure!(!base.mute_all_channels, "전체 음소거를 해제하세요.");
    let [flash_dir, lego_dir] = dirs;
    let f = request(&flash_dir, false)?;
    let l = request(&lego_dir, true)?;
    ensure!(
        f.tracks == l.tracks && f.range == l.range,
        "두 결과의 대상 채널 또는 작곡 구간이 다릅니다."
    );
    let ids = &f.tracks;
    let span = f.range.unwrap_or([0., base.end()]);
    ensure!(
        span[0] >= 0. && span[0] < span[1] && span[1] <= base.end() + 1e-6,
        "작곡 구간이 현재 곡과 다릅니다."
    );
    let flash = Project::open(&flash_dir.join("added.amm"))?;
    let lego = Project::open(&lego_dir.join("added.amm"))?;
    flash.validate()?;
    lego.validate()?;
    ensure!(
        flash.tracks.len() == lego.tracks.len()
            && flash.patches.len() == lego.patches.len()
            && flash.samples.len() == lego.samples.len()
            && same_assets(&flash, &lego)?,
        "두 결과의 채널 수나 악기 구성이 다릅니다."
    );
    let a = additions(&base, &flash, ids, span)?;
    let b = additions(&base, &lego, ids, span)?;
    let mut score = base.clone();
    score
        .patches
        .extend_from_slice(&flash.patches[base.patches.len()..]);
    score
        .samples
        .extend_from_slice(&flash.samples[base.samples.len()..]);
    for t in &flash.tracks[base.tracks.len()..] {
        let mut empty = t.clone();
        empty.notes.clear();
        score.tracks.push(empty);
    }
    let mut decisions = Vec::new();
    let mut alternatives = Vec::new();
    let mut changes = Vec::new();
    let mut solos = Vec::new();
    for (i, &id) in ids.iter().enumerate() {
        let mut ft = flash.tracks[id].clone();
        ft.notes.clone_from(&lego.tracks[id].notes);
        ensure!(
            ft == lego.tracks[id],
            "{}번 채널의 악기, 이름 또는 설정이 다릅니다.",
            id + 1
        );
        let backing = pitched(&score);
        let center = l.parts[i]["register"]
            .as_u64()
            .or_else(|| f.parts[i]["register"].as_u64())
            .and_then(|v| u8::try_from(v).ok());
        let sparse = f.parts[i]["sparse"].as_bool();
        let evaluate = |notes: &[Note]| rate(notes, &backing, span[1] - span[0], center, sparse);
        let fa = evaluate(&a[i]);
        let le = evaluate(&b[i]);
        let (selected, notes, source) = if le.total > fa.total {
            (Model::Lego, &b[i], &lego)
        } else {
            (Model::Flash, &a[i], &flash)
        };
        // Keep the other take with the album even if the inputs were in unrelated folders.
        let other = if selected == Model::Flash {
            &lego
        } else {
            &flash
        };
        alternatives.push(&other.tracks[id].notes);
        score.tracks[id].clone_from(&source.tracks[id]);
        decisions.push(Decision {
            name: score.tracks[id].name.clone(),
            selected,
            flash: fa,
            lego: le,
        });
        changes.push((id, notes.len()));
        solos.push((id, notes));
    }
    score.validate()?;
    step("기존 곡과 Flash, Lego, 자동 선택본 렌더링 중");
    let dir = output.join(
        chrono::Local::now()
            .format("Part-%Y%m%d-%H%M%S-%3f")
            .to_string(),
    );
    fs::create_dir_all(output)?;
    fs::create_dir(&dir)?;
    let _ = tx.send(Progress::Directory(dir.clone()));
    let file = dir.join("added.amm");
    let mut standalone = score.clone();
    standalone.linked_banks.clear();
    standalone.save(&file)?;
    credits(&file, &flash_dir.join("added.amm"))?;
    let clock = amm_runtime::SongTime::new(&base, crate::audio_export::RATE);
    let seconds = f.range.map(|r| r.map(|beat| clock.seconds(beat)));
    let report = json!({"mode":Mode::Complete,"tracks":ids,"range":f.range,"seconds":seconds,
        "decisions":decisions,"alternatives":alternatives,"flash":flash_dir.file_name().and_then(|p|p.to_str()),
        "lego":lego_dir.file_name().and_then(|p|p.to_str())});
    fs::write(
        dir.join("request.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    let export = comparison_export(&base);
    export.write(base.clone(), &dir.join("before.flac"))?;
    export.write(flash, &dir.join("flash-mix.flac"))?;
    export.write(lego, &dir.join("lego-mix.flac"))?;
    let mut solo = Project::open(&file)?;
    export.write(solo.clone(), &dir.join("added.flac"))?;
    for (i, t) in solo.tracks.iter_mut().enumerate() {
        t.solo = ids.contains(&i);
        t.mute = !t.solo;
    }
    for (id, notes) in solos {
        solo.tracks[id].notes.clone_from(notes);
    }
    export.write(solo, &dir.join("part.flac"))?;
    Ok((
        dir,
        Draft {
            revision,
            base,
            score,
            changes,
            mode: Mode::Complete,
        },
    ))
}

fn comparison_export(base: &Project) -> Export {
    Export {
        output: Output {
            bits: 24,
            ..Default::default()
        },
        format: Format::Flac,
        range: base
            .control_events()
            .any(|(_, a)| matches!(a, Action::Jump { .. }))
            .then(|| [0., base.playback_end()]),
        stems: false,
        volume: 100,
    }
}

#[derive(Deserialize)]
pub(in crate::app::ace) struct Sources {
    pub tracks: Vec<usize>,
    pub decisions: Vec<Decision>,
    range: Option<[f64; 2]>,
    alternatives: Option<Vec<Vec<Note>>>,
    flash: Option<String>,
    lego: Option<String>,
}

impl Sources {
    pub fn open(dir: &Path, count: usize) -> Result<(Self, Project, Vec<Vec<Note>>)> {
        let mut src: Sources = serde_json::from_slice(&fs::read(dir.join("request.json"))?)?;
        let ids = &src.tracks;
        ensure!(
            ids.len() >= 2 && ids.len() == src.decisions.len() && ids.len() == count,
            "파트 개수를 확인하세요."
        );
        let score = Project::open(&dir.join("added.amm"))?;
        score.validate()?;
        for (i, &id) in ids.iter().enumerate() {
            ensure!(
                !ids[..i].contains(&id)
                    && score
                        .tracks
                        .get(id)
                        .is_some_and(|t| t.name == src.decisions[i].name),
                "자동 선택 결과의 채널을 확인하세요."
            );
        }
        let alternatives = match src.alternatives.take() {
            Some(notes) => notes,
            None => src.legacy(dir, &score)?,
        };
        ensure!(
            alternatives.len() == ids.len(),
            "선택할 선율이 누락되었습니다."
        );
        Ok((src, score, alternatives))
    }

    // Older albums only recorded the names of the original sibling folders.
    fn legacy(&self, dir: &Path, auto: &Project) -> Result<Vec<Vec<Note>>> {
        let load = |name: &str, lego: bool| -> Result<Project> {
            ensure!(
                Path::new(name).file_name().and_then(|s| s.to_str()) == Some(name),
                "후보 폴더 이름을 확인하세요."
            );
            let path = dir
                .parent()
                .context("비교 폴더 경로를 확인하세요.")?
                .join(name);
            let r = request(&path, lego).with_context(|| {
                format!("이전 비교본에는 같은 위치의 원본 후보 폴더가 필요합니다 · {name}")
            })?;
            ensure!(
                r.tracks == self.tracks && r.range == self.range,
                "후보의 채널이나 작곡 구간이 다릅니다."
            );
            let p = Project::open(&path.join("added.amm"))?;
            p.validate()?;
            ensure!(
                p.bpm == auto.bpm
                    && p.controls == auto.controls
                    && p.song_info == auto.song_info
                    && p.mute_all_channels == auto.mute_all_channels
                    && p.tracker_end == auto.tracker_end
                    && p.tracks.len() == auto.tracks.len()
                    && p.samples.len() == auto.samples.len()
                    && p.patches.len() == auto.patches.len()
                    && same_assets(auto, &p)?,
                "자동 선택 이후 후보의 악보 또는 악기가 바뀌었습니다."
            );
            Ok(p)
        };
        let flash = load(
            self.flash
                .as_deref()
                .context("Flash 폴더 이름이 없습니다.")?,
            false,
        )?;
        let lego = load(
            self.lego.as_deref().context("Lego 폴더 이름이 없습니다.")?,
            true,
        )?;
        let mut other = vec![Vec::new(); self.tracks.len()];
        for (id, t) in auto.tracks.iter().enumerate() {
            let f = &flash.tracks[id];
            let l = &lego.tracks[id];
            if let Some(i) = self.tracks.iter().position(|&k| k == id) {
                let (selected, alternative) = match self.decisions[i].selected {
                    Model::Flash => (f, l),
                    Model::Lego => (l, f),
                };
                let mut check = alternative.clone();
                other[i] = std::mem::replace(&mut check.notes, t.notes.clone());
                ensure!(
                    t == selected && *t == check,
                    "{} 후보의 설정이나 자동 선택 음표가 달라졌습니다.",
                    t.name
                );
            } else {
                ensure!(t == f && t == l, "후보의 기존 채널이 달라졌습니다.");
            }
        }
        Ok(other)
    }
}

pub struct Manual {
    pub dir: PathBuf,
    pub selection: Selection,
    pub draft: Option<Box<Draft>>,
}

impl Manual {
    pub fn choices(dir: &Path, count: usize) -> Result<Selection> {
        let selection = Selection::decode(&fs::read(dir.join("selection.json"))?, count)?;
        ensure!(
            dir.join("mix.amm").is_file() && dir.join("mix.flac").is_file(),
            "직접 조합한 파트와 AMM을 확인하세요."
        );
        Ok(selection)
    }

    pub fn read(dir: PathBuf, count: usize) -> Result<(Self, Sample)> {
        let selection = Self::choices(&dir, count)?;
        let audio = crate::sample_import::read(&dir.join("mix.flac"))?;
        Ok((
            Self {
                dir,
                selection,
                draft: None,
            },
            audio,
        ))
    }

    pub fn compose(
        dir: &Path,
        selection: &Selection,
        draft: &mut Option<Box<Draft>>,
    ) -> Result<Project> {
        let (src, mut score, alternatives) = Sources::open(dir, selection.picks.len())?;
        let ids = &src.tracks;
        if let Some(live) = draft.as_ref() {
            ensure!(
                live.score.tracks == score.tracks
                    && live.score.samples.len() == score.samples.len()
                    && live.score.patches.len() == score.patches.len()
                    && same_assets(&live.score, &score)?,
                "비교 중 자동 선택본이 변경되었습니다. 원래 비교 결과를 다시 열어 주세요."
            );
        }
        let clock = amm_runtime::SongTime::new(&score, crate::audio_export::RATE);
        for (i, other) in alternatives.into_iter().enumerate() {
            let track = &mut score.tracks[ids[i]];
            let auto = std::mem::take(&mut track.notes);
            let takes = match src.decisions[i].selected {
                Model::Flash => [auto, other],
                Model::Lego => [other, auto],
            };
            track.notes = selection.notes(i, &clock, takes)?;
        }
        score.validate()?;
        if let Some(live) = draft.as_mut() {
            let span = src.range.unwrap_or([0., live.base.end()]);
            let added = additions(&live.base, &score, ids, span)?;
            ensure!(
                live.changes
                    .iter()
                    .map(|&(id, _)| id)
                    .eq(ids.iter().copied()),
                "시안과 선택한 채널이 다릅니다."
            );
            live.changes = ids
                .iter()
                .zip(added)
                .map(|(&id, notes)| (id, notes.len()))
                .collect();
            live.score = score.clone();
        }
        Ok(score)
    }

    pub fn make(
        dir: PathBuf,
        selection: impl Into<Selection>,
        mut draft: Option<Box<Draft>>,
    ) -> Result<(Self, Sample)> {
        let selection = selection.into();
        let original = dir.join("added.amm");
        let score = Self::compose(&dir, &selection, &mut draft)?;
        // Publish only complete mixes. The automatic AMM and its comparison audio stay intact.
        let folder = tempfile::Builder::new().prefix("Mix-").tempdir_in(&dir)?;
        let amm = folder.path().join("mix.amm");
        score.save(&amm)?;
        credits(&amm, &original)?;
        let flac = folder.path().join("mix.flac");
        comparison_export(&score).write(score, &flac)?;
        let audio = crate::sample_import::read(&flac)?;
        fs::write(folder.path().join("selection.json"), selection.encode()?)?;
        Ok((
            Self {
                dir: folder.keep(),
                selection,
                draft,
            },
            audio,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ace::audition::{Audition, Monitor, Target};
    use crate::project::Family;
    use std::sync::mpsc;

    fn note(at: f64, len: f64, key: u8) -> Note {
        Note {
            at,
            len,
            key,
            strength: 0.75,
            patch: None,
            pitch_curve: None,
            articulation: None,
        }
    }

    fn base() -> Project {
        let mut p = Project::empty();
        let patch = p.add("keys", 24000, vec![2400; 2400], 60, Family::Keys);
        let id = p.track("chords", patch);
        p.tracks[id].notes = vec![note(0., 4., 60)];
        p
    }

    #[test]
    fn overlap_is_time_weighted_and_ignores_non_overlapping_notes() {
        let score = rate(
            &[note(1., 2., 60)],
            &[(0., 1., 61), (1., 0.5, 61), (1.5, 1.5, 64), (3., 4., 60)],
            4.,
            None,
            None,
        );
        assert_eq!(score.harmony, 0.75);
        assert_eq!(score.separation, 0.75);
        assert!(score.total.is_finite());
    }

    #[test]
    fn reject_replaced_notes_extra_tracks_and_wrong_instruments() -> Result<()> {
        let mut base = base();
        base.tracks[0].notes[0].len = 1.;
        let mut c = base.clone();
        c.tracks[0].notes.push(note(2., 1., 62));
        assert_eq!(
            additions(&base, &c, &[0], [1., 4.])?[0],
            vec![note(2., 1., 62)]
        );
        assert!(additions(&base, &c, &[0, 0], [1., 4.]).is_err());
        c.tracks[0].notes[1].at = 0.75;
        assert!(additions(&base, &c, &[0], [0., 4.]).is_err());
        c.tracks[0].notes[1].at = 2.;
        c.tracks[0].notes[0].key = 65;
        assert!(additions(&base, &c, &[0], [0., 4.]).is_err());
        c.tracks[0].notes[0].key = 60;
        c.patches[0].name = "changed".into();
        assert!(additions(&base, &c, &[0], [0., 4.]).is_err());
        c.patches = base.patches.clone();
        c.track("extra", 0);
        assert!(additions(&base, &c, &[0], [0., 4.]).is_err());
        Ok(())
    }

    fn fixture(root: &Path) -> Result<(PathBuf, Draft, [PathBuf; 2])> {
        fixture_with_parts(root, 2)
    }

    fn fixture_with_parts(root: &Path, count: usize) -> Result<(PathBuf, Draft, [PathBuf; 2])> {
        let base = base();
        let mut dirs = [PathBuf::new(), PathBuf::new()];
        for (i, keys) in [[61, 67, 62], [64, 61, 65]].into_iter().enumerate() {
            let mut p = base.clone();
            for (k, name) in keys.into_iter().zip(["one", "two", "three"]).take(count) {
                let id = p.track(name, 0);
                p.tracks[id].notes.push(note(0., 2., k));
            }
            let dir = root.join(format!("Part-{i}"));
            fs::create_dir(&dir)?;
            p.save(&dir.join("added.amm"))?;
            let part = if i == 0 {
                json!({"abc":true})
            } else {
                json!({"task":"lego"})
            };
            let req = json!({"mode":"Complete","tracks":(1..=count).collect::<Vec<_>>(),"parts":vec![part;count]});
            fs::write(dir.join("request.json"), serde_json::to_vec(&req)?)?;
            dirs[i] = dir;
        }
        let (tx, _) = mpsc::channel();
        let (out, draft) = combine(base.clone(), (1, 0), root, dirs.clone(), &tx)?;
        Ok((out, draft, dirs))
    }

    fn prepare(album: &super::super::Album) -> Result<Audition> {
        let job = Audition::start(album)?;
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            if let Some(result) = job.poll() {
                return result;
            }
            ensure!(std::time::Instant::now() < limit, "preview timed out");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn solos_and_instant_mix_follow_the_selected_models_without_writing_files() -> Result<()> {
        use Model::*;
        let root = tempfile::tempdir()?;
        let (dir, _, _) = fixture(root.path())?;
        let album = super::super::Album::read(dir.clone())?;
        let files = fs::read_dir(&dir)?.count();
        let audio = prepare(&album)?;
        let flash = audio.samples(Monitor::Solo(0), &[Flash, Lego])[0];
        let lego = audio.samples(Monitor::Solo(0), &[Lego, Lego])[0];
        assert_ne!(flash.pcm, lego.pcm);
        assert_eq!(flash.frames(), album.tracks[1].frames());
        assert_eq!(
            flash.pcm,
            audio.samples(Monitor::Solo(0), &[Flash, Flash])[0].pcm
        );
        for (picks, index) in [([Flash, Flash], 3), ([Lego, Lego], 4), ([Lego, Flash], 1)] {
            assert_eq!(
                audio.samples(Monitor::Ensemble, &picks)[0].pcm,
                album.tracks[index].pcm
            );
        }
        let picks = vec![Flash, Lego];
        let mixed = audio.samples(Monitor::Ensemble, &picks);
        assert_eq!(mixed.len(), 1);
        assert_eq!(fs::read_dir(&dir)?.count(), files);
        let (_, saved) = Manual::make(dir, picks, None)?;
        assert_eq!(mixed[0].frames(), saved.frames());
        assert!(
            mixed[0]
                .pcm
                .iter()
                .zip(saved.pcm.iter())
                .all(|(a, b)| (a - b).abs() < 1e-5)
        );
        Ok(())
    }

    #[test]
    fn alternating_takes_keep_the_other_choices_in_solo_and_ensemble() -> Result<()> {
        use Model::*;
        let root = tempfile::tempdir()?;
        let (dir, _, _) = fixture(root.path())?;
        let album = super::super::Album::read(dir)?;
        let audio = prepare(&album)?;
        let picks = [Lego, Flash];
        for i in 0..2 {
            for monitor in [Monitor::Solo(i), Monitor::Ensemble] {
                let (takes, fixed) = audio.alternating(monitor, &picks, Target::Part(i))?;
                assert!(fixed.is_empty());
                assert_ne!(takes[0].pcm, takes[1].pcm);
                for (model, take) in [Flash, Lego].into_iter().zip(takes) {
                    let mut expected = picks;
                    expected[i] = model;
                    assert_eq!(take.pcm, audio.samples(monitor, &expected)[0].pcm);
                }
            }
        }
        let ([a, b], fixed) = audio.alternating(Monitor::Ensemble, &picks, Target::All)?;
        assert!(fixed.is_empty());
        assert_eq!(a.pcm, album.tracks[3].pcm);
        assert_eq!(b.pcm, album.tracks[4].pcm);
        Ok(())
    }

    #[test]
    fn larger_ensemble_uses_one_backing_and_one_synchronized_voice_per_part() -> Result<()> {
        use Model::*;
        let root = tempfile::tempdir()?;
        let (dir, _, _) = fixture_with_parts(root.path(), 3)?;
        let album = super::super::Album::read(dir)?;
        let audio = prepare(&album)?;
        let picks = [Flash, Lego, Flash];
        let layers = audio.samples(Monitor::Ensemble, &picks);
        assert_eq!(layers.len(), 4);
        // The all-Flash combination is also cached as a single master.
        // Even across that boundary the other stems must stay fixed.
        let (pair, fixed) = audio.alternating(Monitor::Ensemble, &picks, Target::Part(1))?;
        assert_eq!(fixed.len(), 3);
        for (a, b) in fixed.iter().zip([layers[0], layers[1], layers[3]]) {
            assert_eq!(a.pcm, b.pcm);
        }
        assert_ne!(pair[0].pcm, pair[1].pcm);
        assert_eq!(pair[1].pcm, layers[2].pcm);
        assert!(layers[0].pcm.iter().any(|x| x.abs() > 0.));
        for i in 0..3 {
            let solo = audio.samples(Monitor::Solo(i), &picks);
            assert_eq!(solo.len(), 1);
            assert_eq!(layers[i + 1].pcm, solo[0].pcm);
            assert_eq!(layers[i + 1].frames(), layers[0].frames());
        }
        Ok(())
    }

    #[test]
    fn region_cuts_follow_tempo_and_preserve_shared_notes() -> Result<()> {
        use Model::*;
        let mut p = base();
        p.bpm = 120.;
        p.controls.push(crate::project::Control {
            beat: 2.,
            action: Action::Tempo(60.),
        });
        let clock = amm_runtime::SongTime::new(&p, 48000);
        let mut selection = Selection::from(vec![Flash]);
        selection.assign(crate::app::ace::Region {
            part: 0,
            start: 0.5,
            end: 2.,
            model: Lego,
        });
        let shared = note(0.25, 3.5, 45);
        let notes = selection.notes(
            0,
            &clock,
            [
                vec![shared.clone(), note(0., 4., 60)],
                vec![shared.clone(), note(0., 4., 72)],
            ],
        )?;
        assert_eq!(
            notes,
            [note(0., 1., 60), shared, note(1., 2., 72), note(3., 1., 60)]
        );
        Ok(())
    }

    #[test]
    fn segmented_mix_reopens_and_applies_as_one_edit() -> Result<()> {
        use crate::app::ace::{Alternation, Region};
        use Model::*;
        let root = tempfile::tempdir()?;
        let (out, draft, _) = fixture(root.path())?;
        let auto = fs::read(out.join("added.amm"))?;
        let mut current = draft.base.clone();
        let original = current.clone();
        let mut plan = Selection::from(vec![Flash, Flash]);
        for (part, start, end) in [(0, 0.25, 0.75), (1, 0., 0.5)] {
            plan.assign(Region {
                part,
                start,
                end,
                model: Lego,
            });
        }
        let (mix, _) = Manual::make(out.clone(), plan.clone(), Some(Box::new(draft)))?;
        let album = super::super::Album::read(mix.dir.clone())?;
        assert_eq!(album.manual.as_ref().unwrap().selection, plan);
        let audio = prepare(&album)?;
        let layers = audio.layers(Monitor::Ensemble, &plan, None)?;
        assert_eq!(layers.len(), 3);
        assert_eq!(layers[1].cues.len(), 3);
        assert_eq!(layers[2].cues.len(), 2);
        let mut alt = Alternation::new(Target::Part(0));
        let ab = audio.layers(Monitor::Ensemble, &plan, Some(&mut alt))?;
        assert!(ab[0].next.is_some());
        assert_eq!(ab[2].cues, layers[2].cues);
        let saved = Project::open(&mix.dir.join("mix.amm"))?;
        assert_eq!(saved.tracks[0], original.tracks[0]);
        assert_eq!(
            saved.tracks[1]
                .notes
                .iter()
                .map(|n| n.key)
                .collect::<Vec<_>>(),
            [61, 64, 61]
        );
        assert_eq!(
            saved.tracks[2]
                .notes
                .iter()
                .map(|n| n.key)
                .collect::<Vec<_>>(),
            [61, 67]
        );
        let mut h = crate::edit_history::History::new(&current);
        mix.draft.unwrap().apply(&mut current, &mut h, 1)?;
        assert_eq!(current.tracks, saved.tracks);
        assert_eq!(h.restore(0)?.tracks, original.tracks);
        assert_eq!(fs::read(out.join("added.amm"))?, auto);
        Ok(())
    }

    #[test]
    fn auto_regions_switch_both_parts_independently_across_tempo_change() -> Result<()> {
        use Model::*;
        let root = tempfile::tempdir()?;
        let (out, _, _) = fixture(root.path())?;
        let file = out.join("added.amm");
        let mut score = Project::open(&file)?;
        score.bpm = 120.;
        score.controls = vec![crate::project::Control {
            beat: 4.,
            action: Action::Tempo(60.),
        }];
        score.tracks[0].notes = vec![note(0., 8., 60)];
        let mut request: Value = serde_json::from_slice(&fs::read(out.join("request.json"))?)?;
        for (i, good_key) in [64, 67].into_iter().enumerate() {
            let good_first = vec![note(0., 3., good_key), note(4., 3., 61)];
            let good_last = vec![note(0., 3., 61), note(4., 3., good_key)];
            let flash_first = i == 0;
            let auto_flash = request["decisions"][i]["selected"] == "Flash";
            let (auto, other) = if auto_flash == flash_first {
                (good_first, good_last)
            } else {
                (good_last, good_first)
            };
            score.tracks[i + 1].notes = auto;
            request["alternatives"][i] = json!(other);
        }
        score.save(&file)?;
        fs::write(out.join("request.json"), serde_json::to_vec(&request)?)?;
        let plan = auto_regions::suggest(&out, 2, 6., 4)?;
        let windows = &plan.analysis.as_ref().unwrap().windows;
        assert_eq!(windows.len(), 2);
        assert_eq!(
            (windows[0].end, windows[1].start, windows[1].end),
            (2., 2., 6.)
        );
        for (i, (first, last)) in [(Flash, Lego), (Lego, Flash)].into_iter().enumerate() {
            assert_eq!(plan.in_range(i, 0., 2.), Some(first));
            assert_eq!(plan.in_range(i, 2., 6.), Some(last));
        }
        Ok(())
    }

    #[test]
    fn auto_regions_are_editable_and_reopen_with_the_original_grades() -> Result<()> {
        use crate::app::ace::Region;
        let root = tempfile::tempdir()?;
        let (out, draft, _) = fixture(root.path())?;
        let before = fs::read(out.join("added.amm"))?;
        let mut plan = auto_regions::suggest(&out, 2, 2., 8)?;
        assert_eq!(plan.regions.len(), 2);
        let w = plan.analysis.as_ref().unwrap().windows[0].clone();
        assert_eq!(w.parts.len(), 2);
        let other = match w.parts[0].selected {
            Model::Flash => Model::Lego,
            Model::Lego => Model::Flash,
        };
        plan.assign(Region {
            part: 0,
            start: 0.25,
            end: 0.5,
            model: other,
        });
        assert_eq!(plan.in_range(0, 0.25, 0.5), Some(other));
        assert_eq!(plan.in_range(1, 0.25, 0.5), Some(w.parts[1].selected));
        let (mix, _) = Manual::make(out.clone(), plan.clone(), Some(Box::new(draft)))?;
        let album = super::super::Album::read(mix.dir)?;
        assert_eq!(album.manual.unwrap().selection, plan);
        assert!(plan.analysis.as_ref().unwrap().edited);
        assert_eq!(plan.analysis.unwrap().windows[0], w);
        assert_eq!(fs::read(out.join("added.amm"))?, before);
        Ok(())
    }

    #[test]
    fn manual_mixes_preserve_auto_and_apply_one_reversible_change() -> Result<()> {
        let root = tempfile::tempdir()?;
        let (out, draft, _) = fixture(root.path())?;
        let auto = fs::read(out.join("added.amm"))?;
        let original = draft.base.clone();
        let picks = vec![Model::Flash, Model::Lego];
        let (mix, _) = Manual::make(out.clone(), picks.clone(), Some(Box::new(draft)))?;
        let result = Project::open(&mix.dir.join("mix.amm"))?;
        assert_eq!(result.tracks[0], original.tracks[0]);
        assert_eq!(result.tracks[1].notes, [note(0., 2., 61)]);
        assert_eq!(result.tracks[2].notes, [note(0., 2., 61)]);
        assert_eq!(fs::read(out.join("added.amm"))?, auto);
        let mut current = original.clone();
        let mut h = crate::edit_history::History::new(&current);
        let live = mix.draft.unwrap();
        assert!(!live.valid(2, &h));
        live.apply(&mut current, &mut h, 1)?;
        assert_eq!(current.tracks, result.tracks);
        assert_eq!(h.node_id(), 1);
        assert_eq!(h.restore(0)?.tracks, original.tracks);
        let reopened = super::super::Album::read(mix.dir.clone())?;
        assert_eq!(reopened.tracks.len(), 6);
        let saved = reopened.manual.unwrap();
        assert_eq!(saved.selection.picks, picks);
        assert!(saved.draft.is_none());
        assert_eq!(reopened.saved, [(mix.dir, picks.into())]);
        Ok(())
    }

    #[test]
    fn unsaved_selection_survives_cleanup_and_reopened_scores_reject_unrelated_edits() -> Result<()>
    {
        let root = tempfile::tempdir()?;
        let (out, draft, dirs) = fixture(root.path())?;
        let mut outputs = crate::app::ace::cleanup::Outputs::default();
        for dir in dirs {
            outputs.created(dir);
        }
        outputs.created(out.clone());
        outputs.finish(&out)?;
        let mut p = draft.base.clone();
        let mut live = Some(Box::new(draft));
        let plan = vec![Model::Lego, Model::Flash].into();
        let score = Manual::compose(&out, &plan, &mut live)?;
        assert_eq!(score.tracks[1].notes, [note(0., 2., 64)]);
        assert_eq!(score.tracks[2].notes, [note(0., 2., 67)]);
        let mut wrong = p.clone();
        wrong.tracks[0].notes[0].key += 1;
        assert!(Draft::reopen(&wrong, score.clone(), (1, 0), &out, Mode::Complete).is_err());
        Draft::reopen(&p, score.clone(), (1, 0), &out, Mode::Complete)?;
        let mut h = crate::edit_history::History::new(&p);
        live.unwrap().apply(&mut p, &mut h, 1)?;
        assert!(outputs.clean(&out, None).is_empty());
        assert_eq!(fs::read_dir(root.path())?.count(), 0);
        assert_eq!(p.tracks, score.tracks);
        let amm = root.path().join("final.amm");
        p.save(&amm)?;
        assert_eq!(Project::open(&amm)?.tracks, p.tracks);
        assert_eq!(h.restore(0)?.tracks, base().tracks);
        Ok(())
    }

    #[test]
    fn legacy_folders_and_portable_alternatives() -> Result<()> {
        let root = tempfile::tempdir()?;
        let (out, _, _) = fixture(root.path())?;
        let path = out.join("request.json");
        let mut report: Value = serde_json::from_slice(&fs::read(&path)?)?;
        let alternatives = report
            .as_object_mut()
            .unwrap()
            .remove("alternatives")
            .unwrap();
        fs::write(&path, serde_json::to_vec(&report)?)?;
        let picks = vec![Model::Flash, Model::Flash];
        let (mix, _) = Manual::make(out.clone(), picks.clone(), None)?;
        let result = Project::open(&mix.dir.join("mix.amm"))?;
        assert_eq!(result.tracks[1].notes, [note(0., 2., 61)]);
        assert_eq!(result.tracks[2].notes, [note(0., 2., 67)]);
        report["flash"] = json!("../outside");
        fs::write(&path, serde_json::to_vec(&report)?)?;
        assert!(Manual::make(out.clone(), picks.clone(), None).is_err());
        report["alternatives"] = alternatives;
        fs::write(&path, serde_json::to_vec(&report)?)?;
        let (portable, _) = Manual::make(out.clone(), picks.clone(), None)?;
        assert_eq!(
            Project::open(&portable.dir.join("mix.amm"))?.tracks,
            result.tracks
        );
        report["tracks"] = json!([1, 1]);
        fs::write(&path, serde_json::to_vec(&report)?)?;
        assert!(Manual::make(out, picks, None).is_err());
        Ok(())
    }
    #[test]
    fn saved_mix_keeps_whole_voices_and_reopens_without_a_live_draft() -> Result<()> {
        let root = tempfile::tempdir()?;
        let base = base();
        let (out, draft, dirs) = fixture(root.path())?;
        assert_eq!(draft.score.tracks[0], base.tracks[0]);
        assert_eq!(draft.score.tracks[1].notes, [note(0., 2., 64)]);
        assert_eq!(draft.score.tracks[2].notes, [note(0., 2., 67)]);
        let reopened = super::super::Album::read(out)?;
        assert_eq!(reopened.tracks.len(), 5);
        assert_eq!(reopened.decisions[0].selected, Model::Lego);
        assert_eq!(reopened.decisions[1].selected, Model::Flash);
        assert!(matches!(
            reopened.comparison,
            super::super::local::Comparison::Part(None)
        ));
        for (i, dir) in dirs.iter().enumerate() {
            assert_eq!(&locate(root.path(), None, i == 1)?, dir);
        }
        Ok(())
    }
}
