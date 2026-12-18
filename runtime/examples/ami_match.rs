//! Batch audition and embed AMI catalog roots for tools/ami_match.py.
use amm_runtime::{
    bank::{Bank, BankCatalog},
    linked::Library,
    mixer::Mixer,
    performance::{NoteInput, Performance},
    project::Project,
    spatial::Layout,
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    env,
    fs::File,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Deserialize)]
#[serde(tag = "action")]
enum Job {
    Combine {
        sources: [PathBuf; 2],
        use_second: Vec<bool>,
    },
    Verify {
        hashes: Vec<String>,
    },
    Probe {
        bank: PathBuf,
        notes: Vec<(usize, u8, f32)>,
    },
    Embed {
        source: PathBuf,
        choices: Vec<(PathBuf, usize)>,
    },
}

fn append(
    project: &mut Project,
    path: &Path,
    roots: impl Iterator<Item = usize>,
) -> Result<BTreeMap<usize, usize>> {
    let mut catalog = BankCatalog::open(path)?;
    let mut selected = vec![false; catalog.instruments().len()];
    for id in roots {
        ensure!(id < selected.len(), "unknown AMI root {id}");
        selected[id] = true;
    }
    let (offset, count) = catalog.append_selected(&selected, project)?;
    let ids = selected
        .iter()
        .enumerate()
        .filter_map(|(id, yes)| yes.then_some(id));
    let map: BTreeMap<_, _> = ids.zip(offset..).collect();
    ensure!(map.len() == count, "duplicate AMI root");
    Ok(map)
}

fn fingerprints(project: &Project) -> Result<Vec<String>> {
    let mut lib = Library::default();
    let mut result = Vec::new();
    for track in &project.tracks {
        lib.add(Bank::collect(project, &[track.patch])?)?;
        result.push(lib.instruments().last().unwrap().0.to_owned());
    }
    Ok(result)
}

fn probe(project: &Project, id: usize, key: u8, strength: f32) -> Result<Vec<f32>> {
    ensure!(key < 128 && (0.0..=1.0).contains(&strength));
    let (tx, rx) = mpsc::channel();
    let mut mixer = Mixer::with_output(24000, Layout::Stereo);
    let mut perf = Performance::default();
    perf.on(project, NoteInput::routed(1, 0, id, key, strength), &tx);
    mixer.apply(rx.try_iter());
    let mut audio = Vec::with_capacity(7200);
    mixer.render(7200, |_, s| audio.push((s[0] + s[1]) * 0.5));
    ensure!(audio.iter().all(|v| v.is_finite()));
    Ok(audio)
}

#[allow(dead_code)] // Also compiled into the desktop arrangement worker.
fn main() -> Result<()> {
    run(env::args_os().skip(1))
}

pub fn run(input: impl Iterator<Item = std::ffi::OsString>) -> Result<()> {
    let args: Vec<_> = input.map(PathBuf::from).collect();
    let [out] = args.as_slice() else {
        anyhow::bail!("ami_match PATH < JOB.json")
    };
    match serde_json::from_reader(io::stdin())? {
        Job::Combine {
            sources,
            use_second,
        } => {
            ensure!(!out.exists(), "output already exists");
            let inputs = [Project::open(&sources[0])?, Project::open(&sources[1])?];
            let mut project = inputs[0].clone();
            project.patches.clear();
            project.samples.clear();
            let mut hashes = vec![String::new(); use_second.len()];
            for (index, input) in inputs.iter().enumerate() {
                ensure!(input.linked_banks.is_empty() && input.tracks.len() == use_second.len());
                let original = fingerprints(input)?;
                let mut roots = Vec::new();
                for (i, t) in input.tracks.iter().enumerate() {
                    if usize::from(use_second[i]) != index {
                        continue;
                    }
                    ensure!(t.notes.iter().all(|n| n.patch.is_none()));
                    hashes[i].clone_from(&original[i]);
                    let track = &mut project.tracks[i];
                    track.clone_from(t);
                    let offset = project.patches.len();
                    track.patch = offset
                        + roots
                            .iter()
                            .position(|&id| id == t.patch)
                            .unwrap_or_else(|| {
                                roots.push(t.patch);
                                roots.len() - 1
                            });
                }
                if !roots.is_empty() {
                    Bank::collect(input, &roots)?.append(&mut project)?;
                }
            }
            project.save(out)?;
            println!("{}", serde_json::to_string(&hashes)?);
        }
        Job::Verify { hashes } => {
            let project = Project::open(out)?;
            ensure!(project.linked_banks.is_empty());
            ensure!(
                hashes == fingerprints(&project)?,
                "embedded instrument changed"
            );
            for (i, track) in project.tracks.iter().enumerate() {
                for n in &track.notes {
                    let signal = probe(&project, track.patch, n.key, n.strength)?;
                    ensure!(
                        signal.iter().any(|v| v.abs() > 1e-7),
                        "silent note on track {i}, key {}",
                        n.key
                    );
                }
            }
        }
        Job::Probe { bank, notes } => {
            let mut project = Project::empty();
            let ids = append(&mut project, &bank, notes.iter().map(|n| n.0))?;
            let mut writer = BufWriter::new(File::create_new(out)?);
            for (id, key, strength) in notes {
                let audio = probe(&project, ids[&id], key, strength)?;
                writer.write_all(bytemuck::cast_slice(&audio))?;
            }
            writer.flush()?;
        }
        Job::Embed { source, choices } => {
            ensure!(!out.exists(), "output already exists");
            let mut project = Project::open(&source)?;
            ensure!(project.linked_banks.is_empty() && choices.len() == project.tracks.len());
            project.patches.clear();
            project.samples.clear();
            let mut banks = BTreeMap::<_, Vec<_>>::new();
            for (track, (path, id)) in choices.into_iter().enumerate() {
                banks.entry(path).or_default().push((track, id));
            }
            for (path, tracks) in banks {
                let ids = append(&mut project, &path, tracks.iter().map(|t| t.1))?;
                for (i, id) in tracks {
                    let track = &mut project.tracks[i];
                    track.patch = ids[&id];
                    ensure!(track.notes.iter().all(|n| n.patch.is_none()));
                }
            }
            let hashes = fingerprints(&project)?;
            project.save(out)?;
            println!("{}", serde_json::to_string(&hashes)?);
        }
    }
    Ok(())
}
