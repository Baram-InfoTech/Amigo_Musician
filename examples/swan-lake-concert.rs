//! Make the linked concert edition from the existing short-bow arrangement and render it.
use amm_runtime::{
    Player,
    bank::Bank,
    linked,
    project::{Action, MixParameter, Project, Trigger},
    spatial::Layout,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

fn arrange(source: &Path, bank: &Path, output: &Path) -> Result<()> {
    let old = Project::open(source)?;
    let names: Vec<_> = old
        .tracks
        .iter()
        .map(|t| old.patches[t.patch].name.clone())
        .collect();
    let mut p = Project::empty();
    p.title = format!("{} · 콘서트 편곡", old.title);
    p.bpm = old.bpm;
    p.tracks = old.tracks;
    p.controls = old.controls;
    drop(old.samples);
    drop(old.patches);
    let (_, count) = Bank::open(bank)?.append(&mut p)?;
    let ids: BTreeMap<_, _> = p.patches[..count]
        .iter()
        .enumerate()
        .map(|(i, v)| (v.name.clone(), i))
        .collect();
    let mut assigned = BTreeMap::new();
    for (i, (t, name)) in p.tracks.iter_mut().zip(names).enumerate() {
        t.patch = *ids.get(&name).context("missing desk")?;
        let changes: Vec<_> = p
            .controls
            .iter()
            .filter_map(|c| match &c.action {
                Action::Mix {
                    tracks,
                    parameter: MixParameter::Technique,
                    percent,
                    ..
                } if tracks.contains(&i) => Some((c.beat, percent.round() as u8)),
                _ => None,
            })
            .collect();
        for n in &mut t.notes {
            let bar = (n.at / 4.).floor() as usize + 1;
            let tech = changes
                .iter()
                .rev()
                .find(|(beat, _)| *beat <= n.at)
                .map_or(0, |v| v.1);
            // Keep the solo line, tremolo attacks, pizzicati and harp decay natural.
            let sustain = tech == 0
                && n.len >= 1.45
                && match t.name.as_str() {
                    "Violin II" | "Viola" => matches!(bar,19..=26|48..=52),
                    "Contrabass" => matches!(bar,19..=26|38..=45|52|64..=67),
                    _ => false,
                };
            let mut slot = if sustain {
                *ids.get(&format!("{name} · 짧은 반복"))
                    .context("missing sustain variant")?
            } else {
                t.patch
            };
            let playable = |id: usize| {
                p.patches[id].regions.iter().any(|r| {
                    r.technique == tech
                        && r.trigger == Trigger::Attack
                        && r.keys[0] <= n.key
                        && n.key <= r.keys[1]
                        && r.strength[0] <= n.strength
                        && n.strength <= r.strength[1]
                        && r.sequence[0] == 1
                })
            };
            if !playable(slot) {
                slot = match t.name.as_str() {
                    "Violin I" if n.key >= 88 => ids["플루트"],
                    "Tenor Trombone I" | "Tenor Trombone II" if n.key == 66 => ids["호른"],
                    _ => anyhow::bail!("uncovered {} bar {} key {}", t.name, bar, n.key),
                };
                ensure!(playable(slot), "unplayable substitute");
            }
            n.patch = (slot != t.patch).then_some(slot);
            if let Some(slot) = n.patch {
                *assigned
                    .entry((t.name.clone(), p.patches[slot].name.clone()))
                    .or_insert(0usize) += 1;
            }
        }
    }
    linked::save(&p, output, &[bank.to_owned()])?;
    for ((track, name), count) in assigned {
        println!("{track}: {name} ({count})");
    }
    Ok(())
}

fn render(path: &Path, wav: &Path) -> Result<()> {
    let mut player = Player::from_project(Project::open(path)?, 44100, Layout::Stereo)?;
    let duration = player.duration_seconds();
    let mut out = hound::WavWriter::create(
        wav,
        hound::WavSpec {
            channels: 2,
            sample_rate: 44100,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )?;
    let mut block = vec![0.; 2048 * 2];
    let mut frames = 0;
    player.play();
    while player.playing() {
        player.render(&mut block);
        for &s in &block {
            ensure!(s.is_finite(), "invalid PCM");
            out.write_sample(s)?;
        }
        frames += block.len() / 2;
        ensure!(frames as f64 / 44100. < duration + 20., "runaway tail");
    }
    out.finalize()?;
    println!(
        "{}: duration {duration:.3}, rendered {:.3} seconds",
        path.display(),
        frames as f64 / 44100.
    );
    Ok(())
}

fn main() -> Result<()> {
    let a: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    match a.as_slice() {
        [mode, source, bank, output] if mode == Path::new("arrange") => {
            arrange(source, bank, output)
        }
        [mode, song, wav] if mode == Path::new("render") => render(song, wav),
        _ => anyhow::bail!("arrange SOURCE.amm BANK.ami OUT.amm | render SONG.amm OUT.wav"),
    }
}
