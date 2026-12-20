//! 같은 이름의 AMM 옆에 선택적으로 저장하는 악보 편집 기록.
use super::blocks::{Extent, Frame, OnDisk};
use super::*;
use std::io::{Seek, SeekFrom};
use std::sync::Mutex;
use std::{
    fs::File,
    io::{BufReader, BufWriter, ErrorKind, Read, Write},
    path::Path,
};

const MAGIC: &[u8] = b"AMR\x01";

fn check_revision(magic: &[u8; 4]) -> Result<()> {
    if magic.starts_with(b"AMR") {
        amm_runtime::archive::NewerFormat::check("AMR", magic[3].into(), MAGIC[3].into())?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Index {
    extents: Vec<Extent>,
    nodes: Vec<Node>,
    current: usize,
}

const SLOT: usize = 28;
struct Commit {
    generation: u64,
    offset: u64,
    len: u64,
}
fn read_index(file: &mut File) -> Result<(Commit, Index)> {
    let end = file.metadata()?.len();
    file.seek(SeekFrom::Start(4))?;
    let mut slots = [[0u8; SLOT]; 2];
    for slot in &mut slots {
        file.read_exact(slot)?;
    }
    let word = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap());
    let mut commits = slots
        .iter()
        .filter_map(|s| {
            if crc32fast::hash(&s[..24]).to_le_bytes() != s[24..] {
                return None;
            }
            let (generation, offset, len) = (word(&s[..8]), word(&s[8..16]), word(&s[16..24]));
            (generation > 0
                && offset >= 4 + 2 * SLOT as u64
                && len > 0
                && offset.checked_add(len)? <= end)
                .then_some(Commit {
                    generation,
                    offset,
                    len,
                })
        })
        .collect::<Vec<_>>();
    commits.sort_by_key(|c| std::cmp::Reverse(c.generation));
    for c in commits {
        file.seek(SeekFrom::Start(c.offset))?;
        let decoded = (|| -> Result<Index> {
            let r = zstd::stream::read::Decoder::new((&mut *file).take(c.len))?;
            let index: Index = serde_json::from_reader(BufReader::new(r))?;
            ensure!(
                index.extents.iter().all(|e| e.offset >= 4 + 2 * SLOT as u64
                    && e.compressed > 0
                    && e.raw > 0
                    && e.offset
                        .checked_add(e.compressed)
                        .is_some_and(|end| end <= c.offset)),
                "잘못된 AMR 블록 범위"
            );
            Ok(index)
        })();
        if let Ok(index) = decoded {
            return Ok((c, index));
        }
    }
    anyhow::bail!("복원 가능한 AMR 색인이 없습니다")
}

pub(crate) struct RecordFile {
    frames: Vec<Frame>,
    nodes: Vec<Node>,
    current: usize,
}

pub(crate) enum Companion {
    Absent,
    Matched(History),
    Different(History),
}

impl History {
    pub fn record_file(&mut self) -> RecordFile {
        // 순수 음색 편집 노드는 건너뛰되 자식과 선호 redo 경로를 가장 가까운 악보 노드에 연결한다.
        let mut nodes: Vec<Node> = Vec::new();
        let mut mapped = Vec::with_capacity(self.nodes.len());
        let mut catalogs: Vec<&Vec<String>> = Vec::with_capacity(self.nodes.len());
        let mut retained = Vec::new();
        for (id, node) in self.nodes.iter().enumerate() {
            let parent = node.parent.map(|i| mapped[i]);
            let previous = node.parent.map(|i| catalogs[i]);
            let catalog = node.slots.as_deref().or(previous).expect("악기 슬롯");
            let same_catalog =
                previous.is_some_and(|old| std::ptr::eq(old, catalog) || old == catalog);
            catalogs.push(catalog);
            if id != 0 && node.delta.is_none() && same_catalog {
                mapped.push(parent.unwrap());
                continue;
            }
            let mut copy = node.clone();
            copy.assets = None;
            copy.assets_from = 0;
            copy.parent = parent;
            copy.preferred_child = None;
            if same_catalog {
                copy.slots = None;
            }
            mapped.push(nodes.len());
            retained.push(id);
            nodes.push(copy);
        }
        // 삭제된 중간 노드가 있더라도 선택했던 가지의 다음 악보 노드를 복구한다.
        let mut forward = vec![None; self.nodes.len()];
        for id in (0..self.nodes.len()).rev() {
            if let Some(child) = self.nodes[id].preferred_child {
                forward[id] = if mapped[id] != mapped[child] {
                    Some(mapped[child])
                } else {
                    forward[child]
                };
            }
        }
        for (i, id) in retained.into_iter().enumerate() {
            nodes[i].preferred_child = forward[id];
        }
        for child in 1..nodes.len() {
            let parent = nodes[child].parent.unwrap();
            nodes[parent].preferred_child.get_or_insert(child);
        }
        let mut lanes = std::collections::BTreeMap::new();
        for node in &mut nodes {
            let next = lanes.len();
            node.lane = *lanes.entry(node.lane).or_insert(next);
        }
        RecordFile {
            frames: self.blocks.snapshot(),
            nodes,
            current: mapped[self.current],
        }
    }

    pub fn read_companion(path: &Path, p: &Project) -> Result<Companion> {
        if !crate::project::is_project_path(path) {
            return Ok(Companion::Absent);
        }
        let preferred = path.with_extension("amr");
        let file = match File::open(&preferred) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                // 대소문자를 구분하는 파일 시스템에서도 사용자가 고른 .AMR 표기를 찾는다.
                let parent = path
                    .parent()
                    .filter(|dir| !dir.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                let mut found = None;
                for entry in std::fs::read_dir(parent)? {
                    let candidate = entry?.path();
                    if candidate.file_stem() == path.file_stem()
                        && candidate
                            .extension()
                            .is_some_and(|s| s.eq_ignore_ascii_case("amr"))
                    {
                        ensure!(found.is_none(), "같은 이름의 AMR 파일이 여러 개입니다");
                        found = Some(candidate);
                    }
                }
                let Some(candidate) = found else {
                    return Ok(Companion::Absent);
                };
                File::open(candidate)?
            }
            Err(e) => return Err(e.into()),
        };
        let mut file = file;
        let mut magic = [0; 4];
        file.read_exact(&mut magic)?;
        check_revision(&magic)?;
        ensure!(magic == MAGIC, "지원하지 않는 AMR 형식");
        RecordFile::read(file)?.open(p)
    }

    pub fn reconcile(&mut self, p: &Project) {
        // AMM의 슬롯 번호 체계로 돌아온다. 사용자가 열었던 악보와 음원은 그대로 둔다.
        self.rebound = true;
        self.mark("AMM과의 차이 반영", None);
        self.finish(p);
        self.mark_saved();
    }
}

impl RecordFile {
    pub fn save(&self, path: &Path) -> Result<()> {
        // 같은 파일의 이전 프레임은 불변이다. 저장 성공 전까지 이전 색인을 계속 사용할 수 있다.
        let existing = match File::options().read(true).write(true).open(path) {
            Ok(file) => Some(file),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        if let Some(mut file) = existing {
            file.try_lock()
                .context("다른 작업에서 AMR을 사용 중입니다")?;
            let mut magic = [0; 4];
            let has_header = file.read_exact(&mut magic).is_ok();
            if has_header {
                // 읽지 못한 미래 버전의 이력을 현재 세션으로 덮어쓰지 않는다.
                check_revision(&magic)?;
            }
            if has_header && magic == MAGIC {
                let (previous, index) = read_index(&mut file)?;
                // 다른 악보 위에 '다른 이름으로 저장'하면 이전 악보의 내용까지 남기지 않는다.
                let old_root = index
                    .nodes
                    .first()
                    .and_then(|n| n.checkpoint)
                    .and_then(|id| index.extents.get(id));
                let same_root = self.nodes[0]
                    .checkpoint
                    .and_then(|id| self.frames.get(id))
                    .zip(old_root)
                    .is_some_and(|(frame, extent)| frame.digest() == extent.digest);
                let extents: std::collections::HashMap<_, _> =
                    index.extents.into_iter().map(|e| (e.digest, e)).collect();
                let used = extents
                    .values()
                    .map(|e| e.compressed)
                    .fold(0u64, u64::saturating_add);
                // 이전 색인이나 폐기된 가지가 많이 누적되면 원자적으로 다시 묶는다.
                if same_root
                    && file.metadata()?.len()
                        <= used
                            .saturating_add(previous.len)
                            .saturating_mul(2)
                            .saturating_add(1024 * 1024)
                {
                    return self.commit(
                        &mut file,
                        extents,
                        previous
                            .generation
                            .checked_add(1)
                            .context("AMR 저장 번호 초과")?,
                    );
                }
            }
        }
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(MAGIC)?;
        temp.write_all(&[0; 2 * SLOT])?;
        self.commit(temp.as_file_mut(), Default::default(), 1)?;
        temp.persist(path)?;
        Ok(())
    }

    fn commit(
        &self,
        file: &mut File,
        mut known: std::collections::HashMap<[u8; 32], Extent>,
        generation: u64,
    ) -> Result<()> {
        file.seek(SeekFrom::End(0))?;
        let mut extents = Vec::with_capacity(self.frames.len());
        for frame in amm_runtime::progress::items(self.frames.iter()) {
            let digest = frame.digest();
            let extent = if let Some(e) = known.get(&digest) {
                *e
            } else {
                let e = frame.persist(file)?;
                known.insert(digest, e);
                e
            };
            extents.push(extent);
        }
        #[derive(Serialize)]
        struct Manifest<'a> {
            extents: &'a [Extent],
            nodes: &'a [Node],
            current: usize,
        }
        let offset = file.stream_position()?;
        let mut enc = zstd::stream::write::Encoder::new(&mut *file, 3)?;
        enc.include_checksum(true)?;
        {
            let mut buffer = BufWriter::new(&mut enc);
            serde_json::to_writer(
                &mut buffer,
                &Manifest {
                    extents: &extents,
                    nodes: &self.nodes,
                    current: self.current,
                },
            )?;
            buffer.flush()?;
        }
        enc.finish()?;
        let len = file.stream_position()? - offset;
        file.sync_data()?;
        let mut header = [0; SLOT];
        header[..8].copy_from_slice(&generation.to_le_bytes());
        header[8..16].copy_from_slice(&offset.to_le_bytes());
        header[16..24].copy_from_slice(&len.to_le_bytes());
        let crc = crc32fast::hash(&header[..24]);
        header[24..].copy_from_slice(&crc.to_le_bytes());
        file.seek(SeekFrom::Start(4 + (generation % 2) * SLOT as u64))?;
        file.write_all(&header)?;
        file.sync_all()?;
        Ok(())
    }

    fn read(mut file: File) -> Result<Self> {
        let (_, index) = read_index(&mut file)?;
        let source = Arc::new(Mutex::new(file));
        let frames = index
            .extents
            .into_iter()
            .map(|extent| {
                Frame::Disk(OnDisk {
                    file: source.clone(),
                    extent,
                })
            })
            .collect();
        Ok(Self {
            frames,
            nodes: index.nodes,
            current: index.current,
        })
    }
    fn open(mut self, p: &Project) -> Result<Companion> {
        ensure!(self.current < self.nodes.len(), "잘못된 AMR 현재 시점");
        for (id, n) in self.nodes.iter().enumerate() {
            ensure!(
                if id == 0 {
                    n.parent.is_none()
                        && n.slots.is_some()
                        && n.delta.is_none()
                        && n.checkpoint.is_some()
                } else {
                    n.parent.is_some_and(|j| j < id)
                },
                "잘못된 AMR 부모 시점"
            );
            ensure!(
                n.checkpoint.is_none_or(|id| id < self.frames.len()),
                "잘못된 체크포인트"
            );
            if let Some(span) = n.delta {
                let size = self.frames.get(span.block).context("AMR 블록 없음")?.size();
                ensure!(
                    span.len > 0 && span.start <= size && span.len <= size - span.start,
                    "AMR 변경분 범위 오류"
                );
            }
            ensure!(
                n.lane < self.nodes.len() || n.lane == 0,
                "잘못된 AMR 분기 위치"
            );
            ensure!(
                n.preferred_child
                    .is_none_or(|j| self.nodes.get(j).is_some_and(|c| c.parent == Some(id))),
                "잘못된 AMR 다시 실행 경로"
            );
            ensure!(
                DateTime::from_timestamp_millis(n.at).is_some(),
                "잘못된 AMR 기록 일시"
            );
        }
        self.nodes[0].assets = Some(assets(p));
        let lanes = self.nodes.iter().map(|n| n.lane).max().unwrap() + 1;
        for id in 1..self.nodes.len() {
            let parent = self.nodes[id].parent.unwrap();
            self.nodes[id].slots_from = if self.nodes[id].slots.is_some() {
                id
            } else {
                self.nodes[parent].slots_from
            };
            self.nodes[id].distance = if self.nodes[id].checkpoint.is_some() {
                0
            } else {
                self.nodes[parent].distance + 1
            };
        }
        let mut blocks = Blocks::from_disk(self.frames);
        let cursor = History::score_at(&mut blocks, &self.nodes, self.current)?;
        let mut history = History {
            cursor,
            blocks,
            long_edges: (1..self.nodes.len())
                .filter(|&i| self.nodes[i].parent != Some(i - 1))
                .collect(),
            nodes: self.nodes,
            current: self.current,
            lanes,
            pending: None,
            asset_edit: false,
            rebound: false,
            saved: Some(self.current),
        };
        if let Ok((bound, rebound)) = history.bind(&history.cursor, self.current) {
            bound.validate()?;
            history.rebound = rebound;
            if Score::capture(&bound).difference(p, None).is_empty() {
                return Ok(Companion::Matched(history));
            }
        }
        Ok(Companion::Different(history))
    }
}

#[cfg(test)]
mod tests {
    use super::super::score::Field;
    use super::*;
    use crate::project::Note;

    fn note(i: usize) -> Note {
        Note {
            at: (i / 2) as f64 / 7.,
            len: 1. / 3.,
            key: 48 + (i % 36) as u8,
            strength: 0.81,
            patch: None,
            pitch_curve: None,
            articulation: i
                .is_multiple_of(100)
                .then(|| amm_runtime::tracker::Articulation {
                    vibrato: vec![(1, 0.125), (7, -0.1)],
                    ..Default::default()
                }),
        }
    }

    #[test]
    fn documented_edit_restores_note_length() -> Result<()> {
        // 공개 예제의 채널 번호, 필드 이름과 양방향 델타를 실제 이력 처리기로 확인한다.
        let json = include_str!("../../docs/amr-format.md")
            .split_once("```json\n")
            .unwrap()
            .1
            .split_once("\n```")
            .unwrap()
            .0;
        let edit: Edit = serde_json::from_str(json)?;
        let mut project = Project::studio();
        project.tracks[0].notes = vec![Note {
            len: 0.5,
            ..note(1)
        }];
        let mut score = Score::capture(&project);
        for (changes, expected) in [(&edit.forward, 1.0), (&edit.undo, 0.5)] {
            score.apply(changes)?;
            score.install(&mut project);
            assert_eq!(project.tracks[0].notes[0].len, expected);
        }
        Ok(())
    }

    #[test]
    fn ai_siblings_preserve_manual_branch_and_roundtrip_amr() -> Result<()> {
        let mut p = Project::studio();
        p.tracks[0].notes = (0..10_000).map(note).collect();
        let mut history = History::new(&p);
        p.tracks[0].notes[123].key = 99;
        history.mark("수동 편집", Some(0));
        history.finish(&p);
        let first = p.clone();
        p.tracks[0].volume = 65;
        history.finish_ai(&p, "작게");
        assert_ne!(history.nodes[1].lane, history.nodes[2].lane);
        p = history.restore(1)?;
        assert_eq!(p.tracks, first.tracks);
        p.tracks[0].volume = 85;
        p.tracks[0].notes.remove(1);
        p.song_info
            .initial_controls
            .push(crate::project::Action::Tempo(97.));
        history.finish_ai(&p, "크게");
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("AI.amm");
        p.save(&amm)?;
        history.record_file().save(&amm.with_extension("amr"))?;
        let Companion::Matched(mut h) = History::read_companion(&amm, &Project::open(&amm)?)?
        else {
            panic!("AI 기록 불일치")
        };
        assert!(!h.nodes[1].ai);
        assert!(h.nodes[2].ai && h.nodes[3].ai);
        assert_eq!(h.nodes[2].parent, Some(1));
        assert_eq!(h.nodes[3].parent, Some(1));
        assert_ne!(h.nodes[2].lane, h.nodes[3].lane);
        assert_eq!(h.nodes[3].label, "AI · 크게");
        assert_eq!(h.target(false), Some(1));
        assert_eq!(h.restore(1)?.tracks, first.tracks);
        assert_eq!(h.target(true), Some(3));
        for _ in 0..3 {
            let a = h.restore(2)?;
            assert!(a.song_info.initial_controls.is_empty());
            assert_eq!(a.tracks[0].volume, 65);
            assert_eq!(a.tracks[0].notes, first.tracks[0].notes);
            let b = h.restore(3)?;
            assert_eq!(b.tracks, p.tracks);
            assert_eq!(b.song_info, p.song_info);
        }
        Ok(())
    }

    #[test]
    fn channel_ensemble_and_automation_restore_from_disk() -> Result<()> {
        use crate::project::{Action, Control};
        use amm_runtime::{ensemble::Settings, spatial::Easing};
        let mut p = Project::studio();
        p.tracks[0].notes = vec![note(1)];
        let mut history = History::new(&p);
        p.tracks[0].ensemble = Some(Settings::default());
        history.mark("채널 앙상블 설정", None);
        history.finish(&p);
        let channel = history.current;
        p.controls.push(Control {
            beat: 8.,
            action: Action::Ensemble {
                tracks: vec![0],
                settings: Settings::solo(),
                easing: Easing::EaseOut,
            },
        });
        history.mark("독주로 전환", None);
        history.finish(&p);
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("앙상블.amm");
        p.save(&amm)?;
        history.record_file().save(&amm.with_extension("amr"))?;
        let Companion::Matched(mut restored) =
            History::read_companion(&amm, &Project::open(&amm)?)?
        else {
            panic!("앙상블 기록 불일치")
        };
        let tip = restored.current;
        assert_eq!(restored.restore(0)?.tracks[0].ensemble, None);
        let step = restored.restore(channel)?;
        assert_eq!(step.tracks[0].ensemble, Some(Settings::default()));
        assert_eq!(step.controls.len() + 1, p.controls.len());
        let last = restored.restore(tip)?;
        assert_eq!(last.controls, p.controls);
        assert_eq!(last.tracks[0].notes, [note(1)]);
        Ok(())
    }

    #[test]
    fn pitch_curve_is_a_single_reversible_field_on_disk() -> Result<()> {
        use amm_runtime::{pitch::Point, spatial::Easing};
        let mut p = Project::studio();
        p.tracks[0].notes = vec![note(1)];
        let mut history = History::new(&p);
        p.tracks[0].notes[0].pitch_curve = Some(std::sync::Arc::new(vec![
            Point {
                beat: 4.,
                semitones: 0,
                easing: Easing::Linear,
            },
            Point {
                beat: 6.,
                semitones: 4,
                easing: Easing::Ease,
            },
        ]));
        history.mark("음높이 곡선 편집", Some(0));
        history.finish(&p);
        let node = &history.nodes[history.current];
        assert!(matches!(
            history.blocks.read::<Edit>(node.delta.unwrap())?.forward.as_slice(),
            [Change::Note{ fields, .. }] if matches!(&**fields, [Field::PitchCurve(_)])
        ));
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("곡선.amm");
        p.save(&amm)?;
        history.record_file().save(&amm.with_extension("amr"))?;
        let Companion::Matched(mut restored) =
            History::read_companion(&amm, &Project::open(&amm)?)?
        else {
            panic!("곡선 기록 불일치")
        };
        let tip = restored.current;
        assert_eq!(restored.restore(0)?.tracks[0].notes, [note(1)]);
        assert_eq!(restored.restore(tip)?.tracks[0].notes, p.tracks[0].notes);
        Ok(())
    }

    #[test]
    fn large_score_restores_every_note_across_branches_and_disk() -> Result<()> {
        const COUNT: usize = 50_000;
        let mut p = Project::studio();
        p.tracks[0].notes = (0..COUNT).map(note).collect();
        let initial = p.tracks[0].notes.clone();
        let mut history = History::new(&p);
        let mut expected = Vec::new();
        for branch in 0..4 {
            if branch > 0 {
                p = history.restore(0)?;
            }
            for i in 0..64 {
                let index = (i * 733 + branch * 100) % COUNT;
                p.tracks[0].notes[index].len = 0.5 + (branch * 64 + i) as f64 / 19.;
                history.mark("음표 길이", Some(0));
                history.finish(&p);
                let node = &history.nodes[history.current];
                assert!(node.assets.is_none());
                assert!(
                    matches!(history.blocks.read::<Edit>(node.delta.unwrap())?.forward.as_slice(),[Change::Note{index:pos,fields,..}]
                    if *pos==index && matches!(&**fields,[Field::Length(_)]))
                );
            }
            expected.push((history.current, p.tracks[0].notes.clone()));
        }
        // 파일의 마지막 노드와 저장 커서는 서로 다른 가지에 있다.
        p = history.restore(expected[1].0)?;
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("대편성.amm");
        p.save(&amm)?;
        let loaded = Project::open(&amm)?;
        let amr = amm.with_extension("amr");
        history.record_file().save(&amr)?;
        let Companion::Matched(mut restored) = History::read_companion(&amm, &loaded)? else {
            panic!("같은 악보")
        };
        assert_eq!(restored.current, expected[1].0);
        for _ in 0..8 {
            for &branch in &[3, 0, 2, 1] {
                let (id, notes) = &expected[branch];
                assert_eq!(restored.restore(*id)?.tracks[0].notes, *notes);
                let parent = restored.target(false).unwrap();
                restored.restore(parent)?;
                assert_eq!(restored.target(true), Some(*id));
            }
        }
        assert_eq!(restored.restore(0)?.tracks[0].notes, initial);
        println!(
            "AMR {} bytes, {COUNT} notes, 256 single-field deltas",
            amr.metadata()?.len()
        );
        Ok(())
    }

    #[test]
    fn different_pair_appends_only_score_difference_and_preserves_other_branches() -> Result<()> {
        let mut p = Project::studio();
        p.tracks[0].notes = (0..12).map(note).collect();
        let mut h = History::new(&p);
        p.tracks[0].notes[4].key = 88;
        h.mark("음높이", Some(0));
        h.finish(&p);
        let branch = p.tracks.clone();
        p = h.restore(0)?;
        p.bpm = 99.;
        h.mark("템포", None);
        h.finish(&p);
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("곡.amm");
        let amr = amm.with_extension("amr");
        assert!(matches!(
            History::read_companion(&amm, &p)?,
            Companion::Absent
        ));
        h.record_file().save(&amr)?;
        let original = std::fs::read(&amr)?;
        p.tracks[0].notes[7].strength = 0.445;
        p.save(&amm)?;
        let loaded = Project::open(&amm)?;
        let Companion::Different(mut imported) = History::read_companion(&amm, &loaded)? else {
            panic!("불일치 경고")
        };
        assert_eq!(std::fs::read(&amr)?, original);
        imported.reconcile(&loaded);
        assert!(imported.is_saved());
        assert_eq!(imported.nodes.len(), 4);
        assert!(
            matches!(imported.blocks.read::<Edit>(imported.nodes[3].delta.unwrap())?.forward.as_slice(),[Change::Note{index:7,fields,..}] if matches!(&**fields,[Field::Strength(_)]))
        );
        assert_eq!(imported.target(false), Some(2));
        assert_eq!(imported.restore(1)?.tracks, branch);
        assert_eq!(imported.restore(3)?.tracks, loaded.tracks);
        imported.record_file().save(&amr)?;
        assert!(matches!(
            History::read_companion(&amm, &loaded)?,
            Companion::Matched(_)
        ));
        Ok(())
    }

    #[test]
    fn sparse_edits_preserve_equal_notes_order_and_asset_only_nodes_are_folded() -> Result<()> {
        let mut p = Project::studio();
        p.tracks[0].notes = (0..60).map(|i| note(i / 3)).collect();
        let mut h = History::new(&p);
        p.patches[0].gain = 0.3;
        h.mark_assets("음색");
        h.finish(&p);
        let additions = p.tracks[0].notes.clone();
        p.tracks[0].notes = (0..60)
            .filter(|i| i % 5 != 0)
            .map(|i| additions[i].clone())
            .collect();
        let kept = p.tracks[0].notes.clone();
        h.mark("지우기", Some(0));
        h.finish(&p);
        assert!(
            h.blocks
                .read::<Edit>(h.nodes[2].delta.unwrap())?
                .forward
                .iter()
                .all(|c| matches!(c,Change::Splice{insert,..} if insert.is_empty()))
        );
        p.tracks[0].notes = additions.clone();
        h.mark("추가", Some(0));
        h.finish(&p);
        let file = h.record_file();
        assert_eq!(file.nodes.len(), 3);
        assert!(!serde_json::to_string(&file.nodes)?.contains("\"samples\""));
        let Companion::Matched(mut reload) = file.open(&p)? else {
            panic!("같은 악보")
        };
        assert_eq!(reload.restore(1)?.tracks[0].notes, kept);
        assert_eq!(reload.restore(2)?.tracks[0].notes, additions);
        assert_eq!(reload.restore(0)?.patches[0].gain, 0.3);
        Ok(())
    }

    #[test]
    fn uppercase_companion_rebinds_slots_and_new_edits_keep_untouched_channels() -> Result<()> {
        let mut p = Project::studio();
        assert!(p.patches.len() >= 2);
        p.tracks[0].notes = vec![note(0)];
        p.tracks[0].notes[0].patch = Some(1);
        let mut h = History::new(&p);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("음악.amm");
        h.record_file().save(&path.with_extension("AMR"))?;
        p.patches.swap(0, 1);
        let swap = |i: &mut usize| match *i {
            0 => *i = 1,
            1 => *i = 0,
            _ => {}
        };
        for channel in &mut p.tracks {
            swap(&mut channel.patch);
            for n in &mut channel.notes {
                if let Some(i) = &mut n.patch {
                    swap(i);
                }
            }
        }
        let Companion::Matched(mut loaded) = History::read_companion(&path, &p)? else {
            panic!("악기 슬롯 재연결")
        };
        p.tracks[0].notes[0].len = 2.;
        loaded.mark("음 길이", Some(0));
        loaded.finish(&p);
        assert_eq!(loaded.restore(1)?.tracks, p.tracks);
        let original = loaded.restore(0)?;
        assert_eq!(original.tracks[0].patch, p.tracks[0].patch);
        assert_eq!(original.tracks[0].notes[0].len, 1. / 3.);
        Ok(())
    }

    #[test]
    fn invalid_parent_or_note_index_never_replaces_the_current_score() -> Result<()> {
        let mut p = Project::studio();
        let mut h = History::new(&p);
        p.tracks[0].notes.push(note(0));
        h.mark("추가", Some(0));
        h.finish(&p);
        let mut file = h.record_file();
        file.nodes[1].parent = Some(1);
        assert!(file.open(&p).is_err());
        let mut file = h.record_file();
        file.nodes[1].delta.as_mut().unwrap().start = usize::MAX;
        assert!(file.open(&p).is_err());
        Ok(())
    }
}

#[cfg(test)]
mod block_tests {
    use super::*;
    use crate::project::Note;
    use std::time::Instant;

    fn edit(h: &mut History, p: &Project) {
        h.mark("음표 수정", Some(0));
        h.finish(p);
    }
    fn fixture() -> Project {
        let mut p = Project::studio();
        p.tracks[0].notes = (0..256)
            .map(|i| Note {
                at: f64::from(i) / 4.,
                len: 1.,
                key: 60,
                strength: 0.8,
                patch: None,
                pitch_curve: None,
                articulation: None,
            })
            .collect();
        p
    }

    #[test]
    fn incremental_save_reuses_offsets_and_torn_commit_opens_previous_score() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("저장 검증.amm");
        let amr = amm.with_extension("amr");
        let mut p = fixture();
        let mut h = History::new(&p);
        p.tracks[0].notes[0].key = 61;
        edit(&mut h, &p);
        h.record_file().save(&amr)?;
        let initial = std::fs::read(&amr)?;
        let (_, old) = read_index(&mut File::open(&amr)?)?;
        let old_score = p.clone();
        let Companion::Matched(mut h) = History::read_companion(&amm, &p)? else {
            panic!()
        };
        for i in 0..600 {
            p.tracks[0].notes[0].len = 1. + i as f64;
            edit(&mut h, &p);
        }
        assert_eq!(initial, std::fs::read(&amr)?);
        h.record_file().save(&amr)?;
        let (latest, new) = read_index(&mut File::open(&amr)?)?;
        assert_eq!(latest.generation, 2);
        for (a, b) in old.extents.iter().zip(&new.extents) {
            assert_eq!((a.offset, a.digest), (b.offset, b.digest));
        }
        assert!(matches!(
            History::read_companion(&amm, &p)?,
            Companion::Matched(_)
        ));
        let mut f = File::options().write(true).open(&amr)?;
        f.seek(SeekFrom::Start(4 + (latest.generation % 2) * SLOT as u64))?;
        f.write_all(&[0xff; SLOT / 2])?;
        assert!(matches!(
            History::read_companion(&amm, &old_score)?,
            Companion::Matched(_)
        ));
        Ok(())
    }

    #[test]
    fn public_history_restores_removed_channels_and_checks_version() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("연습곡.amm");
        let amr = amm.with_extension("amr");
        let mut p = fixture();
        let old = p.tracks.clone();
        let mut h = History::new(&p);
        p.tracks.truncate(1);
        h.mark("채널 삭제", None);
        h.finish(&p);
        h.record_file().save(&amr)?;
        let Companion::Matched(mut restored) = History::read_companion(&amm, &p)? else {
            panic!()
        };
        assert_eq!(restored.restore(0)?.tracks, old);
        assert_eq!(restored.restore(1)?.tracks, p.tracks);
        let mut bytes = std::fs::read(&amr)?;
        assert_eq!(&bytes[..4], b"AMR\x01");
        bytes[3] = 2;
        std::fs::write(&amr, &bytes)?;
        assert!(
            History::read_companion(&amm, &p)
                .err()
                .unwrap()
                .is::<amm_runtime::archive::NewerFormat>()
        );
        assert!(
            h.record_file()
                .save(&amr)
                .unwrap_err()
                .is::<amm_runtime::archive::NewerFormat>()
        );
        assert_eq!(std::fs::read(&amr)?, bytes);
        std::fs::write(&amr, b"#!AMR\n")?;
        assert!(
            !History::read_companion(&amm, &p)
                .err()
                .unwrap()
                .is::<amm_runtime::archive::NewerFormat>()
        );
        Ok(())
    }

    #[test]
    fn byte_limit_seals_an_oversize_edit_and_eviction_keeps_undo() -> Result<()> {
        let mut p = fixture();
        let mut h = History::new(&p);
        p.song_info.lyrics = "가".repeat(400_000);
        h.mark("가사", None);
        h.finish(&p);
        let span = h.nodes[1].delta.unwrap();
        assert!(span.len > blocks::BLOCK_BYTES);
        let file = h.record_file();
        assert_eq!(file.frames.len(), 2);
        h.blocks.limit(128);
        // 압축 프레임을 디스크에서 다시 읽는 경로도 검증한다.
        for frame in &file.frames {
            frame.digest();
        }
        assert!(h.restore(0)?.song_info.lyrics.is_empty());
        assert_eq!(h.restore(1)?.song_info.lyrics, p.song_info.lyrics);
        assert!(h.blocks.cached <= 128);
        Ok(())
    }

    /// 같은 데이터로 별도 프로세스에서 실행해 RSS와 경과 시간을 재현할 수 있다.
    #[test]
    #[ignore = "10만 회 편집 디스크·메모리 부하 시험"]
    fn benchmark_100k_branch_edits() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let amm = dir.path().join("large.amm");
        let amr = amm.with_extension("amr");
        let mut p = fixture();
        let mut h = History::new(&p);
        let mut tips = Vec::new();
        let mut payload = 0usize;
        let start = Instant::now();
        for branch in 0..4usize {
            if branch != 0 {
                p = h.restore(0)?;
            }
            for i in 0..25_000 {
                let n = &mut p.tracks[0].notes[i % 256];
                n.len = 0.125 + (i + branch * 25_000) as f64 / 31.;
                n.articulation = Some(amm_runtime::tracker::Articulation {
                    pitch: (0..16)
                        .map(|tick| (tick, ((i + tick as usize + branch) % 31) as f32 / 8.))
                        .collect(),
                    ..Default::default()
                });
                edit(&mut h, &p);
                payload += h.nodes[h.current].delta.unwrap().len;
            }
            tips.push((h.current, p.tracks.clone()));
        }
        let edit_time = start.elapsed();
        assert!(payload > blocks::CACHE_BYTES);
        assert!(h.blocks.cached <= blocks::CACHE_BYTES);
        let id = h.current;
        let reads = h.blocks.reads;
        let start = Instant::now();
        h.restore(id - 1)?;
        let undo = start.elapsed();
        assert_eq!(reads, h.blocks.reads, "최근 undo는 디스크 읽기 없이 수행");
        h.restore(id)?;
        let cache = h.blocks.cached;
        p.save(&amm)?;
        let start = Instant::now();
        h.record_file().save(&amr)?;
        let save = start.elapsed();
        let frames = read_index(&mut File::open(&amr)?)?.1.extents.len();
        let rss = || {
            std::fs::read_to_string("/proc/self/status")
                .unwrap_or_default()
                .lines()
                .find(|l| l.starts_with("VmRSS:"))
                .unwrap_or("")
                .to_owned()
        };
        let editing_rss = rss();
        drop(h);
        let start = Instant::now();
        let Companion::Matched(mut h) = History::read_companion(&amm, &p)? else {
            panic!()
        };
        let open = start.elapsed();
        let open_reads = h.blocks.reads;
        assert!(open_reads < 12 && frames > 300);
        let cold_start = Instant::now();
        assert_eq!(h.restore(tips[0].0)?.tracks, tips[0].1);
        let cold = cold_start.elapsed();
        for (id, tracks) in tips.iter().rev().cycle().take(12) {
            assert_eq!(h.restore(*id)?.tracks, *tracks);
        }
        println!(
            "100000 edits, {frames} frames, payload={payload}, cache={cache}, AMR={} bytes, editing {editing_rss}, reopen/branch {}, edit={edit_time:?}, hot undo={undo:?}, cold branch={cold:?}, save={save:?}, open={open:?} ({open_reads} frames)",
            amr.metadata()?.len(),
            rss()
        );
        Ok(())
    }
}
