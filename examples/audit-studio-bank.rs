//! AMI를 실제 런타임에 다시 연결하고, 모든 악기의 각 주법을 발음한다.
use amm_runtime::{
    bank::Bank,
    linked::Library,
    mixer::Mixer,
    performance::{NoteInput, Performance},
    project::{MixParameter, Project, Region, Trigger},
    spatial::Layout,
};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeSet, path::PathBuf, sync::mpsc};

const RATE: u32 = 22050;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let path = args.next().context("expected AMI")?;
    let output = args.next().context("expected WAV")?;
    let mut p = Project::empty();
    let (_, count) = Bank::open(&path)?.append(&mut p)?;
    if let Some(flag) = args.next() {
        ensure!(flag == std::path::Path::new("--preview"));
        return preview(&p, output);
    }
    let mut library = Library::default();
    library.add(Bank::collect(&p, &(0..count).collect::<Vec<_>>())?)?;
    let hashes: Vec<_> = library.instruments().map(|(h, _)| h.to_owned()).collect();
    ensure!(hashes.len() == count);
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
    let mut failures = 0;
    for (id, hash) in hashes.iter().enumerate() {
        let root = &p.patches[id];
        let direct = [Region::new(id)];
        let zones = if root.regions.is_empty() {
            &direct[..]
        } else {
            &root.regions
        };
        let mut candidates: Vec<_> = zones
            .iter()
            .filter(|r| r.sequence[0] == 1 && matches!(r.trigger, Trigger::Attack | Trigger::First))
            .collect();
        candidates.sort_by_key(|r| (r.technique, 60u8.abs_diff(p.patches[r.target].root)));
        let techniques: BTreeSet<_> = candidates.iter().map(|r| r.technique).collect();
        ensure!(!techniques.is_empty(), "no onset {}", root.name);
        for technique in techniques {
            let mut peak = 0f32;
            let mut data = Vec::new();
            let mut key = 0;
            for region in candidates.iter().filter(|r| r.technique == technique) {
                let mut mixer = Mixer::with_output(RATE, Layout::Stereo);
                let (tx, rx) = mpsc::channel();
                let mut play = Performance::default();
                key = p.patches[region.target]
                    .root
                    .clamp(region.keys[0], region.keys[1]);
                let strength = 0.8f32.clamp(region.strength[0], region.strength[1]);
                play.control(&[0], MixParameter::Technique, f32::from(technique), &tx);
                play.on(&p, NoteInput::routed(1, 0, id, key, strength), &tx);
                mixer.apply(rx.try_iter());
                data.clear();
                mixer.render(8820, |_, v| data.push(v));
                play.off(1, &tx);
                mixer.apply(rx.try_iter());
                mixer.render(4410, |_, v| data.push(v));
                ensure!(
                    data.iter().flatten().all(|s| s.is_finite()),
                    "nonfinite {}",
                    root.name
                );
                peak = data.iter().flatten().map(|s| s.abs()).fold(0., f32::max);
                if peak > 1e-7 {
                    break;
                }
            }
            if peak <= 1e-7 {
                failures += 1;
                eprintln!("silent {id} {technique} {}", root.name);
            }
            println!("{id}\t{technique}\t{key}\t{peak}\t{hash}");
            for (frame, pair) in data.iter().enumerate() {
                let fade = ((data.len() - frame) as f32 / 440.).min(1.);
                for v in pair {
                    wav.write_sample((v * fade * 32767.) as i16)?;
                }
            }
        }
    }
    wav.finalize()?;
    ensure!(failures == 0, "{failures} silent patches");
    Ok(())
}

// 공개판의 같은 음역과 세기로 Classic → Studio를 번갈아 비교한다.
fn preview(p: &Project, output: PathBuf) -> Result<()> {
    let mut wav = hound::WavWriter::create(
        output,
        hound::WavSpec {
            channels: 2,
            sample_rate: RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    for (program, key) in [(33, 48u8), (12, 60), (18, 60), (60, 57), (56, 64), (21, 60)] {
        let suffix = format!("[0:{program}]");
        let id = p
            .patches
            .iter()
            .position(|p| !p.auxiliary && p.name.ends_with(&suffix))
            .context("missing program")?;
        ensure!(p.patches[id].techniques.len() == 2);
        let mut pair = Vec::new();
        for technique in [1., 0.] {
            let mut mixer = Mixer::with_output(RATE, Layout::Stereo);
            let (tx, rx) = mpsc::channel();
            let mut play = Performance::default();
            play.control(&[0], MixParameter::Technique, technique, &tx);
            let mut audio = Vec::new();
            for (step, delta) in [0, 3, 5, 0].into_iter().enumerate() {
                play.on(
                    p,
                    NoteInput::routed(
                        step as u64 + 1,
                        0,
                        id,
                        key + delta,
                        if step == 1 { 0.56 } else { 0.8 },
                    ),
                    &tx,
                );
                mixer.apply(rx.try_iter());
                mixer.render(if step == 3 { 14400 } else { 4900 }, |_, v| audio.push(v));
                play.off(step as u64 + 1, &tx);
                mixer.apply(rx.try_iter());
                mixer.render(1024, |_, v| audio.push(v));
            }
            mixer.render(9600, |_, v| audio.push(v));
            pair.push(audio);
        }
        ensure!(pair[0] != pair[1], "identical layers");
        let peak = pair
            .iter()
            .flatten()
            .flatten()
            .map(|v| v.abs())
            .fold(0., f32::max);
        println!("{program} {key} {peak}");
        for clip in pair {
            for (frame, v) in clip.iter().enumerate() {
                let fade = ((clip.len() - frame) as f32 / 3600.).min(1.);
                for x in v {
                    wav.write_sample((x * fade * 23600. / peak) as i16)?;
                }
            }
        }
    }
    wav.finalize()?;
    Ok(())
}
