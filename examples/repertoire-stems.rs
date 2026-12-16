//! Render complementary orchestral groups at the same faders, tempo and start time.
use amm_runtime::{Player, bank::BankCatalog, linked, project::Project, spatial::Layout};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    fs::File,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Window {
    name: String,
    beat: f64,
    seconds: f64,
    desks: Vec<String>,
}

// During editing load only the referenced presets, with the same native hash check.
fn load(song: &Path) -> Result<Project> {
    let refs = linked::requirements(File::open(song)?)?;
    if refs.is_empty() {
        return Project::open(song);
    }
    let mut banks = BTreeMap::<_, BTreeSet<_>>::new();
    for r in &refs {
        banks.entry(&r.bank).or_default().insert(&r.name);
    }
    let mut library = linked::Library::default();
    for (hint, names) in banks {
        let path = song.parent().context("song directory")?.join(hint);
        let mut catalog = BankCatalog::open(&path)?;
        let selected: Vec<_> = catalog
            .instruments()
            .map(|p| names.contains(&p.name))
            .collect();
        library.add(catalog.read_selected(&selected)?)?;
    }
    library.read(File::open(song)?)
}

fn main() -> Result<()> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [song, windows, out] = args.as_slice() else {
        anyhow::bail!("repertoire-stems SONG.amm WINDOWS.json DIRECTORY");
    };
    let project = load(song)?;
    let jobs: Vec<Window> = serde_json::from_slice(&fs::read(windows)?)?;
    fs::create_dir_all(out)?;
    let rate = 24000;
    let mut buffer = vec![0.; 2048 * 2];
    for job in jobs {
        ensure!(job.beat >= 0. && job.seconds > 0.);
        for part in ["focus", "rest", "mix"] {
            let mut p = project.clone();
            for name in &job.desks {
                ensure!(
                    p.tracks.iter().any(|t| t.name == *name),
                    "unknown desk {name}"
                );
            }
            for t in &mut p.tracks {
                let featured = job.desks.contains(&t.name);
                t.mute |= part == "focus" && !featured || part == "rest" && featured;
            }
            let mut player = Player::from_project(p, rate, Layout::Stereo)?;
            player.seek(job.beat);
            let start = player.elapsed_seconds();
            player.seek((job.beat - 16.).max(0.));
            let mut warm = ((start - player.elapsed_seconds()) * rate as f64).round() as usize;
            player.play();
            while warm > 0 {
                let count = warm.min(buffer.len() / 2);
                player.render(&mut buffer[..count * 2]);
                warm -= count;
            }
            let mut wav = hound::WavWriter::create(
                out.join(format!("{}-{part}.wav", job.name)),
                hound::WavSpec {
                    channels: 2,
                    sample_rate: rate,
                    bits_per_sample: 32,
                    sample_format: hound::SampleFormat::Float,
                },
            )?;
            let mut left = (job.seconds * rate as f64).round() as usize;
            while left > 0 {
                let n = left.min(buffer.len() / 2);
                player.render(&mut buffer[..2 * n]);
                for &v in &buffer[..2 * n] {
                    ensure!(v.is_finite());
                    wav.write_sample(v)?;
                }
                left -= n;
            }
            wav.finalize()?;
        }
    }
    Ok(())
}
