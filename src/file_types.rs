//! 파일 연결과 뮤지션의 가져오기는 같은 확장자 목록을 사용한다.
use std::path::Path;

const CATALOG: &str = include_str!("../packaging/file-types.tsv");

fn entries() -> impl Iterator<Item = (&'static str, &'static str)> {
    CATALOG
        .lines()
        .filter(|line| {
            !line.starts_with('#')
                && (cfg!(feature = "legacy-system-codecs") || !line.starts_with("legacy-sample"))
        })
        .flat_map(|line| {
            let mut fields = line.split_whitespace();
            let group = fields.next().unwrap_or_default();
            let group = if group == "legacy-sample" {
                "sample"
            } else {
                group
            };
            fields.next(); // 운영체제의 MIME 형식
            fields.map(move |ext| (group, ext))
        })
}

pub fn extensions(groups: &[&str]) -> Vec<&'static str> {
    entries()
        .filter_map(|(g, ext)| groups.contains(&g).then_some(ext))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Import {
    Song,
    Tracker,
    Instrument,
    Sample,
}

pub fn recognized(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| entries().any(|(_, e)| ext.eq_ignore_ascii_case(e)))
}

pub fn musician(path: &Path) -> Option<Import> {
    let ext = path.extension()?.to_str()?;
    match entries().find(|(_, e)| ext.eq_ignore_ascii_case(e))?.0 {
        "project" | "midi" | "score" => Some(Import::Song),
        "tracker" => Some(Import::Tracker),
        "bank" | "soundfont" | "instrument" => Some(Import::Instrument),
        "sample" => Some(Import::Sample),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_files_to_the_matching_importer() {
        for (name, kind) in [
            ("곡.AMM", Import::Song),
            ("a.musicxml", Import::Song),
            ("a.WaV", Import::Sample),
            ("b.SF3", Import::Instrument),
            ("a.sfz", Import::Instrument),
            ("a.ami", Import::Instrument),
            ("a.IT", Import::Tracker),
        ] {
            assert_eq!(musician(Path::new(name)), Some(kind));
        }
        for ext in ["wma", "dts", "amr", "awb"] {
            assert_eq!(
                musician(Path::new(&format!("x.{ext}"))).is_some(),
                cfg!(feature = "legacy-system-codecs")
            );
        }
        for file in ["a.AAC", "a.adts", "a.ac3", "a.eac3"] {
            assert!(!recognized(Path::new(file)));
        }
        assert_eq!(musician(Path::new("player-only.mptm")), None);
        assert_eq!(musician(Path::new("image.png")), None);
    }
}
