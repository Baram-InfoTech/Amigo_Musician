//! 규격 문서의 예제를 공개 판독기로 직접 연다. 별도의 예제 사본은 유지하지 않는다.
use amm_runtime::{bank::Bank, project::Project};
use anyhow::Result;
use std::{fs::File, io::Write, path::Path};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const SPEC: &str = include_str!("../../docs/amm-ami-format.md");

fn example(path: &Path, manifest: &str) -> Result<()> {
    // 문서의 설명이나 예제 순서가 바뀌어도 해당 매니페스트만 찾는다.
    let marker = format!("<!-- {manifest} -->\n```json\n");
    let json = SPEC
        .split_once(&marker)
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    let mut zip = ZipWriter::new(File::create(path)?);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Zstd);
    zip.start_file(manifest, options)?;
    zip.write_all(json.as_bytes())?;
    if manifest != "performance.json" {
        zip.start_file("samples/0.pcm", options)?;
        zip.write_all(&[0, 0, 0, 64, 0, 0, 0, 192])?;
    }
    zip.finish()?;
    Ok(())
}

#[test]
fn minimal_song_and_bank_decode_the_same_pcm() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let song = dir.path().join("minimal.amm");
    let bank = dir.path().join("minimal.ami");
    example(&song, "song.json")?;
    example(&bank, "instruments.json")?;
    let embedded = Project::open(&song)?;
    let mut imported = Project::empty();
    Bank::open(&bank)?.append(&mut imported)?;
    for project in [embedded, imported] {
        assert_eq!(project.samples.len(), 1);
        assert_eq!(&project.samples[0].pcm[..], &[0., 0.5, 0., -0.5]);
    }
    Ok(())
}

#[test]
fn linked_example_uses_the_documented_bank() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let song = dir.path().join("andante.amm");
    example(&song, "performance.json")?;
    assert!(Project::open(&song).is_err());
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/linked/first-light.ami"),
        dir.path().join("first-light.ami"),
    )?;
    let project = Project::open(&song)?;
    assert_eq!(project.tracks[0].notes[0].key, 69);
    assert!(!project.samples.is_empty());
    Ok(())
}
