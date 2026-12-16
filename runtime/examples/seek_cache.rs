//! 동일한 프로젝트의 지정 시점에서 5초의 스테레오 PCM을 비교한다.
//! cargo run -p amm-runtime --example seek_cache -- <mode> <directory> <file.amm> <seconds> ...
use amm_runtime::{Player, project::Project, spatial::Layout};
use anyhow::{Context, Result, ensure};
use std::{fs, path::PathBuf, time::Instant};

fn memory() -> String {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kib = |field: &str| {
        status
            .lines()
            .find_map(|line| line.strip_prefix(field))
            .and_then(|value| value.split_whitespace().next())
            .unwrap_or("-")
    };
    format!("{}/{}", kib("VmRSS:"), kib("VmHWM:"))
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().context("baseline | cold | warm")?;
    ensure!(
        matches!(mode.as_str(), "baseline" | "cold" | "warm"),
        "baseline | cold | warm"
    );
    let dir = PathBuf::from(args.next().context("측정용 폴더")?);
    let path = PathBuf::from(args.next().context("AMM 파일")?);
    let title = path.file_stem().context("곡 이름")?.to_string_lossy();
    ensure!(args.len() > 0, "측정 위치를 초 단위로 지정하세요.");
    fs::create_dir_all(&dir)?;
    let project = Project::open(&path)?;
    let mut p = Player::from_project(project, 48000, Layout::Stereo)?;
    if mode != "baseline" {
        let start = Instant::now();
        p.enable_seek_cache(amm_runtime::checkpoint::Cache::new(
            Some(dir.join("cache")),
            256 << 20,
        ));
        println!("index_ms={:.3}", start.elapsed().as_secs_f64() * 1000.);
    }
    println!(
        "{mode} {title} duration={:.3} rss/peak_KiB={}",
        p.duration_seconds(),
        memory()
    );
    for arg in args {
        let seconds: f64 = arg.parse()?;
        ensure!(
            seconds >= 0. && seconds + 5. < p.duration_seconds(),
            "구간이 곡 길이를 넘습니다."
        );
        let (mut lo, mut hi) = (0., p.end());
        for _ in 0..64 {
            let mid = (lo + hi) * 0.5;
            if p.score_seconds(mid) < seconds {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let start = Instant::now();
        p.seek(hi);
        let elapsed = start.elapsed();
        p.play();
        let mut pcm = vec![0f32; 48000 * 2 * 5];
        for chunk in pcm.chunks_mut(1024) {
            p.render(chunk);
        }
        p.pause();
        let data: &[u8] = bytemuck::cast_slice(&pcm);
        let file = dir.join(format!("{title}-{arg}.pcm"));
        if mode == "baseline" {
            fs::write(&file, data)?;
        }
        let reference = fs::read(&file)?;
        let changed = reference.iter().zip(data).filter(|(x, y)| x != y).count();
        let peak = pcm.iter().fold(0f32, |a, b| a.max(b.abs()));
        println!("{:?}", p.seek_cache_stats());
        println!(
            "sec={arg} beat={hi:.6} seek_ms={:.3} rss/peak_KiB={} peak={peak:.5} changed_bytes={changed}",
            elapsed.as_secs_f64() * 1000.,
            memory()
        );
        ensure!(peak > 0. && reference == data, "PCM 불일치 또는 무음");
    }
    Ok(())
}
