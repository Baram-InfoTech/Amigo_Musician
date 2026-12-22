//! Disco Shark의 음표와 합성 악기를 그대로 사용해 장면 전환용 독립 AMM을 만든다.
//! 실행 예: cargo run -p amm-runtime --example adaptive_stage -- stage.amm
use amm_runtime::{
    project::Project,
    stage::{Clip, Scene},
};
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};

fn main() -> Result<()> {
    let destination = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .context("Specify a new .amm file")?,
    );
    ensure!(
        destination.extension().is_some_and(|e| e == "amm"),
        "Expected .amm"
    );
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../engines/Samples/DiscoShark.amm");
    let mut song = Project::open(&source)?;
    ensure!(
        song.tracks.len() == 9,
        "Expected the nine Disco Shark channels"
    );
    song.linked_banks.clear(); // 예제 런타임의 amm_open 하나로 열 수 있도록 AMI를 내장한다.
    song.title.push_str(" · Adaptive");
    song.song_info.scenes.clear();
    for (name, start) in [("Explore", 16.0), ("Battle", 128.0)] {
        let mut scene = Scene::new(name.into());
        scene.fade = 2.0;
        for track in 0..song.tracks.len() {
            let mut clip = Clip::range(track, start, 16.0);
            if name == "Explore" && track >= 5 {
                clip.gain = 0.2;
            }
            if name == "Battle" && track < 4 {
                clip.threshold = 0.6;
            }
            scene.clips.push(clip);
        }
        song.song_info.scenes.push(scene);
    }
    // 브라스와 클랩 한 마디를 반복 없이 현재 장면 위에 얹는다.
    let mut accent = Scene::new("Accent".into());
    for track in [0, 6] {
        let mut clip = Clip::range(track, 16.0, 4.0);
        clip.repeat = false;
        accent.clips.push(clip);
    }
    song.song_info.scenes.push(accent);
    let folder = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temp = tempfile::Builder::new()
        .suffix(".amm")
        .tempfile_in(folder)?
        .into_temp_path();
    song.save(&temp)?;
    temp.persist_noclobber(&destination)?;
    println!("{}", destination.display());
    Ok(())
}
