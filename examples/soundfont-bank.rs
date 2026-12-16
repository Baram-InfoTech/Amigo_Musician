//! Export every preset through the same SoundFont importer as the desktop app.
use amm_runtime::{bank, project};
use anyhow::{Context, Result, ensure};
use std::path::PathBuf;
#[allow(dead_code)]
#[path = "../src/file_types.rs"]
mod file_types;
#[allow(dead_code)]
#[path = "../src/audio_export/mp3/tables.rs"]
mod mp3_tables;
// 일괄 변환은 데스크톱 파일 선택기와 일반 오디오 디코더를 사용하지 않는다.
#[allow(dead_code)]
#[path = "../src/sample_import.rs"]
mod sample_import;
#[allow(dead_code)]
#[path = "../src/soundfont.rs"]
mod soundfont;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let input = args
        .next()
        .context("usage: soundfont-bank SOURCE.sf2 OUTPUT.ami")?;
    let output = args.next().context("missing output AMI")?;
    ensure!(
        args.next().is_none() && input != output && !output.exists(),
        "choose a new output file"
    );
    let mut catalog = soundfont::Catalog::open(&input)?;
    let count = catalog.names().count();
    catalog.read_selected(&vec![true; count])?.save(&output)?;
    println!("{} presets: {}", count, output.display());
    Ok(())
}
