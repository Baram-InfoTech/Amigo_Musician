//! Probe replacement presets at the registers and dynamics used by the two scores.
use amm_runtime::{
    bank::{Bank, BankCatalog},
    linked::Library,
    mixer::Mixer,
    performance::{NoteInput, Performance},
    project::Project,
    spatial::Layout,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, path::PathBuf, sync::mpsc};

#[derive(Deserialize)]
struct Request {
    name: String,
    keys: Vec<u8>,
}
#[derive(Serialize)]
struct Voice {
    name: String,
    hash: String,
    keys: Vec<u8>,
}
const RATE: u32 = 24_000;

fn main() -> Result<()> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [path, requests, out] = args.as_slice() else {
        anyhow::bail!("repertoire-voices BANK.ami REQUESTS.json OUTPUT_DIRECTORY");
    };
    let jobs: Vec<Request> = serde_json::from_slice(&fs::read(requests)?)?;
    let keys: BTreeMap<_, _> = jobs.into_iter().map(|j| (j.name, j.keys)).collect();
    let mut catalog = BankCatalog::open(path)?;
    let checked: Vec<_> = catalog
        .instruments()
        .map(|p| keys.contains_key(&p.name))
        .collect();
    ensure!(
        checked.iter().filter(|yes| **yes).count() == keys.len(),
        "unresolved candidate"
    );
    let mut project = Project::empty();
    let (_, count) = catalog.append_selected(&checked, &mut project)?;
    let mut lib = Library::default();
    lib.add(Bank::collect(&project, &(0..count).collect::<Vec<_>>())?)?;
    fs::create_dir_all(out)?;
    let mut voices = Vec::new();
    for (id, (hash, name)) in lib.instruments().enumerate() {
        ensure!(name == project.patches[id].name);
        let keys = keys.get(name).context("unknown candidate")?;
        let mut wav = hound::WavWriter::create(
            out.join(format!("{id}.wav")),
            hound::WavSpec {
                channels: 2,
                sample_rate: RATE,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )?;
        for &key in keys {
            for strength in [0.58, 0.84] {
                let (tx, rx) = mpsc::channel();
                let mut mixer = Mixer::with_output(RATE, Layout::Stereo);
                let mut perf = Performance::default();
                perf.on(&project, NoteInput::routed(1, 0, id, key, strength), &tx);
                mixer.apply(rx.try_iter());
                let mut audio = Vec::with_capacity(RATE as usize);
                mixer.render(RATE as usize * 3 / 4, |_, s| audio.push(s));
                perf.off(1, &tx);
                mixer.apply(rx.try_iter());
                mixer.render(RATE as usize / 4, |_, s| audio.push(s));
                for s in audio.into_iter().flatten() {
                    ensure!(s.is_finite());
                    wav.write_sample(s)?;
                }
            }
        }
        wav.finalize()?;
        voices.push(Voice {
            name: name.into(),
            hash: hash.into(),
            keys: keys.clone(),
        });
    }
    fs::write(out.join("voices.json"), serde_json::to_vec(&voices)?)?;
    Ok(())
}
