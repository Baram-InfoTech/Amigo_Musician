//! 공식 목록은 프로그램에 내장한다. 사용자가 연 로컬 목록은 URL이나 실행 파일을 가리킬 수 없다.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::LazyLock,
};

pub(super) static OFFICIAL: LazyLock<Vec<Item>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("official.json")).expect("embedded Amigo catalog")
});

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub(super) struct Item {
    pub file: PathBuf,
    pub title: String,
    pub size: u64,
    pub details: String,
    pub source: String,
    pub terms: String,
    pub sha256: String,
    pub requires: Vec<String>,
}

pub(super) fn kind(path: &Path) -> &'static str {
    match path.extension().and_then(|s| s.to_str()) {
        Some(s) if s.eq_ignore_ascii_case("ami") => "AMI",
        Some(s) if s.eq_ignore_ascii_case("amm") => "AMM",
        Some(s) if s.eq_ignore_ascii_case("aml") => "AML",
        _ => "",
    }
}

fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut io::BufReader::new(File::open(path)?), &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

fn regular(path: &Path) -> Result<u64> {
    let info = fs::symlink_metadata(path)?;
    ensure!(info.is_file(), "Not a regular file: {}", path.display());
    Ok(info.len())
}

fn verify(path: &Path, expected: &Item) -> Result<()> {
    ensure!(
        regular(path)? == expected.size && digest(path)? == expected.sha256,
        "SHA-256 · {}",
        path.display()
    );
    Ok(())
}

fn plain(name: &str) -> bool {
    !name.starts_with('.') && !name.contains(['/', '\\', ':']) && !kind(Path::new(name)).is_empty()
}

#[derive(Deserialize)]
struct Playlist {
    version: u32,
    paths: Vec<String>,
}
#[derive(Deserialize)]
struct Link {
    bank: String,
}
#[derive(Deserialize, Default)]
struct Info {
    #[serde(default)]
    composer: String,
}
#[derive(Deserialize)]
struct Score {
    #[serde(deserialize_with = "amm_runtime::archive::read_version")]
    version: u32,
    title: String,
    bpm: f64,
    #[serde(default)]
    song_info: Option<Info>,
    #[serde(default)]
    instruments: Vec<Link>,
}

fn small_text(path: &Path) -> Result<String> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    let mut s = String::new();
    File::open(path)?.take(LIMIT + 1).read_to_string(&mut s)?;
    ensure!(s.len() as u64 <= LIMIT, "4 MiB");
    Ok(s.trim_start_matches('\u{feff}').to_owned())
}

fn inspect(path: &Path) -> Result<Item> {
    let mut item = Item {
        size: regular(path)?,
        file: path.to_owned(),
        title: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        ..Default::default()
    };
    // 오디오는 디코딩하지 않고 공유할 때 필요한 의존성과 검색용 정보만 읽는다.
    match kind(path) {
        "AMI" => {
            let bank = crate::bank::BankCatalog::open(path)?;
            item.details = bank
                .instruments()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
        }
        "AMM" => {
            let mut zip = zip::ZipArchive::new(File::open(path)?)?;
            let linked = zip.index_for_name("performance.json").is_some();
            ensure!(linked != zip.index_for_name("song.json").is_some(), "AMM");
            let s: Score = amm_runtime::archive::read_manifest(
                &mut zip,
                if linked {
                    "performance.json"
                } else {
                    "song.json"
                },
            )?;
            ensure!(s.version == amm_runtime::archive::FORMAT_VERSION, "AMM");
            if !s.title.is_empty() {
                item.title = s.title;
            }
            item.details = format!(
                "{} BPM · {}",
                s.bpm,
                s.song_info.unwrap_or_default().composer
            );
            if linked {
                item.requires = s.instruments.into_iter().map(|link| link.bank).collect();
            }
        }
        "AML" => {
            let s = small_text(path)?;
            let list: Playlist = serde_json::from_str(&s).or_else(|_| json5::from_str(&s))?;
            ensure!(
                list.version == 1
                    && list
                        .paths
                        .iter()
                        .all(|p| !p.is_empty() && kind(Path::new(p)) != "AML"),
                "AML"
            );
            item.details = format!("{} ♫", list.paths.len());
            item.requires = list.paths;
        }
        _ => anyhow::bail!("AMI / AMM / AML"),
    }
    let mut seen = HashSet::new();
    item.requires.retain(|s| seen.insert(s.clone()));
    Ok(item)
}

impl Item {
    pub fn official(&self) -> bool {
        self.file.is_relative()
    }
    pub fn local_path(&self, root: &Path) -> PathBuf {
        if self.official() {
            root.join(&self.file)
        } else {
            self.file.clone()
        }
    }
    fn dependencies(&self) -> Result<Vec<PathBuf>> {
        let target = match kind(&self.file) {
            "AML" => "AMM",
            "AMM" => "AMI",
            _ => "",
        };
        self.requires
            .iter()
            .map(|name| {
                ensure!(
                    plain(name) && kind(Path::new(name)) == target,
                    "AMM / AMI · {name}"
                );
                Ok(self.file.with_file_name(name))
            })
            .collect()
    }
    pub fn bundle(&self) -> Result<Vec<&'static Item>> {
        self.collect(|path| OFFICIAL.iter().find(|r| r.file == path))
    }

    /// 미리 표시한 파일만 내보내기 위해 현재 색인에 있는 항목만 허용한다.
    /// 파일 내부에서 발견한 임의의 경로를 따라가지 않는다.
    pub fn plan<'a>(&self, index: &'a BTreeMap<PathBuf, Item>) -> Result<Vec<&'a Item>> {
        if self.official() {
            return self.bundle();
        }
        self.collect(|path| index.get(path))
    }

    fn collect<'a>(&self, lookup: impl Fn(&Path) -> Option<&'a Item>) -> Result<Vec<&'a Item>> {
        let mut out = Vec::new();
        let mut stack = vec![self.file.clone()];
        let mut seen = HashSet::new();
        while let Some(file) = stack.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let row = lookup(&file).with_context(|| file.display().to_string())?;
            stack.extend(row.dependencies()?);
            out.push(row);
        }
        out.reverse();
        Ok(out)
    }
}

// URL은 배포 시 고정된 항목에서만 만든다. curl 설정과 URL 패턴 확장은 무시한다.
fn fetch(row: &Item, tmp: &Path) -> Result<()> {
    let url = format!(
        "https://raw.githubusercontent.com/Baram-InfoTech/Amigo_Musician/main/{}",
        row.file.to_str().context("UTF-8")?
    );
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").context("SystemRoot")?)
                .join("System32/curl.exe"),
        );
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("curl");
    let result = cmd
        .args([
            "-q",
            "-fsS",
            "--globoff",
            "--proto",
            "=https",
            "--connect-timeout",
            "12",
            "--max-time",
            "300",
            "--max-filesize",
        ])
        .arg(row.size.to_string())
        .arg("-o")
        .arg(tmp)
        .arg(url)
        .output()?;
    ensure!(
        result.status.success(),
        "GitHub · {}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

fn cache_file(
    row: &Item,
    root: &Path,
    download: impl FnOnce(&Item, &Path) -> Result<()>,
) -> Result<()> {
    let dest = row.local_path(root);
    if dest.try_exists()? {
        return verify(&dest, row);
    }
    let dir = dest.parent().context("cache")?;
    fs::create_dir_all(dir)?;
    ensure!(
        dir.canonicalize()?.starts_with(root.canonicalize()?),
        "cache"
    );
    let tmp = tempfile::NamedTempFile::new_in(dir)?;
    download(row, tmp.path())?;
    verify(tmp.path(), row)?;
    tmp.persist_noclobber(dest)?;
    Ok(())
}

pub(super) fn fetch_all(row: &Item, root: &Path, download: bool) -> Result<PathBuf> {
    let group = row.bundle()?;
    for (i, entry) in group.iter().enumerate() {
        if download {
            cache_file(entry, root, fetch)?;
        } else {
            verify(&entry.local_path(root), entry)?;
        }
        amm_runtime::progress::report(i as u64 + 1, group.len() as u64);
    }
    Ok(row.local_path(root))
}

#[derive(Deserialize, Serialize)]
struct Catalog {
    version: u8,
    items: Vec<Item>,
}

fn read_catalog(path: &Path) -> Result<Vec<Item>> {
    let root = path.parent().context("catalog")?;
    let data = small_text(path)?;
    let list: Catalog = serde_json::from_str(&data).or_else(|_| json5::from_str(&data))?;
    ensure!(
        list.version == 1 && !list.items.is_empty() && list.items.len() <= 4096,
        "catalog"
    );
    let names: HashSet<_> = list.items.iter().map(|row| row.file.clone()).collect();
    ensure!(names.len() == list.items.len(), "catalog");
    let mut out = Vec::new();
    for entry in list.items {
        ensure!(plain(entry.file.to_str().context("UTF-8")?), "catalog");
        let file = root.join(&entry.file);
        verify(&file, &entry)?;
        let mut item = inspect(&file)?;
        ensure!(
            item.dependencies()?
                .iter()
                .all(|f| names.contains(Path::new(f.file_name().unwrap()))),
            "catalog"
        );
        item.source = entry.source;
        item.terms = entry.terms;
        item.sha256 = entry.sha256;
        out.push(item);
    }
    Ok(out)
}

pub(super) fn scan(paths: Vec<PathBuf>) -> Result<(Vec<Item>, Vec<String>)> {
    let mut files = vec![];
    for p in paths {
        if p.is_dir() {
            // 한 폴더만 읽고 하위 폴더와 심볼릭 링크는 따라가지 않는다.
            for child in fs::read_dir(&p)? {
                let entry = child?;
                if entry.file_type()?.is_file() && !kind(&entry.path()).is_empty() {
                    files.push(entry.path());
                }
            }
        } else {
            files.push(p);
        }
    }
    let mut rows = vec![];
    let mut errors = vec![];
    for (i, p) in files.iter().enumerate() {
        let read = || -> Result<Vec<Item>> {
            let file = p.canonicalize()?;
            if file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                read_catalog(&file)
            } else {
                Ok(vec![inspect(&file)?])
            }
        };
        match read() {
            Ok(items) => rows.extend(items),
            Err(e) => errors.push(format!("{} · {e}", p.display())),
        }
        amm_runtime::progress::report(i as u64 + 1, files.len() as u64);
    }
    Ok((rows, errors))
}

// 복사하는 동안 원본이 바뀌더라도 완성된 폴더 안에 승인하지 않은 링크가 남지 않도록
// 복사 후 다시 읽은 메타데이터로 의존성과 체크섬을 확인한다.
pub(super) fn share(
    files: &[Item],
    cache: &Path,
    dest: &Path,
    source: String,
    terms: String,
) -> Result<PathBuf> {
    ensure!(
        !files.is_empty()
            && files.len() <= 4096
            && !source.trim().is_empty()
            && !terms.trim().is_empty(),
        "source / terms"
    );
    let folder = tempfile::Builder::new().prefix("Amigo-").tempdir_in(dest)?;
    let mut items = vec![];
    for (i, row) in files.iter().enumerate() {
        let name = row.file.file_name().context("filename")?;
        ensure!(plain(name.to_str().context("UTF-8")?), "filename");
        let path = folder.path().join(name);
        let src = row.local_path(cache);
        regular(&src)?;
        let mut output = File::create_new(&path)?;
        io::copy(&mut File::open(src)?, &mut output)?;
        drop(output);
        if !row.sha256.is_empty() {
            verify(&path, row)?;
        }
        let mut item = inspect(&path)?;
        item.file = PathBuf::from(name);
        item.sha256 = if row.sha256.is_empty() {
            digest(&path)?
        } else {
            row.sha256.clone()
        };
        item.source = source.clone();
        item.terms = terms.clone();
        items.push(item);
        amm_runtime::progress::report(i as u64 + 1, files.len() as u64);
    }
    let list = Catalog { version: 1, items };
    let catalog = folder.path().join("catalog.json");
    let mut index = File::create_new(&catalog)?;
    serde_json::to_writer_pretty(&mut index, &list)?;
    index.flush()?;
    read_catalog(&catalog)?;
    Ok(folder.keep())
}

pub(super) fn checked_local(item: &Item, group: Result<Vec<Item>>) -> Result<PathBuf> {
    if !item.sha256.is_empty() {
        for row in group? {
            ensure!(!row.sha256.is_empty(), "SHA-256");
            local(&row)?;
        }
        Ok(item.file.clone())
    } else {
        local(item)
    }
}

pub(super) fn local(item: &Item) -> Result<PathBuf> {
    ensure!(item.file.is_absolute(), "catalog");
    if !item.sha256.is_empty() {
        verify(&item.file, item)?;
    } else {
        regular(&item.file)?;
    }
    Ok(item.file.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approved_catalog_dependency_closure_and_offline_hashes() -> Result<()> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        // 배포판의 소스 패키지에는 샘플이 없다. 전체 체크아웃에서만 PCM 파일을 대조한다.
        for item in OFFICIAL.iter() {
            assert!(!item.title.is_empty());
            assert!(
                item.official()
                    && item
                        .file
                        .components()
                        .all(|p| matches!(p, std::path::Component::Normal(_)))
            );
            let bundle = item.bundle()?;
            assert_eq!(&bundle.last().unwrap().file, &item.file);
            if repo.join("samples/modules").is_dir() {
                let file = fetch_all(item, repo, false)?;
                assert_eq!(inspect(&file)?.requires, item.requires);
            }
        }
        let playlist = OFFICIAL.iter().find(|i| kind(&i.file) == "AML").unwrap();
        assert!(playlist.bundle()?.len() > 1);
        Ok(())
    }

    #[test]
    fn bad_download_is_not_installed_or_overwritten() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let row = Item {
            file: "test/test.amm".into(),
            sha256: format!("{:x}", Sha256::digest(b"ABC")),
            size: 3,
            ..Default::default()
        };
        let dest = row.local_path(temp.path());
        assert!(cache_file(&row, temp.path(), |_, p| Ok(fs::write(p, b"ABD")?)).is_err());
        assert!(!dest.exists());
        cache_file(&row, temp.path(), |_, p| Ok(fs::write(p, b"ABC")?))?;
        cache_file(&row, temp.path(), |_, _| panic!("offline hit"))?;
        fs::write(&dest, b"xyz")?;
        assert!(cache_file(&row, temp.path(), |_, _| panic!("do not overwrite")).is_err());
        assert_eq!(fs::read(dest)?, b"xyz");
        Ok(())
    }

    #[test]
    fn local_share_is_relative_checked_and_requires_permission() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let ami = temp.path().join("드럼.ami");
        fs::write(
            &ami,
            include_bytes!("../../android/assets/sounds/drums.ami"),
        )?;
        let entries = [inspect(&ami)?];
        assert!(
            share(
                &entries,
                temp.path(),
                temp.path(),
                "x".into(),
                String::new()
            )
            .is_err()
        );
        let dir = share(&entries, temp.path(), temp.path(), "A".into(), "B".into())?;
        let catalog = dir.join("catalog.json");
        let json = fs::read_to_string(&catalog)?;
        assert!(!json.contains(temp.path().to_str().unwrap()));
        let (rows, errors) = scan(vec![catalog.clone()])?;
        assert!(errors.is_empty());
        assert_eq!(rows[0].terms, "B");
        assert!(!rows[0].details.is_empty());
        local(&rows[0])?;
        fs::write(dir.join("드럼.ami"), "X")?;
        assert!(local(&rows[0]).is_err());
        assert!(read_catalog(&catalog).is_err());
        fs::write(&catalog, json.replace("드럼.ami", "../드럼.ami"))?;
        assert!(read_catalog(&catalog).is_err());
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn linked_export_checks_transitive_hashes_and_rejects_external_files() -> Result<()> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("engines/Samples");
    if !source.join("ArcadeBand.ami").is_file() {
        return Ok(());
    }
    let temp = tempfile::tempdir()?;
    for file in ["DiscoShark.amm", "ArcadeBand.ami"] {
        fs::copy(source.join(file), temp.path().join(file))?;
    }
    let playlist = temp.path().join("mix.aml");
    fs::write(&playlist, r#"{"version":1,"paths":["DiscoShark.amm"]}"#)?;
    let (items, errors) = scan(vec![temp.path().to_owned()])?;
    assert!(errors.is_empty());
    let index: BTreeMap<_, _> = items.into_iter().map(|i| (i.file.clone(), i)).collect();
    let files: Vec<_> = index[&playlist]
        .plan(&index)?
        .into_iter()
        .cloned()
        .collect();
    assert_eq!(files.len(), 3);
    let share_dir = share(
        &files,
        temp.path(),
        temp.path(),
        "test".into(),
        "CC0".into(),
    )?;
    let rows = read_catalog(&share_dir.join("catalog.json"))?;
    let item = rows.iter().find(|r| kind(&r.file) == "AML").unwrap();
    checked_local(item, Ok(rows.clone()))?;
    fs::write(share_dir.join("ArcadeBand.ami"), "changed")?;
    assert!(checked_local(item, Ok(rows.clone())).is_err());
    fs::write(playlist, r#"{"version":1,"paths":["../outside.amm"]}"#)?;
    assert!(share(&files, temp.path(), temp.path(), "a".into(), "b".into()).is_err());
    Ok(())
}
