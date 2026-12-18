//! Validate and render an embedded AMM as 48 kHz stereo float PCM.
use amm_runtime::{Player, project::Project, spatial::Layout};
use anyhow::{Result, ensure};
use std::{
    env,
    fs::File,
    io::{BufWriter, Write},
    path::PathBuf,
};

#[allow(dead_code)] // Also compiled into the desktop arrangement worker.
fn main() -> Result<()> {
    run(env::args_os().skip(1))
}

pub fn run(input: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let args: Vec<_> = input.map(PathBuf::from).collect();
    let [song, pcm] = args.as_slice() else {
        anyhow::bail!("render_arrangement SONG.amm OUTPUT.f32");
    };
    let project = Project::open(song)?;
    project.validate()?;
    ensure!(
        !project.samples.is_empty() && project.linked_banks.is_empty(),
        "Expected embedded instruments"
    );
    let mut out = BufWriter::new(File::create_new(pcm)?);
    let mut player = Player::from_project(project, 48000, Layout::Stereo)?;
    player.play();
    let mut block = [0f32; 1920];
    while player.playing() {
        player.render(&mut block);
        ensure!(block.iter().all(|v| v.is_finite()), "non-finite PCM");
        out.write_all(bytemuck::cast_slice(&block))?;
    }
    out.flush()?;
    Ok(())
}
