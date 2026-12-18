//! Only files from successful create_dir events of this app instance are
//! eligible. Never infer ownership from comparison JSON or a directory name.
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(PartialEq)]
struct Stamp {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    id: (u64, u64),
}
fn stamp(path: &Path) -> io::Result<Stamp> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    let m = path.symlink_metadata()?;
    if !m.is_file() || path.canonicalize()? != path {
        return Err(io::Error::other("경로가 변경되었습니다."));
    }
    Ok(Stamp {
        len: m.len(),
        modified: m.modified()?,
        #[cfg(unix)]
        id: (m.dev(), m.ino()),
    })
}
#[derive(Default)]
pub(super) struct Outputs {
    pending: Vec<PathBuf>,
    library: Vec<String>,
    sessions: BTreeMap<PathBuf, Files>,
}
#[derive(Default)]
struct Files {
    library: Vec<String>,
    files: BTreeMap<PathBuf, Stamp>,
    dirs: Vec<PathBuf>,
}
impl Files {
    fn record(&mut self, dir: &Path, mix: bool) -> io::Result<()> {
        if !dir.symlink_metadata()?.is_dir() {
            return Err(io::Error::other("임시 폴더 경로가 변경되었습니다."));
        }
        let root = dir.canonicalize()?;
        if !self.dirs.contains(&root) {
            self.dirs.push(root.clone());
        }
        let names: &[&str] = if mix {
            &["mix.amm", "mix.flac", "selection.json"]
        } else {
            &[
                "original.flac",
                "original.abc",
                "generation.json",
                "request.json",
                "before.flac",
                "added.amm",
                "added.flac",
                "part.flac",
                "part.abc",
                "lego.flac",
                "flash-mix.flac",
                "lego-mix.flac",
            ]
        };
        let mut remember = |path: PathBuf| -> io::Result<()> {
            if path.try_exists()? {
                self.files.entry(path.clone()).or_insert(stamp(&path)?);
            }
            Ok(())
        };
        for name in names {
            remember(root.join(name))?;
        }
        if !mix {
            for stage in ["stage3", "stage5", "ami"] {
                let path = root.join(stage);
                if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    if !self.dirs.contains(&path) {
                        self.dirs.push(path.clone());
                    }
                    for name in [
                        "arranged.amm",
                        "arranged.flac",
                        "matches.json",
                        "choices.json",
                    ] {
                        remember(path.join(name))?;
                    }
                }
            }
            for entry in fs::read_dir(&root)? {
                let entry = entry?;
                if entry
                    .file_name()
                    .to_string_lossy()
                    .split_once('-')
                    .is_some_and(|(n, name)| {
                        n.parse::<usize>().is_ok() && matches!(name, "part.abc" | "lego.flac")
                    })
                {
                    remember(entry.path())?;
                }
            }
        }
        Ok(())
    }
}
impl Outputs {
    #[cfg(any(test, feature = "ace-flash"))]
    pub fn library(&mut self, id: String) {
        if id.len() == 32
            && id.bytes().all(|b| b.is_ascii_hexdigit())
            && !self.library.contains(&id)
        {
            self.library.push(id);
        }
    }
    pub fn entries(&self, album: &Path) -> &[String] {
        self.sessions
            .get(album)
            .map_or(&[], |f| f.library.as_slice())
    }
    pub fn folders(&self, album: &Path) -> impl Iterator<Item = &PathBuf> {
        self.sessions.get(album).into_iter().flat_map(|s| &s.dirs)
    }
    pub fn abandon(&mut self) {
        // A failed worker without an output folder must never transfer an ID
        // to an unrelated comparison.
        self.pending.clear();
        self.library.clear();
    }
    pub fn created(&mut self, path: PathBuf) {
        self.pending.push(path);
    }
    pub fn finish(&mut self, album: &Path) -> io::Result<()> {
        let dirs = std::mem::take(&mut self.pending);
        let session = self.sessions.entry(album.to_owned()).or_default();
        session.library.append(&mut self.library);
        if dirs.is_empty() && !session.dirs.is_empty() {
            // A retry writes only the missing arrangement stages.
            return session.record(album, false);
        }
        for dir in dirs {
            session.record(&dir, false)?;
        }
        Ok(())
    }
    pub fn mix(&mut self, album: &Path, dir: &Path) -> io::Result<()> {
        self.sessions
            .entry(album.to_owned())
            .or_default()
            .record(dir, true)
    }
    pub fn count(&self, album: &Path) -> usize {
        self.sessions.get(album).map_or(0, |s| s.files.len())
    }
    pub fn clean(&mut self, album: &Path, open: Option<&Path>) -> Vec<PathBuf> {
        let Some(session) = self.sessions.remove(album) else {
            return vec![];
        };
        let protected = open.map(|p| p.canonicalize().unwrap_or_else(|_| p.to_owned()));
        let mut left = vec![];
        for (file, old) in session.files {
            if protected.as_ref() == Some(&file)
                || !stamp(&file).is_ok_and(|now| now == old)
                || fs::remove_file(&file).is_err()
            {
                left.push(file);
            }
        }
        // Only remove empty directories. In particular, keep user-added files.
        for dir in session.dirs.into_iter().rev() {
            if dir.canonicalize().is_ok_and(|p| p == dir)
                && dir.symlink_metadata().is_ok_and(|m| m.is_dir())
            {
                let _ = fs::remove_dir(dir);
            }
        }
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_created_candidates_and_mixes_are_removed() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let base = tmp.path();
        let mut ledger = Outputs::default();
        for name in ["flash", "lego", "auto", "user"] {
            let dir = base.join(name);
            fs::create_dir(&dir)?;
            fs::write(dir.join("added.amm"), b"draft")?;
        }
        let auto = base.join("auto");
        ledger.library("b".repeat(32));
        ledger.abandon();
        assert!(ledger.entries(&auto).is_empty());
        for name in ["flash", "lego", "auto"] {
            ledger.created(base.join(name));
        }
        ledger.library("a".repeat(32));
        ledger.library("bogus".into());
        ledger.finish(&auto)?;
        assert_eq!(ledger.entries(&auto), ["a".repeat(32)]);
        let mix = auto.join("Mix");
        fs::create_dir(&mix)?;
        fs::write(mix.join("mix.amm"), b"mix")?;
        ledger.mix(&auto, &mix)?;
        assert_eq!(ledger.count(&auto), 4);
        fs::write(auto.join("my.flac"), b"mine")?;
        fs::write(auto.join("added.amm"), b"edited")?;
        let open = base.join("flash/added.amm");
        assert_eq!(ledger.clean(&auto, Some(&open)).len(), 2);
        assert!(open.exists() && auto.join("added.amm").exists() && auto.join("my.flac").exists());
        assert!(
            !mix.exists() && !base.join("lego").exists() && base.join("user/added.amm").exists()
        );
        Ok(())
    }
}
