//! Generate editable AMM drafts without writing to the editor's open path.
#[path = "part_choice.rs"]
pub(super) mod choice;
#[path = "part_ui.rs"]
mod ui;
use super::{Album, Environment, Progress, local};
use crate::{
    audio_export::{Export, Format, Output},
    bank::BankCatalog,
    edit_history::History,
    project::{Action, Family, Note, Project},
};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::Sender,
};

#[derive(Clone, PartialEq)]
enum Instrument {
    Current(usize),
    Bank(usize, String),
}

const FAMILIES: [(&str, &str); 7] = [
    ("strings", "현악"),
    ("woodwinds", "목관"),
    ("brass", "금관"),
    ("keyboard", "건반"),
    ("guitar", "기타"),
    ("bass", "베이스"),
    ("synth", "신시사이저"),
];

#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    #[default]
    Add,
    Rewrite,
    Complete,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Add => "채널 추가",
            Self::Rewrite => "구간 재작곡",
            Self::Complete => "여러 채널 완성",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Engine {
    #[cfg_attr(not(feature = "ace-flash"), default)]
    Lego,
    #[cfg(feature = "ace-flash")]
    #[default]
    Flash,
}

#[derive(Clone, Default)]
pub(super) struct Form {
    engine: Engine,
    auto: bool,
    reuse: bool,
    #[cfg(feature = "ace-flash")]
    folders: [Option<PathBuf>; 2],
    mode: Mode,
    prompt: String,
    single: Voice,
    rewrite: Voice,
    group: Vec<Voice>,
    focus: usize,
    range: Option<[f64; 2]>,
    limited: bool,
}

#[derive(Clone)]
struct Voice {
    target: Option<usize>,
    direction: String,
    family: usize,
    name: String,
    instrument: Option<Instrument>,
    filter: String,
    register: u8,
    adjust_octave: bool,
    #[cfg(feature = "ace-flash")]
    sparse: bool,
    volume: u8,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            target: None,
            direction: String::new(),
            family: 0,
            name: String::new(),
            instrument: None,
            filter: String::new(),
            register: 72,
            adjust_octave: false,
            #[cfg(feature = "ace-flash")]
            sparse: true,
            volume: 85,
        }
    }
}

#[derive(Clone)]
pub(super) struct Draft {
    revision: (u64, usize),
    base: Project,
    score: Project,
    changes: Vec<(usize, usize)>,
    mode: Mode,
}

impl Draft {
    pub(super) fn target(&self) -> usize {
        self.changes[0].0
    }

    // Reopened comparisons have no live revision. Accept only additions whose
    // entire backing score and embedded instruments still match the editor.
    pub(super) fn reopen(
        base: &Project,
        score: Project,
        revision: (u64, usize),
        dir: &Path,
        mode: Mode,
    ) -> Result<Self> {
        score.validate()?;
        #[derive(serde::Deserialize)]
        struct Targets {
            tracks: Vec<usize>,
            range: Option<[f64; 2]>,
        }
        let targets = if mode == Mode::Add {
            Targets {
                tracks: vec![base.tracks.len()],
                range: None,
            }
        } else {
            serde_json::from_slice(&fs::read(dir.join("request.json"))?)?
        };
        let span = targets.range.unwrap_or([0., base.end()]);
        ensure!(
            !targets.tracks.is_empty()
                && span[0] >= 0.
                && span[0] < span[1]
                && span[1] <= base.end(),
            "현재 곡과 작곡 범위가 다릅니다."
        );
        let mut backing = base.clone();
        if mode == Mode::Rewrite {
            ensure!(targets.tracks.len() == 1, "재작곡 채널을 확인하세요.");
            let t = backing
                .tracks
                .get_mut(targets.tracks[0])
                .context("재작곡 채널이 없습니다.")?;
            clear_region(&mut t.notes, span);
        }
        let notes = choice::additions(&backing, &score, &targets.tracks, span)?;
        let changes = targets
            .tracks
            .into_iter()
            .zip(notes)
            .map(|(id, n)| (id, n.len()))
            .collect();
        Ok(Self {
            base: base.clone(),
            score,
            revision,
            changes,
            mode,
        })
    }

    pub(super) fn valid(&self, doc: u64, history: &History) -> bool {
        !history.has_pending_edits() && self.revision == (doc, history.node_id())
    }

    pub(super) fn summary(&self) -> String {
        self.changes
            .iter()
            .map(|&(id, count)| format!("{} · {}음", self.score.tracks[id].name, count))
            .collect::<Vec<_>>()
            .join(" / ")
    }

    pub(super) fn apply(
        self,
        original: &mut Project,
        history: &mut History,
        doc: u64,
    ) -> Result<()> {
        ensure!(self.valid(doc, history), "편집 시점이 바뀌었습니다.");
        ensure!(
            self.base.tracks == original.tracks
                && self.base.bpm == original.bpm
                && self.base.controls == original.controls
                && self.base.song_info == original.song_info
                && self.base.patches.len() == original.patches.len()
                && self.base.samples.len() == original.samples.len()
                && self.base.mute_all_channels == original.mute_all_channels,
            "생성 이후 악보가 변경되었습니다."
        );
        let label = format!("{} · {}", self.mode.label(), self.summary());
        let mut next = self.score;
        if next.patches.len() > original.patches.len() {
            history.mark_assets("AI 악기 내장");
            original.linked_banks.clear();
            original
                .patches
                .extend(next.patches.drain(original.patches.len()..));
            original
                .samples
                .extend(next.samples.drain(original.samples.len()..));
        }
        original.tracks = next.tracks;
        history.finish_ai(original, &label);
        Ok(())
    }
}

// A note straddling either boundary may carry a pitch curve or tracker
// articulation. Keep it intact, then fit new notes only into unoccupied time.
fn clear_region(notes: &mut Vec<Note>, [start, end]: [f64; 2]) {
    notes.retain(|n| n.at < start || n.at + n.len > end);
}

fn fit_notes(mut generated: Vec<Note>, kept: &[Note], [start, end]: [f64; 2]) -> Vec<Note> {
    let mut busy: Vec<_> = kept.iter().map(|n| (n.at, n.at + n.len)).collect();
    busy.sort_by(|a, b| a.0.total_cmp(&b.0));
    generated.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut result = Vec::new();
    let mut pos = start;
    let mut spans = busy.into_iter().peekable();
    for mut note in generated {
        let stop = (note.at + note.len).min(end);
        pos = pos.max(note.at);
        while let Some(&(a, b)) = spans.peek() {
            if a > pos {
                break;
            }
            pos = pos.max(b);
            spans.next();
        }
        let until = spans.peek().map_or(stop, |&(a, _)| stop.min(a));
        if until - pos >= 0.04 {
            note.at = pos;
            note.len = until - pos;
            result.push(note);
            pos = until;
        }
    }
    result
}

// 반복 구간도 편집 위치는 하나다. 구간 편집과 모델 비교에서는 반복을 펼치지 않는다.
fn comparison_export(base: &Project, linear: bool) -> Export {
    Export {
        output: Output {
            bits: 24,
            ..Default::default()
        },
        format: Format::Flac,
        range: (linear
            && base
                .control_events()
                .any(|(_, a)| matches!(a, Action::Jump { .. })))
        .then(|| [0., base.playback_end()]),
        stems: false,
        volume: 100,
    }
}

fn pitched(p: &Project) -> Vec<(f64, f64, u8)> {
    let solo = p.tracks.iter().any(|t| t.solo);
    p.tracks
        .iter()
        .filter(|t| !t.mute && t.volume > 0 && (!solo || t.solo))
        .flat_map(|t| {
            t.notes.iter().filter_map(move |n| {
                let id = if t.use_channel_patch {
                    t.patch
                } else {
                    n.patch.unwrap_or(t.patch)
                };
                (p.patches[id].family != Family::Drums && n.strength > 0. && n.len > 0.)
                    .then_some((n.at, n.len, n.key))
            })
        })
        .collect()
}

fn credits(out: &Path, bank: &Path) -> Result<()> {
    let mut source = zip::ZipArchive::new(fs::File::open(bank)?)?;
    let file = fs::OpenOptions::new().read(true).write(true).open(out)?;
    let mut dest = zip::ZipWriter::new_append(file)?;
    for i in 0..source.len() {
        let entry = source.by_index_raw(i)?;
        if !entry.is_dir()
            && entry.enclosed_name().is_some()
            && (entry.name()?.starts_with("credits/") || entry.name()?.starts_with("licenses/"))
        {
            let name = format!("credits/part/{}", entry.name()?);
            dest.raw_copy_file_rename(entry, name)?;
        }
    }
    dest.finish()?;
    Ok(())
}

// Map the linear reference recording back to score time, including tempo changes.
fn timeline(base: &Project) -> Vec<(f64, f64)> {
    let clock = amm_runtime::SongTime::new(base, crate::audio_export::RATE);
    let end = base.end();
    let mut beats = vec![0., end];
    beats.extend(base.control_events().filter_map(|(beat, action)| {
        (matches!(action, Action::Tempo(_)) && beat > 0. && beat < end).then_some(beat)
    }));
    beats.sort_by(f64::total_cmp);
    beats.dedup();
    beats.into_iter().map(|b| (clock.seconds(b), b)).collect()
}

impl Voice {
    fn prepare(&self, score: &mut Project, env: &Environment) -> Result<usize> {
        if let Some(id) = self.target {
            let track = score
                .tracks
                .get(id)
                .context("대상 채널을 다시 선택하세요.")?;
            ensure!(
                score.patches[track.patch].family != Family::Drums,
                "선율 채널을 선택하세요."
            );
            ensure!(
                !track.mute
                    && track.volume > 0
                    && (track.solo || !score.tracks.iter().any(|t| t.solo)),
                "대상 채널의 음소거와 솔로 설정을 확인하세요."
            );
            return Ok(id);
        }
        let patch = match self.instrument.as_ref().context("악기를 선택하세요.")? {
            Instrument::Current(id) => *id,
            Instrument::Bank(index, name) => {
                let path = env.bank.as_ref().context("AMI를 선택하세요.")?;
                let mut catalog = BankCatalog::open(path)?;
                let mut selected = vec![false; catalog.instruments().len()];
                ensure!(
                    catalog
                        .instruments()
                        .nth(*index)
                        .is_some_and(|p| &p.name == name),
                    "AMI 악기 목록이 바뀌었습니다."
                );
                selected[*index] = true;
                catalog.append_selected(&selected, score)?.0
            }
        };
        let sound = score
            .patches
            .get(patch)
            .context("악기를 다시 선택하세요.")?;
        ensure!(
            sound.family != Family::Drums,
            "현재는 음높이가 있는 선율 악기를 선택하세요."
        );
        let name = if self.name.trim().is_empty() {
            sound.name.clone()
        } else {
            self.name.trim().to_owned()
        };
        let solo = score.tracks.iter().any(|t| t.solo);
        let id = score.track(&name, patch);
        score.tracks[id].volume = self.volume;
        score.tracks[id].solo = solo;
        Ok(id)
    }
}

#[derive(serde::Deserialize)]
struct ResultPart {
    #[cfg(feature = "ace-flash")]
    session: Option<String>,
    notes: Vec<Note>,
    options: serde_json::Value,
}

fn edit_track(
    track: &mut crate::project::Track,
    generated: Vec<Note>,
    mode: Mode,
    range: [f64; 2],
    end: f64,
) -> Result<Vec<Note>> {
    ensure!(
        generated
            .iter()
            .all(|n| n.patch.is_none() && n.at >= 0. && n.len > 0. && n.at + n.len <= end + 1e-6),
        "새 음표의 범위를 확인하세요."
    );

    let mut updated = track.notes.clone();
    if mode == Mode::Rewrite {
        clear_region(&mut updated, range);
    }
    let notes = if mode != Mode::Add {
        fit_notes(generated, &updated, range)
    } else {
        generated
    };
    ensure!(
        !notes.is_empty(),
        "{}에 넣을 음표가 없습니다. 구간 또는 프롬프트를 바꿔 보세요.",
        track.name
    );
    updated.extend_from_slice(&notes);
    if track.notes.is_sorted_by(|a, b| a.at <= b.at) {
        updated.sort_by(|a, b| a.at.total_cmp(&b.at));
    }
    ensure!(
        track.notes != updated,
        "변경된 음표가 없습니다. 시드를 바꿔 보세요."
    );
    track.notes = updated;
    Ok(notes)
}

impl Form {
    fn voices(&self) -> &[Voice] {
        match self.mode {
            Mode::Add => std::slice::from_ref(&self.single),
            Mode::Rewrite => std::slice::from_ref(&self.rewrite),
            Mode::Complete => &self.group,
        }
    }

    fn span(&self) -> Option<[f64; 2]> {
        match self.mode {
            Mode::Rewrite => self.range,
            Mode::Complete if self.limited => self.range,
            _ => None,
        }
    }

    fn prepare(
        &self,
        base: &Project,
        env: &Environment,
        range: [f64; 2],
    ) -> Result<(Project, Vec<usize>)> {
        let voices = self.voices();
        ensure!(
            self.mode != Mode::Complete || voices.len() >= 2,
            "두 파트 이상을 선택하세요."
        );
        let mut score = base.clone();
        let mut ids = Vec::new();
        for voice in voices {
            if let Some(id) = voice.target {
                ensure!(
                    id < base.tracks.len() && !ids.contains(&id),
                    "기존 채널은 한 번만 선택하세요."
                );
                ensure!(
                    !base
                        .song_info
                        .phrases
                        .iter()
                        .any(|g| g.slots.iter().any(|s| s.track == id
                            && s.at < range[1]
                            && s.at + g.beats > range[0])),
                    "연결된 구절이 포함되어 있습니다. 구간을 줄이거나 구절 연결을 먼저 해제하세요."
                );
            }
            ids.push(voice.prepare(&mut score, env)?);
        }
        Ok((score, ids))
    }

    fn generate(
        &self,
        base: Project,
        revision: (u64, usize),
        env: Environment,
        output: PathBuf,
        seed: u32,
        tx: Sender<Progress>,
    ) -> Result<Album> {
        #[cfg(not(feature = "ace-flash"))]
        let (dir, draft) = self.generate_one(base, revision, env, output, seed, tx)?;
        #[cfg(feature = "ace-flash")]
        let (dir, draft) = if self.mode == Mode::Complete && self.auto {
            let dirs = if self.reuse {
                [
                    choice::locate(&output, self.folders[0].as_deref(), false)?,
                    choice::locate(&output, self.folders[1].as_deref(), true)?,
                ]
            } else {
                // Run the transient Lego process before starting the persistent
                // Flash service. Each take starts with the same original score.
                let mut run = self.clone();
                run.engine = Engine::Lego;
                let lego = run
                    .generate_one(
                        base.clone(),
                        revision,
                        env.clone(),
                        output.clone(),
                        seed,
                        tx.clone(),
                    )?
                    .0;
                run.engine = Engine::Flash;
                let flash = run
                    .generate_one(
                        base.clone(),
                        revision,
                        env,
                        output.clone(),
                        seed,
                        tx.clone(),
                    )?
                    .0;
                [flash, lego]
            };
            choice::combine(base, revision, &output, dirs, &tx)?
        } else {
            self.generate_one(base, revision, env, output, seed, tx)?
        };
        let mut album = Album::read(dir)?;
        album.comparison = local::Comparison::Part(Some(Box::new(draft)));
        Ok(album)
    }

    fn generate_one(
        &self,
        base: Project,
        revision: (u64, usize),
        env: Environment,
        output: PathBuf,
        seed: u32,
        tx: Sender<Progress>,
    ) -> Result<(PathBuf, Draft)> {
        let step = |msg: &str| {
            let _ = tx.send(Progress::Step(msg.into()));
        };
        base.validate()?;
        ensure!(!base.mute_all_channels, "전체 음소거를 해제하세요.");
        let span = self.span();
        let export = comparison_export(&base, self.engine == Engine::Lego || span.is_some());
        let range = span.unwrap_or([0., base.end()]);
        ensure!(
            range[0] >= 0. && range[0] < range[1] && range[1] <= base.end(),
            "작곡할 구간을 확인하세요."
        );
        ensure!(
            self.mode != Mode::Rewrite || (span.is_some() && self.rewrite.target.is_some()),
            "구간과 채널을 선택하세요."
        );
        let voices = self.voices();
        let (mut score, ids) = self.prepare(&base, &env, range)?;
        let clock = amm_runtime::SongTime::new(&base, crate::audio_export::RATE);
        let seconds = span.map(|r| r.map(|b| clock.seconds(b)));
        let work = tempfile::tempdir()?;
        let path = work.path();
        match self.engine {
            Engine::Lego => {
                ensure!(
                    clock.seconds(base.playback_end()) <= 600.,
                    "Lego는 최대 10분의 연주를 지원합니다."
                );
                fs::write(
                    path.join("ace_lego.py"),
                    include_str!("../../tools/ace_lego.py"),
                )?;
                fs::write(
                    path.join("ace_transcribe.py"),
                    include_str!("../../tools/ace_transcribe.py"),
                )?;
            }
            #[cfg(feature = "ace-flash")]
            Engine::Flash => {
                fs::write(
                    path.join("ace_arrange.py"),
                    include_str!("../../tools/ace_arrange.py"),
                )?;
                fs::write(
                    path.join("ace_part.py"),
                    include_str!("../../tools/ace_part.py"),
                )?;
                step("로컬 모델 연결 중");
                env.connect()?;
                let _ = tx.send(Progress::Connected);
            }
        }
        let mut changes = Vec::new();
        let mut requests = Vec::new();
        let mut sources = Vec::new();
        let mut solos = Vec::new();
        for (i, (&id, voice)) in ids.iter().zip(voices).enumerate() {
            let _ = tx.send(Progress::Step(format!(
                "{} · {} / {} · {} 작곡 중",
                if self.engine == Engine::Lego {
                    "Lego"
                } else {
                    "Flash"
                },
                i + 1,
                ids.len(),
                score.tracks[id].name
            )));
            let folder = path.join(format!("voice-{}", i + 1));
            fs::create_dir(&folder)?;
            let instrument = &score.patches[score.tracks[id].patch].name;
            let prompt = format!("{} {}", self.prompt.trim(), voice.direction.trim());
            let seed = seed.wrapping_add(i as u32);
            let config = folder.join("input.json");
            // Each new voice hears the preceding voices. During a rewrite the
            // original line is also a guide for pitch, rhythm and phrasing.
            match self.engine {
                Engine::Lego => {
                    let lego = env
                        .lego
                        .as_ref()
                        .context("ACE-Step 1.5 Base 설치를 확인하세요.")?;
                    let reference = folder.join("before.flac");
                    export.write(
                        if i == 0 { base.clone() } else { score.clone() },
                        &reference,
                    )?;
                    let input = json!({"engine":"acestep-v15-base","task":"lego",
                    "family":FAMILIES[voice.family].0,"instrument":instrument,
                    "prompt":prompt.trim(),"seed":seed,"bpm":base.bpm,"timeline":timeline(&base),
                    "seconds":seconds, "register":voice.adjust_octave.then_some(voice.register)});
                    fs::write(&config, serde_json::to_vec(&input)?)?;
                    local::run(
                        lego.command()?
                            .arg(path.join("ace_lego.py"))
                            .arg(&lego.root)
                            .arg(reference)
                            .arg(folder.join("lego.flac"))
                            .arg(config),
                    )?;
                }
                #[cfg(feature = "ace-flash")]
                Engine::Flash => {
                    let notes = pitched(&score);
                    ensure!(!notes.is_empty(), "재생 가능한 선율이나 화음이 필요합니다.");
                    let input = json!({"notes":notes,"bpm":base.bpm,"instrument":instrument,
                    "prompt":prompt.trim(),"seed":seed,"register":voice.register,
                    "sparse":voice.sparse,"range":span});
                    fs::write(&config, serde_json::to_vec(&input)?)?;
                    local::run(env.script(&path.join("ace_part.py"))?.arg(&folder))?;
                }
            }
            let generated: ResultPart =
                serde_json::from_slice(&fs::read(folder.join("result.json"))?)?;
            #[cfg(feature = "ace-flash")]
            if self.engine == Engine::Flash
                && let Some(id) = generated.session
            {
                let _ = tx.send(Progress::Library(id));
            }
            let notes = edit_track(
                &mut score.tracks[id],
                generated.notes,
                self.mode,
                range,
                base.end(),
            )?;
            changes.push((id, notes.len()));
            solos.push((id, notes));
            score.validate()?;
            requests.push(match self.engine {
                Engine::Lego => generated.options,
                #[cfg(feature = "ace-flash")]
                Engine::Flash => {
                    let mut options = generated.options;
                    options["sparse"] = json!(voice.sparse);
                    options["register"] = json!(voice.register);
                    options
                }
            });
            sources.push(folder.join(if self.engine == Engine::Lego {
                "lego.flac"
            } else {
                "part.abc"
            }));
        }
        step("기존 곡과 편곡본, 새 음표 렌더링 중");
        fs::create_dir_all(&output)?;
        let dir = output.join(
            chrono::Local::now()
                .format("Part-%Y%m%d-%H%M%S-%3f")
                .to_string(),
        );
        fs::create_dir(&dir)?;
        let _ = tx.send(Progress::Directory(dir.clone()));
        for (i, source) in sources.iter().enumerate() {
            let name = if sources.len() == 1 {
                dir.join(source.file_name().unwrap())
            } else {
                dir.join(format!(
                    "{}-{}",
                    i + 1,
                    source.file_name().unwrap().to_string_lossy()
                ))
            };
            fs::copy(source, name)?;
        }
        let request = if self.mode == Mode::Add {
            requests.remove(0)
        } else {
            json!({"mode":self.mode,"range":span,"seconds":seconds,"tracks":ids,"parts":requests})
        };
        fs::write(
            dir.join("request.json"),
            serde_json::to_vec_pretty(&request)?,
        )?;
        let file = dir.join("added.amm");
        let mut standalone = score.clone();
        standalone.linked_banks.clear();
        standalone.save(&file)?;
        if voices
            .iter()
            .any(|v| v.target.is_none() && matches!(v.instrument, Some(Instrument::Bank(..))))
        {
            credits(&file, env.bank.as_deref().context("AMI를 선택하세요.")?)?;
        }
        let added = Project::open(&file)?;
        let mut solo = added.clone();
        for (i, t) in solo.tracks.iter_mut().enumerate() {
            t.mute = !ids.contains(&i);
            t.solo = !t.mute;
        }
        for (id, notes) in solos {
            solo.tracks[id].notes = notes;
        }
        if self.engine == Engine::Lego {
            fs::copy(path.join("voice-1/before.flac"), dir.join("before.flac"))?;
        } else {
            export.write(base.clone(), &dir.join("before.flac"))?;
        }
        export.write(added, &dir.join("added.flac"))?;
        export.write(solo, &dir.join("part.flac"))?;
        Ok((
            dir,
            Draft {
                revision,
                base,
                score,
                changes,
                mode: self.mode,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "ace-flash"))]
    #[test]
    fn lego_is_the_only_generator_without_flash() -> Result<()> {
        let env = Environment::detect(None, None)?;
        assert!(env.cli.is_none() && !env.running);
        let form = Form::default();
        assert!(form.engine == Engine::Lego && !form.auto && !form.reuse);
        Ok(())
    }

    #[test]
    #[ignore = "Requires local ACE-Step Base, AMIGO_LEGO_HOME and AMIGO_LEGO_TEST_AMM"]
    fn local_lego_adds_an_audible_part_without_flash() -> Result<()> {
        let input = std::env::var("AMIGO_LEGO_TEST_AMM")?;
        let base = Project::open(Path::new(&input))?;
        let voice = Voice {
            instrument: Some(Instrument::Current(
                base.tracks
                    .first()
                    .context("test AMM needs a melody track")?
                    .patch,
            )),
            family: 1,
            ..Voice::default()
        };
        let n = base.tracks.len();
        let form = Form {
            engine: Engine::Lego,
            single: voice,
            prompt: "A lyrical solo flute countermelody with gentle phrasing".into(),
            ..Form::default()
        };
        let env = Environment {
            lego: Some(
                local::Lego::at(std::env::var("AMIGO_LEGO_HOME")?.into())
                    .context("missing Lego runtime")?,
            ),
            ..Environment::default()
        };
        let output = tempfile::tempdir()?;
        let (tx, rx) = std::sync::mpsc::channel();
        let album = form.generate(base, (0, 0), env, output.path().into(), 2026, tx)?;
        assert!(
            rx.try_iter()
                .all(|event| matches!(event, Progress::Step(_) | Progress::Directory(_)))
        );
        let edited = Project::open(&album.dir.join("added.amm"))?;
        assert_eq!(edited.tracks.len(), n + 1);
        assert!(!edited.tracks[n].notes.is_empty());
        assert_eq!(album.tracks.len(), 4);
        // The original, ensemble, AMM solo, and model stem must all contain audio.
        for track in &album.tracks {
            assert!(track.pcm.iter().any(|x| x.abs() > 1e-5));
        }
        eprintln!(
            "Lego generated {} notes in channel {}",
            edited.tracks[n].notes.len(),
            n + 1
        );
        Ok(())
    }

    fn note(at: f64, len: f64, key: u8) -> Note {
        Note {
            at,
            len,
            key,
            strength: 0.7,
            patch: None,
            pitch_curve: None,
            articulation: None,
        }
    }

    #[test]
    fn rewriting_respects_boundary_notes_and_exclusive_end() {
        let mut old = vec![
            note(1., 2., 60),
            note(3., 1., 62),
            note(4., 1., 64),
            note(5., 2., 65),
            note(6., 1., 67),
        ];
        let range = [2., 6.];
        clear_region(&mut old, range);
        assert_eq!(old, [note(1., 2., 60), note(5., 2., 65), note(6., 1., 67)]);
        let generated = vec![note(0., 1., 69), note(2., 2., 70), note(4., 4., 71)];
        assert_eq!(
            fit_notes(generated, &old, range),
            [note(3., 1., 70), note(4., 1., 71)]
        );
        assert_eq!(
            fit_notes(vec![note(1., 6., 60)], &[], range),
            [note(2., 4., 60)]
        );
    }

    #[test]
    fn completion_only_uses_gaps_even_in_polyphony() {
        let old = vec![note(2., 2., 62), note(0., 1., 60), note(0., 1.5, 64)];
        let generated = vec![note(1., 2., 69), note(3., 2., 70), note(5., 1., 71)];
        assert_eq!(
            fit_notes(generated, &old, [0., 5.]),
            [note(1.5, 0.5, 69), note(4., 1., 70)]
        );
    }

    #[test]
    fn duplicate_targets_fail_before_generation() {
        let form = Form {
            mode: Mode::Complete,
            group: vec![
                Voice {
                    target: Some(0),
                    ..Voice::default()
                };
                2
            ],
            ..Form::default()
        };
        let p = Project::studio();
        assert!(form.prepare(&p, &Environment::default(), [0., 4.]).is_err());
    }

    #[test]
    fn rewrite_can_be_undone_and_preserves_track_settings() -> Result<()> {
        let mut p = Project::studio();
        p.tracks[0].notes = vec![note(0., 1., 60), note(1., 1., 62), note(2., 1., 64)];
        let mut h = History::new(&p);
        let before = p.clone();
        let mut score = p.clone();
        edit_track(
            &mut score.tracks[0],
            vec![note(0., 3., 71)],
            Mode::Rewrite,
            [1., 2.],
            4.,
        )?;
        let mut expected = p.tracks.clone();
        expected[0].notes[1].key = 71;
        let d = Draft {
            revision: (1, 0),
            mode: Mode::Rewrite,
            base: p.clone(),
            score,
            changes: vec![(0, 1)],
        };
        d.apply(&mut p, &mut h, 1)?;
        assert_eq!(p.tracks, expected);
        assert_eq!(h.restore(0)?.tracks, before.tracks);
        assert_eq!(h.restore(1)?.tracks, expected);
        Ok(())
    }

    #[test]
    fn one_history_node_for_existing_and_new_channel() -> Result<()> {
        let mut p = Project::studio();
        let mut h = History::new(&p);
        let before = p.clone();
        let mut d = draft(&p);
        d.mode = Mode::Complete;
        d.score.tracks[0].notes.push(note(0., 1., 70));
        d.changes.push((0, 1));
        let after = d.score.clone();
        d.apply(&mut p, &mut h, 1)?;
        assert_eq!(p.tracks, after.tracks);
        assert_eq!(h.node_id(), 1);
        assert_eq!(h.restore(0)?.tracks, before.tracks);
        assert_eq!(h.restore(1)?.tracks, after.tracks);
        Ok(())
    }

    #[test]
    fn changed_target_rejects_entire_draft() {
        let mut p = Project::studio();
        let mut h = History::new(&p);
        let d = draft(&p);
        p.tracks[0].notes.push(note(1., 1., 67));
        let current = p.clone();
        assert!(d.apply(&mut p, &mut h, 1).is_err());
        assert_eq!(p.tracks, current.tracks);
        assert_eq!(p.patches.len(), current.patches.len());
        assert_eq!(h.node_id(), 0);
    }

    fn draft(p: &Project) -> Draft {
        let mut score = p.clone();
        let patch = score.add("Bell", 24000, vec![25; 512], 72, Family::Keys);
        let id = score.track("Reply", patch);
        score.tracks[id].notes.push(Note {
            key: 72,
            at: 1.,
            len: 0.5,
            strength: 0.8,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
        Draft {
            revision: (1, 0),
            mode: Mode::Add,
            base: p.clone(),
            changes: vec![(id, 1)],
            score,
        }
    }

    #[test]
    fn lego_timeline_follows_initial_and_repeated_tempo_changes() {
        let mut p = Project::studio();
        p.tracks.clear();
        p.song_info.initial_controls = vec![Action::Tempo(120.)];
        p.controls = [90., 60.]
            .map(|bpm| crate::project::Control {
                beat: 2.,
                action: Action::Tempo(bpm),
            })
            .into();
        assert_eq!(timeline(&p), [(0., 0.), (1., 2.), (3., 4.)]);
    }

    #[test]
    fn new_channel_is_a_reversible_ai_branch_with_its_assets() -> Result<()> {
        let mut p = Project::studio();
        let mut h = History::new(&p);
        let before = p.clone();
        draft(&p).apply(&mut p, &mut h, 1)?;
        p.validate()?;
        assert_eq!(h.recent()[0]["ai"], true);
        assert_eq!(p.tracks[..before.tracks.len()], before.tracks);
        let parent = h.restore(0)?;
        assert_eq!(parent.tracks, before.tracks);
        assert_eq!(parent.patches.len(), before.patches.len());
        let restored = h.restore(1)?;
        restored.validate()?;
        assert_eq!(restored.tracks, p.tracks);
        assert_eq!(restored.samples.len(), p.samples.len());
        Ok(())
    }

    #[test]
    fn reject_changed_score_and_other_document_at_same_node() {
        let mut p = Project::studio();
        let mut h = History::new(&p);
        let count = p.tracks.len();
        assert!(draft(&p).apply(&mut p, &mut h, 2).is_err());
        let pending = draft(&p);
        p.tracks[0].volume = 67;
        h.mark("volume", Some(0));
        assert!(!pending.valid(1, &h));
        h.finish(&p);
        assert!(pending.apply(&mut p, &mut h, 1).is_err());
        assert_eq!(p.tracks.len(), count);
    }
}
