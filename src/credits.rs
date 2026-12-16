//! 제품군이 함께 배포하는 고지 원문. 요청한 항목만 압축 해제한다.
use std::io::{Cursor, Read};

pub const CATALOG: &str = include_str!(concat!(env!("OUT_DIR"), "/catalog.json"));
const ARCHIVE: &[u8] = include_bytes!("../android/assets/about/notices.zip");

pub fn notice(entry: &str) -> anyhow::Result<String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(ARCHIVE))?;
    let mut text = String::new();
    archive.by_name(entry)?.read_to_string(&mut text)?;
    Ok(text)
}
