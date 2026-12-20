//! 외부 악기를 참조하는 곡. 상대 경로는 탐색에 쓰고 실제 악기 일치는 해시로 판정한다.
use crate::{
    archive,
    bank::Bank,
    project::{Control, Project, Sample, SongInfo, Track},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{Read, Seek},
    path::{Path, PathBuf},
    sync::Arc,
};

const MANIFEST: &str = "performance.json";
#[derive(Clone, Serialize, Deserialize)]
pub struct InstrumentRef {
    pub bank: String,
    pub name: String,
    pub hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard_q_octave: Option<u8>,
}
#[derive(Serialize, Deserialize)]
pub struct Performance {
    #[serde(deserialize_with = "archive::read_version")]
    version: u32,
    instruments: Vec<InstrumentRef>,
    title: String,
    #[serde(default)]
    song_info: Option<SongInfo>,
    // 기존 공개 편곡의 제작자 표기를 읽되 원본 모듈 데이터는 연결형 파일에 넣지 않는다.
    #[serde(default, skip_serializing)]
    details: serde_json::Value,
    bpm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tracker_end: Option<f64>,
    mute_all_channels: bool,
    tracks: Vec<Track>,
    controls: Vec<Control>,
}

fn sample_digest(sample: &Sample) -> [u8; 32] {
    // 매핑 시 이미 계산한 해시를 재사용한다. I16은 반올림이 필요할 수 있으며,
    // 빅엔디언 기기에서는 매핑한 바이트의 순서가 파일 규격과 다르다.
    #[cfg(target_endian = "little")]
    if sample.format == crate::project::PcmFormat::F32
        && let crate::pcm::Pcm::Mapped(map) = sample.pcm.as_ref()
    {
        return map.digest;
    }
    let mut h = Sha256::new();
    let mut normalized = Vec::new();
    for chunk in sample.pcm.chunks(16384) {
        if sample.format == crate::project::PcmFormat::I16 {
            normalized.clear();
            normalized.extend(chunk.iter().flat_map(|value| {
                let pcm = ((value * 32768.).round() as i16) as f32 / 32768.;
                pcm.to_le_bytes()
            }));
            h.update(&normalized);
            continue;
        }
        #[cfg(target_endian = "little")]
        h.update(bytemuck::cast_slice::<f32, u8>(chunk));
        #[cfg(target_endian = "big")]
        for value in chunk {
            h.update(value.to_le_bytes());
        }
    }
    h.finalize().into()
}

fn fingerprint(
    p: &Project,
    id: usize,
    samples: &mut HashMap<(usize, bool), [u8; 32]>,
) -> Result<String> {
    let mut graph = Bank::collect(p, &[id])?;
    let mut h = Sha256::new();
    h.update(b"amigo-instrument-v1\0");
    for patch in &mut graph.patches {
        patch.name.clear();
        patch.keyboard_q_octave = None;
        patch.auxiliary = false;
    }
    let description = serde_json::to_vec(&graph.patches)?;
    h.update((description.len() as u64).to_le_bytes());
    h.update(description);
    for s in &graph.samples {
        let pcm = samples
            .entry((
                Arc::as_ptr(&s.pcm) as usize,
                s.format == crate::project::PcmFormat::I16,
            ))
            .or_insert_with(|| sample_digest(s));
        h.update(s.rate.to_le_bytes());
        h.update(s.channels.to_le_bytes());
        h.update(*pcm);
    }
    Ok(format!("{:x}", h.finalize()))
}

pub struct Library {
    project: Project,
    entries: Vec<(String, usize)>,
    lookup: HashMap<String, usize>,
    overrides: BTreeMap<usize, String>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            project: Project::empty(),
            entries: vec![],
            lookup: HashMap::new(),
            overrides: BTreeMap::new(),
        }
    }
}
impl Library {
    pub fn add(&mut self, bank: Bank) -> Result<()> {
        self.add_checked(bank, &[])
    }
    fn add_checked(&mut self, bank: Bank, expected: &[&InstrumentRef]) -> Result<()> {
        let mut staged = Project::empty();
        let (_, count) = bank.append(&mut staged)?;
        let mut samples = HashMap::new();
        let hashes = (0..count)
            .map(|id| fingerprint(&staged, id, &mut samples))
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            expected.iter().all(|r| hashes.contains(&r.hash)),
            "필요한 악기 해시가 없는 AMI"
        );
        let base = self.project.patches.len();
        Bank::collect(&staged, &(0..count).collect::<Vec<_>>())?.append(&mut self.project)?;
        for (id, hash) in hashes.into_iter().enumerate() {
            self.lookup.entry(hash.clone()).or_insert(base + id);
            self.entries.push((hash, base + id));
        }
        Ok(())
    }
    pub fn instruments(&self) -> impl ExactSizeIterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(hash, id)| (hash.as_str(), self.project.patches[*id].name.as_str()))
    }
    pub fn assign(&mut self, channel: usize, hash: Option<&str>) -> Result<()> {
        if let Some(hash) = hash {
            ensure!(self.lookup.contains_key(hash), "로드되지 않은 악기 해시");
            self.overrides.insert(channel, hash.to_owned());
        } else {
            self.overrides.remove(&channel);
        }
        Ok(())
    }
    fn resolve(&self, mut song: Performance) -> Result<Project> {
        let mut ids = Vec::new();
        let mut slots = HashMap::new();
        let mut layouts = HashMap::new();
        let mut tracks = song.tracks;
        let mut map = |slot: &mut usize, replace: Option<&String>| -> Result<()> {
            let reference = song
                .instruments
                .get(*slot)
                .context("잘못된 AMM 악기 슬롯")?;
            let id = *self
                .lookup
                .get(replace.unwrap_or(&reference.hash))
                .with_context(|| {
                    format!(
                        "AMI 연결 필요 · {} · {} ({})",
                        reference.bank, reference.name, reference.hash
                    )
                })?;
            let base = *slots.entry(id).or_insert_with(|| {
                ids.push(id);
                ids.len() - 1
            });
            let octave = if replace.is_some() {
                None
            } else {
                reference.keyboard_q_octave
            };
            let next = layouts.len();
            let octave = octave.or(self.project.patches[id].keyboard_q_octave);
            *slot = *layouts.entry((base, octave)).or_insert(next);
            Ok(())
        };
        for (channel, t) in tracks.iter_mut().enumerate() {
            let replace = self.overrides.get(&channel);
            map(&mut t.patch, replace)?;
            for note in &mut t.notes {
                if let Some(slot) = &mut note.patch {
                    map(slot, replace)?;
                }
            }
        }
        if let Some(info) = &mut song.song_info {
            for slot in info.input_patches() {
                map(slot, None)?;
            }
        }
        let mut p = Project::empty();
        Bank::collect(&self.project, &ids)?.append(&mut p)?;
        // One bank sound can appear in multiple slots with different keyboard layouts.
        let mut resolved = vec![0; layouts.len()];
        let mut used = vec![false; ids.len()];
        let mut layouts: Vec<_> = layouts.into_iter().collect();
        layouts.sort_by_key(|(_, index)| *index);
        for ((base, octave), index) in layouts {
            let id = if used[base] {
                p.patches.push(p.patches[base].clone());
                p.patches.len() - 1
            } else {
                used[base] = true;
                base
            };
            p.patches[id].keyboard_q_octave = octave;
            resolved[index] = id;
        }
        for track in &mut tracks {
            track.patch = resolved[track.patch];
            for slot in track
                .notes
                .iter_mut()
                .filter_map(|note| note.patch.as_mut())
            {
                *slot = resolved[*slot];
            }
        }
        p.title = song.title;
        p.song_info = song.song_info.unwrap_or_else(|| {
            let field = |key: &str| {
                song.details
                    .get(key)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned()
            };
            SongInfo {
                composer: field("composer"),
                description: field("description"),
                lyrics: field("lyrics"),
                ..Default::default()
            }
        });
        for slot in p.song_info.input_patches() {
            *slot = resolved[*slot];
        }
        p.bpm = song.bpm;
        p.tracker_end = song.tracker_end;
        p.mute_all_channels = song.mute_all_channels;
        p.tracks = tracks;
        p.controls = song.controls;
        p.validate()?;
        Ok(p)
    }
    pub fn read(&self, reader: impl Read + Seek) -> Result<Project> {
        let mut zip = zip::ZipArchive::new(reader)?;
        match manifest(&mut zip)? {
            Some(song) => self.resolve(song),
            None => archive::read_project(&mut zip),
        }
    }
}

// 목록 미리보기와 실제 재생이 같은 악보를 선택하도록 입구에서 형식을 확정한다.
fn song_key(zip: &zip::ZipArchive<impl Read + Seek>) -> Result<&'static str> {
    match (
        zip.index_for_name("song.json"),
        zip.index_for_name(MANIFEST),
    ) {
        (Some(_), None) => Ok("song.json"),
        (None, Some(_)) => Ok(MANIFEST),
        (Some(_), Some(_)) => anyhow::bail!("내장형과 연결형 악보가 동시에 있습니다"),
        _ => anyhow::bail!("AMM 악보가 없습니다"),
    }
}
fn manifest(zip: &mut zip::ZipArchive<impl Read + Seek>) -> Result<Option<Performance>> {
    if song_key(zip)? != MANIFEST {
        return Ok(None);
    }
    let song: Performance = archive::read_manifest(zip, MANIFEST)?;
    ensure!(
        song.version == archive::FORMAT_VERSION && !song.instruments.is_empty(),
        "지원하지 않는 외부 악기 AMM"
    );
    for r in &song.instruments {
        ensure!(
            r.keyboard_q_octave.is_none_or(|o| (2..=8).contains(&o))
                && !r.bank.is_empty()
                && !r.bank.starts_with('/')
                && !r.bank.contains(['\\', ':', '\0'])
                && r.hash.len() == 64
                && r.hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "잘못된 AMI 참조"
        );
    }
    Ok(Some(song))
}
/// 재생 목록용 정보만 읽는다. 크기가 큰 PCM과 외부 악기 모음은 열지 않는다.
pub fn score_summary(reader: impl Read + Seek, rate: u32) -> Result<(String, f64)> {
    #[derive(Deserialize)]
    struct Score {
        #[serde(deserialize_with = "archive::read_version")]
        version: u32,
        title: String,
        bpm: f64,
        tracker_end: Option<f64>,
        #[serde(default)]
        song_info: Option<SongInfo>,
        tracks: Vec<Track>,
        controls: Vec<Control>,
    }
    let mut zip = zip::ZipArchive::new(reader)?;
    let key = song_key(&zip)?;
    let score: Score = archive::read_manifest(&mut zip, key)?;
    ensure!(
        score.version == archive::FORMAT_VERSION,
        "지원하지 않는 파일 버전"
    );
    let project = Project {
        title: score.title,
        bpm: score.bpm,
        tracker_end: score.tracker_end,
        tracks: score.tracks,
        controls: score.controls,
        song_info: score.song_info.unwrap_or_default(),
        ..Project::empty()
    };
    let seconds = crate::SongTime::new(&project, rate).remaining(0., project.playback_end());
    Ok((project.title, seconds))
}
pub fn requirements(reader: impl Read + Seek) -> Result<Vec<InstrumentRef>> {
    Ok(manifest(&mut zip::ZipArchive::new(reader)?)?
        .map(|s| s.instruments)
        .unwrap_or_default())
}
pub fn open_path(
    path: &Path,
    mut locate: impl FnMut(&str, &[String]) -> Result<Option<PathBuf>>,
) -> Result<Project> {
    let mut zip = zip::ZipArchive::new(File::open(path)?)?;
    let Some(song) = manifest(&mut zip)? else {
        return archive::read_project(&mut zip);
    };
    resolve_sources(song, |hint, names, retry| {
        let candidate = if retry {
            locate(hint, names)?.with_context(|| {
                format!("AMI 파일을 연결해 주세요 · {hint}\n{}", names.join(", "))
            })?
        } else {
            path.parent().unwrap_or(Path::new(".")).join(hint)
        };
        Ok(bank_candidate(Bank::open(&candidate))?.map(|bank| (bank, Some(candidate))))
    })
}

/// 다시 연결할 수 있는 경로 오류와 앱 업데이트가 필요한 형식 오류를 구분한다.
pub fn bank_candidate(result: Result<Bank>) -> Result<Option<Bank>> {
    match result {
        Ok(bank) => Ok(Some(bank)),
        Err(e) if e.is::<archive::NewerFormat>() => Err(e),
        Err(_) => Ok(None),
    }
}

pub fn read_with_banks(
    reader: impl Read + Seek,
    mut load: impl FnMut(&str, &[String], bool) -> Result<Option<Bank>>,
) -> Result<Project> {
    let song = manifest(&mut zip::ZipArchive::new(reader)?)?.context("외부 악기 AMM이 아닙니다")?;
    resolve_sources(song, |hint, names, retry| {
        Ok(load(hint, names, retry)?.map(|bank| (bank, None)))
    })
}

fn resolve_sources(
    song: Performance,
    mut load: impl FnMut(&str, &[String], bool) -> Result<Option<(Bank, Option<PathBuf>)>>,
) -> Result<Project> {
    let mut groups: BTreeMap<&str, Vec<&InstrumentRef>> = BTreeMap::new();
    for r in &song.instruments {
        groups.entry(&r.bank).or_default().push(r);
    }
    let mut library = Library::default();
    let mut sources = vec![];
    for (hint, refs) in groups {
        let names: Vec<_> = refs.iter().map(|r| r.name.clone()).collect();
        let mut retry = false;
        loop {
            if let Some((bank, path)) = load(hint, &names, retry)?
                && library.add_checked(bank, &refs).is_ok()
            {
                if let Some(path) = path {
                    sources.push(path.canonicalize()?);
                }
                break;
            }
            retry = true;
        }
    }
    let mut project = library.resolve(song)?;
    project.linked_banks = sources;
    Ok(project)
}
fn relative(from: &Path, to: &Path) -> Result<String> {
    let a: Vec<_> = from.components().collect();
    let b: Vec<_> = to.components().collect();
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    ensure!(same > 0, "AMI를 AMM과 같은 드라이브에 두세요");
    let mut parts = vec![".."; a.len() - same];
    for part in &b[same..] {
        parts.push(
            part.as_os_str()
                .to_str()
                .context("AMI 경로가 UTF-8이 아닙니다")?,
        )
    }
    let hint = parts.join("/");
    ensure!(!hint.contains(['\\', ':']), "이식할 수 없는 AMI 경로");
    Ok(hint)
}
pub fn save(p: &Project, path: &Path, banks: &[PathBuf]) -> Result<()> {
    p.validate()?;
    let parent = path
        .parent()
        .filter(|v| !v.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let mut locations = HashMap::new();
    for bank in banks {
        let bank = bank.canonicalize()?;
        ensure!(
            Some(&bank) != path.canonicalize().ok().as_ref(),
            "AMI를 AMM으로 덮어쓸 수 없습니다"
        );
        let hint = relative(&parent, &bank)?;
        let mut lib = Library::default();
        lib.add(Bank::open(&bank)?)?;
        for (hash, _) in lib.entries {
            locations.entry(hash).or_insert_with(|| hint.clone());
        }
    }
    let mut instruments = vec![];
    let mut slots = HashMap::new();
    let mut cache = HashMap::new();
    let mut tracks = p.tracks.clone();
    let mut info = p.song_info.clone();
    for slot in tracks
        .iter_mut()
        .flat_map(|t| {
            std::iter::once(&mut t.patch).chain(t.notes.iter_mut().filter_map(|n| n.patch.as_mut()))
        })
        .chain(info.input_patches())
    {
        if let Some(id) = slots.get(slot) {
            *slot = *id;
            continue;
        }
        let name = p.patches[*slot].name.clone();
        let hash = fingerprint(p, *slot, &mut cache)?;
        let bank = locations
            .get(&hash)
            .with_context(|| {
                format!("'{name}'을 포함하는 AMI를 선택하거나 편집한 악기를 먼저 내보내세요")
            })?
            .clone();
        let keyboard_q_octave = p.patches[*slot].keyboard_q_octave;
        slots.insert(*slot, instruments.len());
        *slot = instruments.len();
        instruments.push(InstrumentRef {
            name,
            hash,
            bank,
            keyboard_q_octave,
        });
    }
    let song = Performance {
        version: archive::FORMAT_VERSION,
        instruments,
        title: p.title.clone(),
        song_info: Some(info),
        details: serde_json::Value::Null,
        bpm: p.bpm,
        tracker_end: p.tracker_end,
        mute_all_channels: p.mute_all_channels,
        tracks,
        controls: p.controls.clone(),
    };
    archive::save(path, MANIFEST, &song, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Player,
        project::{Family, Note},
        spatial::Layout,
    };
    use std::fs;

    #[test]
    fn both_song_manifests_are_rejected_before_decoding() -> Result<()> {
        use std::io::Cursor;
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in ["song.json", MANIFEST] {
            writer.start_file(name, zip::write::SimpleFileOptions::default())?;
        }
        let file = writer.finish()?.into_inner();
        let error = score_summary(Cursor::new(&file), 48000).unwrap_err();
        assert!(error.to_string().contains("동시에"));
        assert_eq!(
            requirements(Cursor::new(&file)).err().unwrap().to_string(),
            error.to_string()
        );
        assert_eq!(
            Library::default()
                .read(Cursor::new(&file))
                .err()
                .unwrap()
                .to_string(),
            error.to_string()
        );
        Ok(())
    }

    #[test]
    fn newer_formats_survive_schema_changes_and_must_not_prompt_for_relink() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let bank = dir.path().join("test.ami");
        let song = dir.path().join("test.amm");
        let p = music();
        Bank::collect(&p, &[0, 1])?.save(&bank)?;
        save(&p, &song, std::slice::from_ref(&bank))?;
        let newer = serde_json::json!({"samples":"changed","tracks":{}, "version":2});
        archive::save_encoded(&bank, "instruments.json", &newer, &[], |_, _| Ok(None))?;
        let err = open_path(&song, |_, _| panic!("unexpected relink"))
            .err()
            .unwrap();
        assert_eq!(
            err.downcast_ref::<archive::NewerFormat>().unwrap().format,
            "AMI"
        );
        for name in [MANIFEST, "song.json"] {
            archive::save_encoded(&song, name, &newer, &[], |_, _| Ok(None))?;
            for err in [
                score_summary(File::open(&song)?, 48000).unwrap_err(),
                Project::open(&song).err().unwrap(),
            ] {
                let info = err.downcast_ref::<archive::NewerFormat>().unwrap();
                assert_eq!((info.format, info.version, info.supported), ("AMM", 2, 1));
            }
            for invalid in [
                serde_json::json!([2]),
                serde_json::json!({"version":"2"}),
                serde_json::json!({"version":1}),
                serde_json::json!({"nested":{"version":2}}),
            ] {
                archive::save_encoded(&song, name, &invalid, &[], |_, _| Ok(None))?;
                assert!(
                    !Project::open(&song)
                        .err()
                        .unwrap()
                        .is::<archive::NewerFormat>()
                );
            }
        }
        Ok(())
    }

    fn music() -> Project {
        let mut p = Project::empty();
        p.add("Strings", 44100, vec![4100; 8192], 60, Family::Strings);
        p.add("Flute", 32000, vec![-4800; 4096], 64, Family::Wind);
        p.patches[0].keymap.insert(72, 1);
        p.track("Orchestra", 0);
        for (at, patch) in [(0., None), (0.125, Some(1))] {
            p.tracks[0].notes.push(Note {
                pitch_curve: None,
                articulation: None,
                at,
                patch,
                key: 60,
                strength: 0.8,
                len: 0.1,
            });
        }
        p
    }
    fn audio(p: Project) -> Vec<f32> {
        let mut play = Player::from_project(p, 48000, Layout::Stereo).unwrap();
        play.play();
        let mut out = vec![0.; 16000];
        play.render(&mut out);
        out
    }

    #[test]
    fn duplicate_pcm_preserves_independent_patches_audio_and_links() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let bank_path = dir.path().join("pair.ami");
        let embedded = dir.path().join("pair.amm");
        let linked = dir.path().join("linked.amm");
        let mut p = music();
        // 서로 다른 할당에서 시작해야 포인터 비교만 하는 회귀를 잡을 수 있다.
        for (i, s) in p.samples.iter_mut().enumerate() {
            *s = Sample::from_i16(
                44100,
                (0..8192)
                    .map(|n| ((n * 137) % 20000 - 10000) as i16)
                    .collect(),
            );
            s.source = format!("take {i}");
        }
        p.patches[1].points = [25, 120, 256, 4096];
        p.patches[1].mode = crate::project::PlayMode::Loop;
        let expected = audio(p.clone());
        assert!(expected[8000..].iter().any(|&x| x.abs() > 1e-4));
        let bank = Bank::collect(&p, &[0, 1])?;
        bank.save(&bank_path)?;
        p.save(&embedded)?;
        for path in [&bank_path, &embedded] {
            let mut zip = zip::ZipArchive::new(File::open(path)?)?;
            zip.by_name("samples/0.flac")?;
            assert!(zip.by_name("samples/1.flac").is_err());
        }
        let mut catalog = crate::bank::BankCatalog::open(&bank_path)?;
        let selected = catalog.read_selected(&[false, true])?;
        assert_eq!(selected.samples.len(), 1);
        assert_eq!(selected.samples[0].source, "take 1");
        assert_eq!(selected.patches[0].points, p.patches[1].points);
        let both = catalog.read_selected(&[true, true])?;
        assert!(Arc::ptr_eq(&both.samples[0].pcm, &both.samples[1].pcm));
        save(&p, &linked, &[bank_path])?;
        assert_eq!(audio(Project::open(&linked)?), expected);
        let mut loaded = Project::open(&embedded)?;
        assert!(Arc::ptr_eq(&loaded.samples[0].pcm, &loaded.samples[1].pcm));
        assert_eq!(audio(loaded.clone()), expected);
        loaded.replace_sample(1, Sample::from_i16(44100, vec![0; 64]));
        assert_eq!(
            loaded.samples[loaded.patches[0].sample].pcm,
            p.samples[0].pcm
        );
        Ok(())
    }

    #[test]
    fn moved_start_commands_preserve_audio_order_seek_and_archive() -> Result<()> {
        use crate::project::{Action, MixParameter};
        let mut p = music();
        let mix = |percent| Action::Mix {
            easing: crate::spatial::Easing::Jump,
            tracks: vec![0],
            parameter: MixParameter::Volume,
            percent,
        };
        p.controls = vec![
            Control {
                beat: 0.,
                action: Action::Tempo(80.),
            },
            Control {
                beat: 0.,
                action: mix(35.),
            },
            Control {
                beat: 0.125,
                action: mix(100.),
            },
            Control {
                beat: 0.,
                action: mix(65.),
            },
            Control {
                beat: 0.25,
                action: Action::Jump {
                    target: 0.,
                    times: 1,
                },
            },
        ];
        let old = p.clone();
        p.collect_imported_start();
        p.collect_imported_start();
        assert_eq!(
            p.song_info.initial_controls,
            vec![Action::Tempo(80.), mix(35.), mix(65.)]
        );
        assert!(p.controls.iter().all(|c| c.beat > 0.));
        p.song_info.composer = "두 번째 작곡가".into();
        p.song_info.lyrics = "봄\n가을".into();
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("album.amm");
        p.save(&path)?;
        let reopened = Project::open(&path)?;
        assert_eq!(p.song_info, reopened.song_info);
        for start in [0., 0.06] {
            let render = |p| -> Result<_> {
                let mut player = Player::from_project(p, 48000, Layout::Stereo)?;
                player.seek(start);
                let duration = player.duration_seconds();
                player.play();
                let mut out = vec![0.; 96000];
                player.render(&mut out);
                Ok((duration, out))
            };
            let expected = render(old.clone())?;
            assert!(expected.1.iter().any(|s| s.abs() > 0.001));
            assert_eq!(expected, render(reopened.clone())?);
        }
        Ok(())
    }

    #[test]
    fn external_song_roundtrip_and_relink() -> Result<()> {
        let root = tempfile::tempdir()?;
        let banks = root.path().join("banks");
        let songs = root.path().join("songs");
        fs::create_dir(&banks)?;
        fs::create_dir(&songs)?;
        let bank = banks.join("Concert.ami");
        let song = songs.join("Test.amm");
        let mut p = music();
        p.song_info = SongInfo {
            composer: "김작곡".into(),
            description: "두 악기의 합주".into(),
            lyrics: "첫 줄\n다음 줄".into(),
            initial_controls: vec![crate::project::Action::Tempo(88.)],
            ..Default::default()
        };
        p.details = serde_json::json!({"source_instrument": "do-not-embed"});
        Bank::collect(&p, &[1, 0])?.save(&bank)?;
        p.patches[0].keyboard_q_octave = Some(7);
        save(&p, &song, std::slice::from_ref(&bank))?;
        let zip = zip::ZipArchive::new(File::open(&song)?)?;
        assert_eq!(
            zip.file_names().collect::<Result<Vec<_>, _>>()?,
            vec![MANIFEST]
        );
        let mut zip = zip;
        let metadata: serde_json::Value = archive::read_manifest(&mut zip, MANIFEST)?;
        assert!(metadata.get("details").is_none());
        let refs = requirements(File::open(&song)?)?;
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].bank, "../banks/Concert.ami");
        let expected = audio(p.clone());
        assert!(expected.iter().any(|x| x.abs() > 0.001));
        let reopened = Project::open(&song)?;
        assert_eq!(p.song_info, reopened.song_info);
        assert!(
            reopened
                .patches
                .iter()
                .any(|p| p.keyboard_q_octave == Some(7))
        );
        assert_eq!(audio(reopened), expected);
        let moved = root.path().join("renamed.ami");
        fs::rename(&bank, &moved)?;
        assert!(Project::open(&song).is_err());
        Bank::collect(&p, &[1])?.save(&bank)?;
        let mut asked = false;
        let recovered = open_path(&song, |hint, names| {
            assert_eq!(hint, "../banks/Concert.ami");
            assert_eq!(names, ["Strings", "Flute"]);
            asked = true;
            Ok(Some(moved.clone()))
        })?;
        assert!(asked);
        let copy = root.path().join("copy.amm");
        recovered.save(&copy)?;
        assert_eq!(requirements(File::open(&copy)?)?[0].bank, "renamed.ami");
        assert_eq!(audio(Project::open(&copy)?), expected);
        let bytes = fs::read(&copy)?;
        assert!(save(&p, &copy, &[bank]).is_err());
        assert_eq!(bytes, fs::read(&copy)?);
        Ok(())
    }

    #[test]
    fn external_ir_and_macro_with_automated_insert_render_identically() -> Result<()> {
        use crate::fx::{Insert, InsertPoint, Route};
        let dir = tempfile::tempdir()?;
        let bank = dir.path().join("studio.ami");
        let song = dir.path().join("automation.amm");
        let mut p = music();
        p.patches[0].macro_fx = Some(Default::default());
        let ir = p.add("IR", 48000, vec![16384; 12], 60, Family::Drums);
        let c = &mut p.song_info.console;
        c.impulse = Some(ir);
        c.tracks.push(Route {
            inserts: vec![Insert::Saturation(1.)],
            sends: [0., 0., 0.1],
            curves: vec![vec![InsertPoint {
                beat: 0.25,
                curve: crate::spatial::Easing::EaseIn,
                value: Insert::Saturation(2.),
            }]],
            ..Default::default()
        });
        let expected = audio(p.clone());
        let mut dry = p.clone();
        dry.song_info.console.impulse = None;
        assert_ne!(audio(dry), expected);
        Bank::collect(&p, &[ir, 1, 0])?.save(&bank)?;
        save(&p, &song, &[bank])?;
        let q = Project::open(&song)?;
        assert_eq!(q.patches[q.song_info.console.impulse.unwrap()].name, "IR");
        assert_eq!(q.patches[q.tracks[0].patch].macro_fx, p.patches[0].macro_fx);
        assert_eq!(audio(q), expected);
        Ok(())
    }

    #[test]
    fn linked_input_only_instrument_survives_slot_reordering() -> Result<()> {
        use crate::project::input_zones::{Device, Target, Zone};
        let dir = tempfile::tempdir()?;
        let bank = dir.path().join("strings.ami");
        let song = dir.path().join("zones.amm");
        let mut p = music();
        p.tracks[0].notes.clear();
        p.tracks[0].patch = 1;
        p.song_info.input_zones.push(Zone {
            name: "Q".into(),
            device: Device::default(),
            keys: vec!["Q".into()],
            range: [0, 127],
            midi_channel: None,
            layout: Default::default(),
            layout_locked: true,
            base: 60,
            transpose: 0,
            strength: 1.,
            notes: Default::default(),
            targets: vec![Target::Patch(0)],
        });
        Bank::collect(&p, &[1, 0])?.save(&bank)?;
        save(&p, &song, &[bank])?;
        let reopened = Project::open(&song)?;
        assert!(reopened.song_info.input_zones[0].layout_locked);
        let Target::Patch(index) = reopened.song_info.input_zones[0].targets[0] else {
            panic!()
        };
        assert_eq!(reopened.patches[index].name, "Strings");
        assert_eq!(reopened.patches[reopened.tracks[0].patch].name, "Flute");
        Ok(())
    }

    #[test]
    fn linked_slots_with_the_same_sound_keep_independent_octaves() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let bank = dir.path().join("strings.ami");
        let song = dir.path().join("duet.amm");
        let mut project = music();
        Bank::collect(&project, &[0, 1])?.save(&bank)?;
        let mut upper = project.patches[0].clone();
        upper.keyboard_q_octave = Some(6);
        project.patches[0].keyboard_q_octave = Some(2);
        let index = project.patches.len();
        project.patches.push(upper);
        project.track("Upper", index);
        save(&project, &song, &[bank])?;
        let reopened = Project::open(&song)?;
        let octaves: Vec<_> = reopened
            .tracks
            .iter()
            .map(|track| reopened.patches[track.patch].keyboard_q_octave)
            .collect();
        assert_eq!(octaves, [Some(2), Some(6)]);
        Ok(())
    }

    #[test]
    fn library_matches_renamed_reordered_roots_and_replaces_all_channel_slots() -> Result<()> {
        let d = tempfile::tempdir()?;
        let bank = d.path().join("original.ami");
        let song = d.path().join("s.amm");
        let mut p = music();
        Bank::collect(&p, &[0, 1])?.save(&bank)?;
        save(&p, &song, &[bank])?;
        p.patches[0].name = "Renamed".into();
        let mut lib = Library::default();
        lib.add(Bank::collect(&p, &[1, 0])?)?;
        assert_eq!(audio(lib.read(File::open(&song)?)?), audio(p.clone()));
        let mut other = Library::default();
        p.patches[0].gain = 0.25;
        other.add(Bank::collect(&p, &[0])?)?;
        assert!(other.read(File::open(&song)?).is_err());
        let replacement = other.instruments().next().unwrap().0.to_owned();
        other.assign(0, Some(&replacement))?;
        let resolved = other.read(File::open(&song)?)?;
        assert_eq!(resolved.patches[resolved.tracks[0].patch].gain, 0.25);
        assert_eq!(
            resolved.tracks[0].notes[1].patch,
            Some(resolved.tracks[0].patch)
        );
        assert_ne!(audio(resolved), audio(p));
        other.assign(0, None)?;
        assert!(other.read(File::open(&song)?).is_err());
        Ok(())
    }
}
