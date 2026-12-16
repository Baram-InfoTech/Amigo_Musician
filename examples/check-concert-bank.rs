//! Reload an authored AMI, verify all playable roots and audition the short-loop versions.
use amm_runtime::{
    bank::Bank,
    linked::Library,
    mixer::{Mixer, Sound},
    performance::{NoteInput, Performance},
    project::{MixParameter, PlayMode, Project, Region, Trigger},
    spatial::Layout,
};
use anyhow::{Context, Result, ensure};
use std::{collections::HashSet, path::PathBuf, sync::mpsc};

const RATE: u32 = 22050;

fn audition(p: &Project, root: usize, region: &Region, hold: usize) -> Result<Vec<[f32; 2]>> {
    let mut mixer = Mixer::with_output(RATE, Layout::Stereo);
    let (tx, rx) = mpsc::channel();
    let mut play = Performance::default();
    let key = p.patches[region.target]
        .root
        .clamp(region.keys[0], region.keys[1]);
    let strength = 0.8f32.clamp(region.strength[0], region.strength[1]);
    play.control(
        &[0],
        MixParameter::Technique,
        f32::from(region.technique),
        &tx,
    );
    play.on(p, NoteInput::routed(1, 0, root, key, strength), &tx);
    mixer.apply(rx.try_iter());
    let mut data = Vec::new();
    mixer.render(hold, |_, v| data.push(v));
    play.off(1, &tx);
    mixer.apply(rx.try_iter());
    mixer.render(RATE as usize / 2, |_, v| data.push(v));
    ensure!(
        data.iter().flatten().all(|s| s.is_finite()),
        "non-finite render"
    );
    Ok(data)
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let path = args.next().context("expected AMI and output WAV")?;
    let output = args.next().context("expected output WAV")?;
    let mut p = Project::empty();
    let (_, count) = Bank::open(&path)?.append(&mut p)?;
    let mut library = Library::default();
    library.add(Bank::collect(&p, &(0..count).collect::<Vec<_>>())?)?;
    let hashes: Vec<_> = library
        .instruments()
        .map(|(hash, _)| hash.to_owned())
        .collect();
    for h in &hashes {
        library.assign(0, Some(h))?;
    }
    drop(library);
    let mut wav = hound::WavWriter::create(
        output,
        hound::WavSpec {
            channels: 2,
            sample_rate: RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    let mut loops = HashSet::new();
    for (id, root) in p.patches[..count].iter().enumerate() {
        let original = root
            .name
            .strip_suffix(" · 짧은 반복")
            .map(|name| {
                p.patches[..count]
                    .iter()
                    .position(|p| p.name == name)
                    .context("missing original")
            })
            .transpose()?;
        let mut candidates = Vec::new();
        let direct = [Region::new(id)];
        let regions = if root.regions.is_empty() {
            &direct[..]
        } else {
            &root.regions
        };
        let original_direct = [Region::new(original.unwrap_or(id))];
        for (j, r) in regions.iter().enumerate() {
            if let Some(src) = original {
                let old = if p.patches[src].regions.is_empty() {
                    &original_direct[j]
                } else {
                    &p.patches[src].regions[j]
                };
                ensure!(
                    r.keys == old.keys
                        && r.strength == old.strength
                        && r.sequence == old.sequence
                        && r.technique == old.technique
                        && p.patches[r.target].sample == p.patches[old.target].sample,
                    "sample mapping changed"
                );
                if old.target == r.target {
                    continue;
                }
                let v = &p.patches[r.target];
                ensure!(
                    v.mode == PlayMode::Loop
                        && v.crossfade > 0
                        && v.points[1] < v.points[2]
                        && v.points[2] <= p.samples[v.sample].frames(),
                    "invalid loop"
                );
                if loops.insert(r.target) {
                    // Render beyond the seam, excluding the shared reverb return.
                    let mut leaf = v.clone();
                    leaf.tone = root.tone.or(leaf.tone);
                    leaf.soundfont = root.soundfont.clone().or(leaf.soundfont);
                    if let Some(sf) = &mut leaf.soundfont {
                        sf.chorus = 0;
                        sf.reverb = 0;
                    }
                    let elapsed =
                        (v.points[2] - v.points[0]) as f64 / f64::from(p.samples[v.sample].rate);
                    let mut mixer = Mixer::with_output(RATE, Layout::Stereo);
                    mixer.apply([Sound::On(Box::new(amm_runtime::mixer::NoteOn {
                        member: None,
                        identity: (id, v.root),
                        pitch_curve: None,
                        articulation: None,
                        id: 1,
                        channel: Some(0),
                        patch_id: r.target,
                        patch: leaf,
                        sample: p.samples[v.sample].clone(),
                        key: v.root,
                        velocity: 0.8,
                    }))]);
                    mixer.render(((elapsed + 0.2) * f64::from(RATE)) as usize, |_, _| {});
                    let mut peak = 0f32;
                    mixer.render(2048, |_, v| peak = peak.max(v[0].abs()).max(v[1].abs()));
                    ensure!(peak > 1e-8, "inaudible sustain: {}", v.name);
                }
            }
            if r.sequence[0] == 1 && matches!(r.trigger, Trigger::Attack | Trigger::First) {
                candidates.push(r);
            }
        }
        candidates.sort_by_key(|r| (r.technique, 60u8.abs_diff(p.patches[r.target].root)));
        let mut sounded = false;
        for r in candidates {
            let hold = if original.is_some() {
                RATE as usize * 4
            } else {
                RATE as usize / 2
            };
            let audio = audition(&p, id, r, hold)?;
            if audio.iter().flatten().all(|s| s.abs() < 1e-7) {
                continue;
            }
            if let Some(src) = original {
                let old = audition(&p, src, r, hold)?;
                let peak = old
                    .iter()
                    .chain(&audio)
                    .flatten()
                    .fold(0f32, |a, x| a.max(x.abs()));
                for clip in [old, audio] {
                    for v in clip.into_iter().flatten() {
                        wav.write_sample((v / peak * 24000.) as i16)?;
                    }
                    for _ in 0..RATE / 2 {
                        wav.write_sample(0i16)?;
                    }
                }
            }
            sounded = true;
            break;
        }
        ensure!(sounded, "silent preset: {}", root.name);
    }
    wav.finalize()?;
    println!(
        "{count} hashes assigned and presets rendered; {} unique short-loop voices verified",
        loops.len()
    );
    Ok(())
}
