//! 배포할 AMM을 외부 뱅크 없이 열고 실제 스피커 배열에서 채널 출력을 확인한다.
use amm_runtime::{Player, project::Project, spatial::Layout};
use anyhow::{Result, ensure};
use std::path::PathBuf;

fn main() -> Result<()> {
    let mut count = 0;
    for path in std::env::args_os().skip(1).map(PathBuf::from) {
        let project = Project::open(&path)?;
        ensure!(project.linked_banks.is_empty() && !project.samples.is_empty());
        ensure!(
            project
                .tracks
                .iter()
                .all(|t| t.position.is_some() && !t.notes.is_empty())
        );
        let mut player = Player::from_project(project, 24000, Layout::Surround71)?;
        let mut pcm = vec![0f32; 8 * 1200];
        let mut peaks = [0f32; 8];
        player.play();
        for _ in 0..320 {
            player.render(&mut pcm);
            for frame in pcm.as_chunks::<8>().0 {
                for (peak, x) in peaks.iter_mut().zip(frame) {
                    ensure!(x.is_finite() && x.abs() <= 1.);
                    *peak = peak.max(x.abs());
                }
            }
        }
        ensure!(
            peaks[0] > 1e-5 && peaks[1] > 1e-5,
            "front channels: {peaks:?}"
        );
        println!("{}: {peaks:.4?}", path.display());
        count += 1;
    }
    ensure!(count > 0, "expected one or more standalone AMM files");
    Ok(())
}
