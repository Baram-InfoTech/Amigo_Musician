//! 항목 ID는 순서나 파일명과 독립적이다. 같은 파일도 여러 번 넣을 수 있다.
use anyhow::{Result, ensure};
use rand::seq::SliceRandom;
use std::path::{Path, PathBuf};

/// AML 1은 곡 경로와 순서만 저장한다. 재생 중인 항목 ID와 경고는 세션에만 속한다.
const AML_VERSION: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
struct Manifest {
    version: u32,
    paths: Vec<String>,
}

pub struct Entry {
    pub id: u64,
    pub path: PathBuf,
    pub size: Option<u64>,
    pub title: String,
    pub duration: Option<f64>,
    pub error: Option<String>,
    inspected: bool,
}
#[derive(Default)]
pub struct Playlist {
    pub entries: Vec<Entry>,
    pub current: Option<u64>,
    pub repeat_all: bool,
    pub shuffle: bool,
    number: u64,
    // 이 위치보다 앞의 메타데이터는 모두 요청했다. 매 프레임 첫 곡부터 찾지 않는다.
    probe_cursor: usize,
    played: std::collections::HashSet<u64>,
}
impl Playlist {
    // 목록 중간에 여러 곡을 놓을 때 뒤쪽 항목을 곡마다 다시 밀지 않는다.
    // 경로가 같아도 고유 번호를 발급해 검사 중인 항목과 재생 상태를 구분한다.
    pub fn insert_many(&mut self, index: usize, paths: Vec<PathBuf>) -> Option<u64> {
        if paths.is_empty() {
            return None;
        }
        self.probe_cursor = self.probe_cursor.min(index);
        let first = self.number + 1;
        self.number += paths.len() as u64;
        self.entries.splice(
            index..index,
            paths.into_iter().enumerate().map(|(i, path)| Entry {
                id: first + i as u64,
                path,
                size: None,
                title: String::new(),
                duration: None,
                error: None,
                inspected: false,
            }),
        );
        Some(first)
    }
    #[cfg(test)]
    pub fn insert(&mut self, index: usize, path: PathBuf) -> u64 {
        self.insert_many(index, vec![path]).unwrap()
    }

    // AML에는 파일 경로와 순서만 쓰므로 제목·경고·셔플 기록은 복사하지 않는다.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.entries.iter().map(|e| e.path.clone()).collect()
    }

    pub fn remove(&mut self, index: usize) -> u64 {
        let id = self.entries.remove(index).id;
        if index < self.probe_cursor {
            self.probe_cursor -= 1;
        }
        self.played.remove(&id);
        id
    }
    pub fn move_before(&mut self, id: u64, before: usize) -> bool {
        let Some(from) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        let before = before.min(self.entries.len());
        let to = before - usize::from(from < before);
        if from == to {
            return false;
        }
        // 아직 확인하지 않은 곡을 커서 앞으로 끌어 놓아도 건너뛰지 않는다.
        self.probe_cursor = self.probe_cursor.min(from.min(to));
        // 드래그로 순서가 바뀌는 구간만 한 칸씩 옮긴다.
        if from < to {
            self.entries[from..=to].rotate_left(1);
        } else {
            self.entries[to..=from].rotate_right(1);
        }
        true
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.probe_cursor = 0;
        self.played.clear();
        self.current = None;
    }
    pub fn next_probe(&mut self) -> Option<(usize, u64, PathBuf)> {
        while let Some(entry) = self.entries.get_mut(self.probe_cursor) {
            let index = self.probe_cursor;
            self.probe_cursor += 1;
            if !entry.inspected {
                entry.inspected = true;
                return Some((index, entry.id, entry.path.clone()));
            }
        }
        None
    }

    // 비동기 검사 중에 목록이 바뀌면 원래의 항목 ID로만 결과를 적용한다.
    pub fn probe_entry(&mut self, index: usize, id: u64) -> Option<&mut Entry> {
        if self.entries.get(index).is_some_and(|e| e.id == id) {
            return self.entries.get_mut(index);
        }
        self.entries.iter_mut().find(|e| e.id == id)
    }

    pub fn started(&mut self, id: u64) {
        self.current = Some(id);
        self.played.insert(id);
    }
    pub(super) fn played_indices(&self) -> Vec<usize> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| self.played.contains(&entry.id).then_some(index))
            .collect()
    }
    pub(super) fn restore_played(&mut self, indices: Vec<usize>) {
        self.played = indices
            .into_iter()
            .filter_map(|index| self.entries.get(index).map(|entry| entry.id))
            .collect();
    }
    pub fn next(&mut self) -> Option<u64> {
        self.next_after(self.current)
    }
    pub fn next_after(&mut self, after: Option<u64>) -> Option<u64> {
        if self.shuffle {
            let good = self
                .entries
                .iter()
                .filter(|e| e.error.is_none())
                .map(|e| e.id);
            let mut remaining: Vec<_> = good
                .clone()
                .filter(|id| !self.played.contains(id))
                .collect();
            if remaining.is_empty() && self.repeat_all {
                self.played.clear();
                remaining.extend(good);
                if remaining.len() > 1 {
                    remaining.retain(|id| Some(*id) != self.current);
                }
            }
            remaining.choose(&mut rand::thread_rng()).copied()
        } else {
            let start = self
                .entries
                .iter()
                .position(|e| Some(e.id) == after)
                .map_or(0, |i| i + 1);
            // 순차 재생은 현재 곡 뒤부터 찾고, 전체 반복일 때만 앞부분도 한 번 훑는다.
            let wrap = if self.repeat_all { start } else { 0 };
            self.entries[start..]
                .iter()
                .chain(&self.entries[..wrap])
                .find(|e| e.error.is_none())
                .map(|e| e.id)
        }
    }
}

pub fn is_list(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("aml"))
}
pub struct PlaylistFile {
    pub path: PathBuf,
    entries: Vec<PathBuf>,
}

pub(super) enum Import {
    Song(PathBuf),
    Replace(Vec<PathBuf>),
    Folder(PlaylistFile),
    Error(anyhow::Error),
}

// AML 파싱, 포털 원본 조회와 상대 경로 확인은 모두 느린 파일 시스템을 만날 수 있다.
pub(super) fn read_files(paths: Vec<PathBuf>, portal: Option<&Path>) -> Vec<Import> {
    amm_runtime::progress::items(paths.into_iter())
        .map(|path| {
            if !is_list(&path) {
                return Import::Song(path);
            }
            match PlaylistFile::read(path.clone(), portal) {
                Err(e) => Import::Error(e.context(path.display().to_string())),
                Ok(file) if portal.is_some_and(|root| file.needs_folder(root)) => {
                    Import::Folder(file)
                }
                Ok(file) => Import::Replace(file.resolve(file.base())),
            }
        })
        .collect()
}

impl PlaylistFile {
    // 상대 경로 자체를 보존해서 포털에서 선택한 폴더를 기준으로 해석할 수 있게 한다.
    pub fn read(path: PathBuf, portal_root: Option<&Path>) -> Result<Self> {
        let body = std::fs::read_to_string(&path)?;
        // JSON5가 소수 버전을 정수로 잘라 읽지 않도록 숫자 타입을 먼저 확인한다.
        // 경로 필드의 형식이 바뀌어도 상위 규격 안내가 우선한다.
        let root: serde_json::Value = json5::from_str(body.trim_start_matches('\u{feff}'))?;
        let Some(version) = root.get("version").and_then(serde_json::Value::as_u64) else {
            anyhow::bail!("지원하지 않는 AML 버전");
        };
        amm_runtime::archive::NewerFormat::check("AML", version, AML_VERSION)?;
        ensure!(version == u64::from(AML_VERSION), "지원하지 않는 AML 버전");
        let manifest: Manifest = serde_json::from_value(root)?;
        let names = manifest.paths;
        let mut entries = Vec::with_capacity(names.len());
        for name in names {
            ensure!(!name.is_empty(), "빈 곡 경로입니다");
            let entry = PathBuf::from(name);
            ensure!(!is_list(&entry), "목록 안에는 음악 파일을 지정하세요");
            entries.push(entry);
        }
        let file = Self { path, entries };
        // 단일 파일을 드롭하면 읽기 권한이 있어도 포털 가상 경로를 받을 수 있다.
        // 원래 AML까지 직접 읽을 수 있을 때만 그 폴더에서 상대 경로를 찾는다.
        #[cfg(target_os = "linux")]
        if portal_root.is_some_and(|root| file.needs_folder(root))
            && let Some(original) = original_document(&file.path)
            && original.file_name() == file.path.file_name()
            && original.is_file()
            && std::fs::read(&original).is_ok_and(|bytes| bytes == body.as_bytes())
            && original
                .parent()
                .is_some_and(|base| file.has_relative_song(base))
        {
            return Ok(Self {
                path: original,
                ..file
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = portal_root;
        Ok(file)
    }

    pub fn resolve(&self, base: &Path) -> Vec<PathBuf> {
        self.entries.iter().map(|entry| base.join(entry)).collect()
    }

    pub fn base(&self) -> &Path {
        self.path.parent().unwrap_or(Path::new("."))
    }

    pub fn needs_folder(&self, portal_root: &Path) -> bool {
        is_forwarded_document(&self.path, portal_root)
            && self
                .entries
                .iter()
                .any(|entry| entry.is_relative() && !self.base().join(entry).is_file())
    }

    pub fn has_relative_song(&self, base: &Path) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.is_relative() && base.join(entry).is_file())
    }
}

#[cfg(target_os = "linux")]
fn original_document(path: &Path) -> Option<PathBuf> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let mut buf = [0u8; 4096];
    let n = rustix::fs::getxattr(path, "user.document-portal.host-path", &mut buf).ok()?;
    // 일부 포털 버전은 끝의 NUL까지 반환한다. 파일명은 UTF-8이 아닐 수 있다.
    let raw = buf[..n].strip_suffix(&[0]).unwrap_or(&buf[..n]);
    let origin = Path::new(OsStr::from_bytes(raw));
    origin.is_absolute().then(|| origin.to_owned())
}

fn is_forwarded_document(path: &Path, portal_root: &Path) -> bool {
    // Flatpak의 X11 드래그는 /run/flatpak/doc 별칭으로 전달될 수 있다.
    // 단일 문서 권한은 doc/<id>/<파일>만 노출한다. 폴더 권한으로 연 AML은 더 깊다.
    path.strip_prefix(portal_root)
        .or_else(|_| path.strip_prefix("/run/flatpak/doc"))
        .is_ok_and(|path| path.components().count() == 2)
}

pub fn portal_root() -> Option<PathBuf> {
    if cfg!(target_os = "linux") && std::env::var_os("FLATPAK_ID").is_some() {
        return std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("doc"));
    }
    None
}
pub fn save(path: &Path, songs: &[PathBuf]) -> Result<()> {
    let base = path.parent().unwrap_or(Path::new("."));
    let paths: Vec<_> = songs
        .iter()
        .map(|song| {
            let path = song.strip_prefix(base).unwrap_or(song);
            let value = path.to_str().ok_or_else(|| {
                anyhow::anyhow!("UTF-8로 저장할 수 없는 경로 · {}", path.display())
            })?;
            Ok(value.replace(std::path::MAIN_SEPARATOR, "/"))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut file = tempfile::NamedTempFile::new_in(base)?;
    serde_json::to_writer_pretty(
        &mut file,
        &Manifest {
            version: AML_VERSION,
            paths,
        },
    )?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_both_flatpak_document_mounts_without_matching_exported_folders() {
        let root = Path::new("/run/user/1000/doc");
        for portal in [root, Path::new("/run/flatpak/doc")] {
            assert!(is_forwarded_document(
                &portal.join("125e119d/carols.aml"),
                root
            ));
            assert!(!is_forwarded_document(
                &portal.join("125e119d/Carols/carols.aml"),
                root
            ));
        }
        assert!(!is_forwarded_document(
            Path::new("/home/user/music/carols.aml"),
            root
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn portal_uses_only_an_accessible_matching_original_playlist() -> Result<()> {
        use rustix::fs::{XattrFlags, setxattr};
        let tmp = tempfile::tempdir()?;
        let portal = tmp.path().join("doc");
        let forwarded = portal.join("125e119d/겨울.aml");
        let source = tmp.path().join("내 음악/겨울.aml");
        let song = tmp.path().join("내 음악/곡/첫 곡.amm");
        std::fs::create_dir_all(forwarded.parent().unwrap())?;
        std::fs::create_dir_all(song.parent().unwrap())?;
        let body = r#"{"version":1,"paths":["곡/첫 곡.amm", "누락.amm", "/absolute.mid"]}"#;
        std::fs::write(&forwarded, body)?;
        let read = || PlaylistFile::read(forwarded.clone(), Some(&portal));
        let mut origin = source.as_os_str().as_encoded_bytes().to_vec();
        let set_origin = |bytes: &[u8]| {
            setxattr(
                &forwarded,
                "user.document-portal.host-path",
                bytes,
                XattrFlags::empty(),
            )
        };
        set_origin(&origin)?;
        assert!(read()?.needs_folder(&portal));
        std::fs::write(&source, "[]")?;
        std::fs::write(&song, [])?;
        assert!(read()?.needs_folder(&portal));
        std::fs::write(&source, body)?;
        assert_eq!(read()?.path, source);
        origin.push(0);
        set_origin(&origin)?;
        let list = read()?;
        assert!(!list.needs_folder(&portal));
        assert_eq!(
            list.resolve(list.base()),
            vec![
                song,
                tmp.path().join("내 음악/누락.amm"),
                PathBuf::from("/absolute.mid")
            ]
        );
        assert_eq!(PlaylistFile::read(forwarded.clone(), None)?.path, forwarded);
        Ok(())
    }

    #[test]
    fn batch_insertion_preserves_selection_and_pending_probes() {
        let mut list = Playlist::default();
        assert_eq!(list.insert_many(0, Vec::new()), None);
        let a = list.insert(0, "a.amm".into());
        let b = list.insert(1, "b.amm".into());
        list.started(b);
        assert_eq!(list.next_probe().unwrap().1, a);
        assert_eq!(list.next_probe().unwrap().1, b);
        let first = list
            .insert_many(1, vec!["b.amm".into(), "c.amm".into()])
            .unwrap();
        assert_eq!(list.current, Some(b));
        assert_eq!(list.played_indices(), [3]);
        assert_eq!(
            list.paths(),
            ["a.amm", "b.amm", "c.amm", "b.amm"].map(PathBuf::from)
        );
        assert_eq!(list.next_probe().unwrap().1, first);
        assert_eq!(list.next_probe().unwrap().1, first + 1);
        assert!(list.next_probe().is_none());
        assert_eq!(list.probe_entry(1, b).unwrap().id, b);
        assert_eq!(list.insert(4, "d.amm".into()), first + 2);
    }

    #[test]
    fn moving_a_song_keeps_its_identity_and_saves_the_new_order() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let alpha = dir.path().join("alpha.amm");
        let beta = dir.path().join("beta.amm");
        let mut list = Playlist::default();
        let first = list.insert(0, alpha.clone());
        let second = list.insert(1, beta.clone());
        let duplicate = list.insert(2, alpha.clone());
        list.started(first);
        assert!(!list.move_before(first, 1));
        assert!(list.move_before(second, 3));
        assert!(list.move_before(duplicate, 0));
        assert_eq!(list.current, Some(first));
        assert!(list.played.contains(&first));
        assert_eq!(list.next(), Some(second));
        let path = dir.path().join("carols.aml");
        save(&path, &list.paths())?;
        assert_eq!(
            PlaylistFile::read(path, None)?.resolve(dir.path()),
            vec![alpha.clone(), alpha, beta]
        );
        Ok(())
    }

    #[test]
    fn pending_probes_follow_ids_across_edits() {
        let mut p = Playlist::default();
        let a = p.insert(0, "a.amm".into());
        let b = p.insert(1, "b.amm".into());
        assert_eq!(p.next_probe().unwrap().1, a);
        assert!(p.move_before(b, 0));
        assert_eq!(p.probe_entry(0, a).unwrap().id, a);
        assert_eq!(p.next_probe().unwrap().1, b);
        p.remove(0);
        assert!(p.probe_entry(0, b).is_none());
        assert!(p.next_probe().is_none());
        let c = p.insert(0, "a.amm".into());
        assert_eq!(p.next_probe().unwrap().1, c);
        assert!(p.next_probe().is_none());
        p.clear();
        let d = p.insert(0, "d.amm".into());
        assert!(p.probe_entry(0, c).is_none());
        assert_eq!(p.next_probe().unwrap().1, d);
    }

    #[test]
    fn wrap_skips_errors_and_shuffle_consumes_each_song_once() {
        let mut p = Playlist::default();
        for i in 0..3 {
            p.insert(i, PathBuf::from(format!("{i}.amm")));
        }
        p.entries[1].error = Some("missing".into());
        p.started(1);
        assert_eq!(p.next(), Some(3));
        p.started(3);
        assert_eq!(p.next(), None);
        p.repeat_all = true;
        p.shuffle = true;
        assert_eq!(p.next(), Some(1));
        p.started(1);
        assert_eq!(p.next(), Some(3));
        for e in &mut p.entries {
            e.error = Some("missing".into());
        }
        assert_eq!(p.next(), None);
    }
    #[test]
    fn aml_public_example_and_invalid_inputs() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("list.aml");
        let example = include_str!("../../docs/aml-format.md")
            .split_once("```json\n")
            .unwrap()
            .1
            .split_once("\n```")
            .unwrap()
            .0;
        std::fs::write(&path, example)?;
        let names = PlaylistFile::read(path.clone(), None)?.entries;
        assert_eq!(names.len(), 3);
        assert_eq!(names[0], names[2]);
        assert_eq!(names[1], PathBuf::from("linked/first-light.amm"));
        std::fs::write(&path, "{version:1, paths:['a.amm',]}")?;
        assert_eq!(
            PlaylistFile::read(path.clone(), None)?.entries,
            [PathBuf::from("a.amm")]
        );
        for body in [
            "{version:2,paths:[]}",
            "{tracks:[],version:2}",
            "{paths:{},version:2}",
        ] {
            std::fs::write(&path, body)?;
            assert!(
                PlaylistFile::read(path.clone(), None)
                    .err()
                    .unwrap()
                    .is::<amm_runtime::archive::NewerFormat>()
            );
        }
        for body in [
            r#"["a.amm"]"#,
            "[2,[]]",
            "{version:1.5,paths:[]}",
            "{version:2.5,paths:[]}",
            "{version:0,paths:[]}",
            "{version:'2',paths:[]}",
            "{paths:[]}",
            "{version:1,paths:['loop.AML']}",
        ] {
            std::fs::write(&path, body)?;
            assert!(
                !PlaylistFile::read(path.clone(), None)
                    .err()
                    .unwrap()
                    .is::<amm_runtime::archive::NewerFormat>()
            );
        }
        Ok(())
    }

    #[test]
    fn aml_roundtrip_preserves_duplicates_and_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("겨울.aml");
        let song = dir.path().join("노래 #1.amm");
        let mut list = Playlist::default();
        list.insert(0, song.clone());
        list.insert(1, song.clone());
        save(&path, &list.paths()).unwrap();
        let manifest: Manifest =
            serde_json::from_reader(std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!(manifest.version, 1);
        assert_eq!(manifest.paths, ["노래 #1.amm", "노래 #1.amm"]);
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains(dir.path().to_str().unwrap())
        );
        assert_eq!(
            PlaylistFile::read(path, None).unwrap().resolve(dir.path()),
            vec![song.clone(), song]
        );
    }
}
