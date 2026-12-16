//! 반복 탐색의 비용과 실제 곡의 첫 30초 PCM을 같은 실행 파일로 측정한다.
//! cargo run -p amm-runtime --example seek_profile -- examples/first-light.amm
use amm_runtime::{
    Player,
    project::{Family, Note, Project},
    spatial::Layout,
};
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::{hint::black_box, path::Path, time::Instant};

fn main() -> Result<()> {
    // 음원 디코딩 시간과 분리하기 위해 동일 간격으로 10만 음표를 만든다.
    let mut song = Project::empty();
    let patch = song.add("pulse", 48000, vec![8000; 128], 60, Family::Keys);
    let track = song.track("pulse", patch);
    song.tracks[track].notes = (0..100_000)
        .map(|i| Note {
            at: i as f64 * 0.25,
            len: 0.125,
            strength: 0.8,
            key: 60,
            patch: None,
            articulation: None,
            pitch_curve: None,
        })
        .collect();
    let mut player = Player::from_project(song, 48000, Layout::Stereo)?;
    let mut times = [0u128; 7];
    for elapsed in &mut times {
        let start = Instant::now();
        for i in 1..=256 {
            player.seek(black_box((i * 7919 % 99999) as f64 * 0.25));
            black_box(player.position());
        }
        *elapsed = start.elapsed().as_nanos();
    }
    times.sort_unstable();
    println!("100000 notes, 256 seeks, median_ns={}", times[3]);
    for path in std::env::args().skip(1) {
        let mut song =
            Player::from_project(Project::open(Path::new(&path))?, 48000, Layout::Stereo)?;
        let mut digest = Sha256::new();
        let mut block = [0f32; 960];
        song.play();
        let mut blocks = 0;
        // 10ms 단위로 마지막 블록의 무음까지 해시한다. 같은 호스트에서 전후를 비교한다.
        while song.playing() && blocks < 3000 {
            song.render(&mut block);
            digest.update(bytemuck::cast_slice::<f32, u8>(&block));
            blocks += 1;
        }
        println!("{path} {blocks} blocks {:x}", digest.finalize());
    }
    Ok(())
}
