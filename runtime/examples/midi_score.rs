//! 캐럴 편곡에 쓰는 편집용 악보를 뮤지션과 동일한 MIDI 가져오기로 추출한다.
use anyhow::{Context, Result};
use std::{
    env, fs,
    io::{BufWriter, Write},
    path::PathBuf,
};

#[allow(dead_code)] // Also compiled into the desktop arrangement worker.
fn main() -> Result<()> {
    run(env::args_os().skip(1))
}

pub fn run(input: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let mut args = input;
    let output = PathBuf::from(
        args.next()
            .context("사용법: midi_score 출력폴더 입력.mid …")?,
    );
    fs::create_dir_all(&output)?;
    for input in args.map(PathBuf::from) {
        let sequence = amm_runtime::midi::read(&fs::read(&input)?, true)
            .with_context(|| input.display().to_string())?;
        let file = output
            .join(input.file_name().context("입력 파일 이름 없음")?)
            .with_extension("json");
        let mut writer = BufWriter::new(fs::File::create(file)?);
        serde_json::to_writer(&mut writer, &sequence.project)?;
        writer.flush()?;
    }
    Ok(())
}
