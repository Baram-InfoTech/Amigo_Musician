use crate::{
    archive::{self, DiskSample, Location},
    project::{Patch, Project, Sample, validate_patches},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::Path,
};

#[derive(Deserialize)]
struct DiskBank {
    #[serde(deserialize_with = "archive::read_version")]
    version: u32,
    roots: Vec<usize>,
    patches: Vec<Patch>,
    samples: Vec<DiskSample>,
}

pub const EXTENSION: &str = "ami";

pub fn is_bank_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
}

#[derive(Serialize, Deserialize)]
pub struct Bank {
    #[serde(deserialize_with = "archive::read_version")]
    version: u32,
    pub(crate) roots: Vec<usize>,
    pub(crate) patches: Vec<Patch>,
    pub(crate) samples: Vec<Sample>,
}

/// Keeps the manifest and its open archive together until the user confirms a selection.
pub struct BankCatalog<R = File> {
    zip: zip::ZipArchive<R>,
    manifest: Bank,
    storage: Vec<Location>,
}

impl BankCatalog {
    pub fn open(path: &Path) -> Result<Self> {
        Self::read(File::open(path)?)
    }
}

impl<R: Read + std::io::Seek> BankCatalog<R> {
    fn read(reader: R) -> Result<Self> {
        let mut zip = zip::ZipArchive::new(reader)?;
        let disk: DiskBank = archive::read_manifest(&mut zip, "instruments.json")?;
        ensure!(
            disk.version == archive::FORMAT_VERSION,
            "지원하지 않는 악기 모음 버전"
        );
        let (samples, storage) = archive::sample_table(disk.samples)?;
        let manifest = Bank {
            version: archive::FORMAT_VERSION,
            roots: disk.roots,
            patches: disk.patches,
            samples,
        };
        manifest.validate_roots()?;
        Ok(Self {
            zip,
            manifest,
            storage,
        })
    }

    pub fn instruments(&self) -> impl ExactSizeIterator<Item = &Patch> {
        self.manifest
            .roots
            .iter()
            .map(|&id| &self.manifest.patches[id])
    }

    fn selected(&mut self, ids: &[usize]) -> Result<Bank> {
        let bank = &self.manifest;
        // 선택 순서가 파일 순서와 달라도 같은 멤버를 한 번만 디코딩한다.
        let mut decoded = HashMap::new();
        Bank::subset(
            &bank.patches,
            &bank.samples,
            ids,
            |index, sample, done, count| {
                crate::progress::report(done as u64, count as u64);
                let location = self.storage[index];
                match decoded.entry(location.owner) {
                    std::collections::hash_map::Entry::Occupied(entry) => {
                        sample.pcm = std::sync::Arc::clone(entry.get());
                    }
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        location.read(&mut self.zip, sample)?;
                        entry.insert(sample.pcm.clone());
                    }
                }
                Ok(())
            },
        )
    }

    pub fn append_selected(
        &mut self,
        checked: &[bool],
        project: &mut Project,
    ) -> Result<(usize, usize)> {
        self.read_selected(checked)?.append(project)
    }

    pub fn read_selected(&mut self, checked: &[bool]) -> Result<Bank> {
        let bank = &self.manifest;
        ensure!(checked.len() == bank.roots.len(), "잘못된 악기 선택");
        let ids: Vec<_> = bank
            .roots
            .iter()
            .zip(checked)
            .filter_map(|(&id, &selected)| selected.then_some(id))
            .collect();
        self.selected(&ids)
    }
}

impl Bank {
    /// Compact the selected instruments and their transitive keymap dependencies.
    /// Assign local indices once even when instruments share samples or reference each other.
    pub fn collect(project: &Project, selected: &[usize]) -> Result<Self> {
        Self::subset(
            &project.patches,
            &project.samples,
            selected,
            |_, _, _, _| Ok(()),
        )
    }

    fn subset(
        source_patches: &[Patch],
        source_samples: &[Sample],
        selected: &[usize],
        mut load_sample: impl FnMut(usize, &mut Sample, usize, usize) -> Result<()>,
    ) -> Result<Self> {
        let mut ids = Vec::new();
        let mut indices = HashMap::new();
        for &id in selected {
            // 같은 악기를 여러 번 골라도 처음 선택한 위치와 하위 음원의 공유 관계를 유지한다.
            indices.entry(id).or_insert_with(|| {
                ids.push(id);
                ids.len() - 1
            });
        }
        let roots = (0..ids.len()).collect();
        let mut samples = Vec::new();
        let mut sample_ids = HashMap::new();
        let mut patches = Vec::new();
        let mut sources = Vec::new();
        while patches.len() < ids.len() {
            let id = ids[patches.len()];
            let mut patch = source_patches.get(id).context("잘못된 악기 참조")?.clone();
            for target in patch
                .keymap
                .values_mut()
                .chain(patch.regions.iter_mut().map(|r| &mut r.target))
            {
                *target = *indices.entry(*target).or_insert_with(|| {
                    ids.push(*target);
                    ids.len() - 1
                });
            }
            let entry = sample_ids.entry(patch.sample);
            patch.sample = match entry {
                std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
                std::collections::hash_map::Entry::Vacant(entry) => {
                    let source = *entry.key();
                    let sample = source_samples
                        .get(source)
                        .context("잘못된 샘플 참조")?
                        .clone();
                    sources.push(source);
                    samples.push(sample);
                    *entry.insert(samples.len() - 1)
                }
            };
            patches.push(patch);
        }
        // 키맵과 영역이 참조하는 중복 음원을 먼저 정리해야 실제로 읽을 개수를 알 수 있다.
        for (i, source) in sources.into_iter().enumerate() {
            let total = samples.len();
            load_sample(source, &mut samples[i], i, total)?;
        }
        let bank = Self {
            version: archive::FORMAT_VERSION,
            roots,
            patches,
            samples,
        };
        bank.validate()?;
        Ok(bank)
    }

    fn validate_roots(&self) -> Result<()> {
        ensure!(
            self.version == archive::FORMAT_VERSION,
            "지원하지 않는 악기 모음 버전"
        );
        ensure!(!self.roots.is_empty(), "추가할 샘플 악기가 없습니다");
        let mut unique = HashSet::new();
        ensure!(
            self.roots
                .iter()
                .all(|id| *id < self.patches.len() && unique.insert(*id)),
            "잘못된 악기 목록"
        );
        Ok(())
    }

    fn validate(&self) -> Result<()> {
        self.validate_roots()?;
        validate_patches(&self.patches, &self.samples)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        #[derive(Serialize)]
        struct Instruments<'a> {
            version: u32,
            roots: &'a [usize],
            patches: &'a [Patch],
            samples: Vec<DiskSample<&'a Sample>>,
        }
        archive::save_with_codecs(path, "instruments.json", &self.samples, |samples| {
            Ok(Instruments {
                version: archive::FORMAT_VERSION,
                roots: &self.roots,
                patches: &self.patches,
                samples,
            })
        })
    }

    pub fn open(path: &Path) -> Result<Self> {
        Self::read(File::open(path)?)
    }

    pub fn read(reader: impl Read + std::io::Seek) -> Result<Self> {
        let mut catalog = BankCatalog::read(reader)?;
        let roots = catalog.manifest.roots.clone();
        catalog.selected(&roots)
    }

    pub fn append(mut self, project: &mut Project) -> Result<(usize, usize)> {
        let patch_offset = project.patches.len();
        let sample_offset = project.samples.len();
        let roots: HashSet<_> = self.roots.iter().copied().collect();
        let mut names: HashSet<String> = project
            .patches
            .iter()
            .filter(|p| !p.auxiliary)
            .map(|p| p.name.clone())
            .collect();
        for (id, p) in self.patches.iter_mut().enumerate() {
            p.auxiliary = !roots.contains(&id);
            if !p.auxiliary && !names.insert(p.name.clone()) {
                let base = &p.name;
                for n in 2.. {
                    let name = format!("{base} ({n})");
                    if names.insert(name.clone()) {
                        p.name = name;
                        break;
                    }
                }
            }
            p.sample += sample_offset;
            for mapped in p
                .keymap
                .values_mut()
                .chain(p.regions.iter_mut().map(|r| &mut r.target))
            {
                *mapped += patch_offset;
            }
        }
        project.samples.append(&mut self.samples);
        project.patches.append(&mut self.patches);
        Ok((patch_offset + self.roots[0], self.roots.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Family;

    #[test]
    fn selected_instruments_round_trip_with_shared_samples_and_remapped_keys() {
        let mut p = Project::empty();
        let child = p.add("child", 44100, vec![25; 80], 36, Family::Drums);
        let root = p.add("kit", 22050, vec![50; 40], 60, Family::Keys);
        p.add("unselected", 48000, vec![99; 50], 60, Family::Keys);
        p.patches[root].fade_on_release = Some(true);
        p.patches[root].release = 0.75;
        p.patches[root].keymap.insert(63, child);
        p.patches[root].note_map.insert(63, 70);
        let mut copy = p.patches[root].clone();
        copy.name = "kit B".into();
        copy.keyboard_q_octave = Some(2);
        p.patches.push(copy);
        let bank = Bank::collect(&p, &[3, 1, 3]).unwrap();
        assert_eq!(
            (bank.roots.len(), bank.patches.len(), bank.samples.len()),
            (2, 3, 2)
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("percussion.ami");
        bank.save(&path).unwrap();
        {
            let other = dir.path().join("PERCUSSION.AMI");
            std::fs::copy(&path, &other).unwrap();
            assert_eq!(Bank::open(&other).unwrap().roots.len(), 2);
        }
        let mut dst = Project::studio();
        let tracks = serde_json::to_value(&dst.tracks).unwrap();
        let (first, count) = Bank::open(&path).unwrap().append(&mut dst).unwrap();
        assert_eq!(count, 2);
        assert_eq!(dst.patches[first].name, "kit B");
        assert_eq!(dst.patches[first].keyboard_q_octave, Some(2));
        assert_eq!(dst.patches[first + 1].keyboard_q_octave, None);
        assert_eq!(dst.patches[first].sample, dst.patches[first + 1].sample);
        let (id, _, sample) = dst.voice(first, 63);
        assert!(dst.patches[id].auxiliary);
        let (_, played, _) = dst.playback_voice(first, 63);
        assert!(played.fades_on_release());
        assert_eq!(played.release, 0.75);
        assert_eq!(sample.pcm[0], 25. / 32768.);
        assert_eq!(dst.played_key(first, 63), 70);
        assert_eq!(serde_json::to_value(&dst.tracks).unwrap(), tracks);
        assert!(!dst.patches.iter().any(|p| p.name == "unselected"));
        assert!(Project::open(&path).is_err());
        dst.validate().unwrap();
    }

    #[test]
    fn catalog_loads_only_selected_dependency_closure_and_appends_atomically() {
        use crate::project::Region;
        use std::io::Write;
        use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

        let mut source = Project::empty();
        let broken = source.add("missing PCM", 44100, vec![1; 8], 60, Family::Keys);
        let shared = source.add("shared", 44100, vec![2; 8], 60, Family::Keys);
        let left = source.add("duplicate", 44100, vec![3; 8], 60, Family::Keys);
        let mut right = source.patches[left].clone();
        right.name = "duplicate".into();
        let right_id = source.patches.len();
        source.patches.push(right);
        source.patches[left].regions.push(Region::new(shared));
        source.patches[right_id].keymap.insert(60, left);
        let manifest = Bank::collect(&source, &[right_id, broken, left]).unwrap();
        let bad_sample = manifest.patches[manifest.roots[1]].sample;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("partial.ami");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Zstd);
        zip.start_file("instruments.json", opts).unwrap();
        // An unselected, unavailable recording can exceed 1 GiB on its own.
        let mut disk = serde_json::to_value(&manifest).unwrap();
        disk["version"] = archive::FORMAT_VERSION.into();
        for (i, sample) in manifest.samples.iter().enumerate() {
            let frames = if i == bad_sample {
                1u64 << 30
            } else {
                sample.frames() as u64
            };
            disk["samples"][i]["frames"] = frames.into();
            disk["samples"][i]["codec"] = "zstd".into();
        }
        serde_json::to_writer(&mut zip, &disk).unwrap();
        for (i, sample) in manifest.samples.iter().enumerate() {
            if i != bad_sample {
                zip.start_file(format!("samples/{i}.pcm"), opts).unwrap();
                zip.write_all(&vec![0; sample.frames() * 2]).unwrap();
            }
        }
        zip.finish().unwrap();

        let mut catalog = BankCatalog::open(&path).unwrap();
        assert_eq!(
            catalog
                .instruments()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>(),
            ["duplicate", "missing PCM", "duplicate"]
        );
        let mut dst = Project::studio();
        let (patches, samples) = (dst.patches.len(), dst.samples.len());
        for checks in [[false; 3], [true; 3]] {
            assert!(catalog.append_selected(&checks, &mut dst).is_err());
            assert_eq!((dst.patches.len(), dst.samples.len()), (patches, samples));
        }
        let (first, count) = catalog
            .append_selected(&[true, false, true], &mut dst)
            .unwrap();
        assert_eq!((first, count), (patches, 2));
        assert_eq!(dst.samples.len(), samples + 2);
        assert_eq!(dst.patches.len(), patches + 3);
        let second = dst.patches[first].keymap[&60];
        assert_eq!(dst.patches[second].name, "duplicate (2)");
        assert_eq!(dst.patches[first].sample, dst.patches[second].sample);
        assert!(dst.patches[dst.patches[second].regions[0].target].auxiliary);
        dst.validate().unwrap();
    }

    #[test]
    fn public_manifests_open_and_reject_incompatible_archives() {
        use std::{fs::File, io::Write};
        use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

        let spec = include_str!("../docs/amm-ami-format.md");
        let dir = tempfile::tempdir().unwrap();
        for (manifest, marker) in [
            ("song.json", "minimal.amm"),
            ("instruments.json", "minimal.ami"),
        ] {
            let example = spec.split_once(&format!("→ {marker}**")).unwrap().1;
            let json = example
                .split_once("```json\n")
                .unwrap()
                .1
                .split_once("\n```")
                .unwrap()
                .0;
            let original: serde_json::Value = serde_json::from_str(json).unwrap();
            let path = dir.path().join(marker);
            let mut data = original.clone();
            let write = |data: &serde_json::Value, method| {
                let mut zip = ZipWriter::new(File::create(&path).unwrap());
                let options = SimpleFileOptions::default().compression_method(method);
                zip.start_file(manifest, options).unwrap();
                serde_json::to_writer(&mut zip, data).unwrap();
                zip.start_file("samples/0.pcm", options).unwrap();
                zip.write_all(&[0, 0, 0, 64, 0, 0, 0, 192]).unwrap();
                zip.finish().unwrap();
            };
            let read = || -> Result<Vec<Sample>> {
                if manifest == "song.json" {
                    Ok(Project::open(&path)?.samples)
                } else {
                    Ok(Bank::open(&path)?.samples)
                }
            };
            write(&data, CompressionMethod::Zstd);
            assert_eq!(read().unwrap()[0].pcm.as_slice(), [0., 0.5, 0., -0.5]);
            assert_eq!(original["version"], 1);
            for version in [0, 2, 3, 4, 5] {
                data["version"] = version.into();
                write(&data, CompressionMethod::Zstd);
                let error = read().unwrap_err();
                assert!(error.to_string().contains("버전"));
                assert_eq!(
                    error.is::<archive::NewerFormat>(),
                    version > 1,
                    "{manifest} {version} {error:?}"
                );
            }
            for field in ["format", "channels", "codec", "frames"] {
                data = original.clone();
                data["samples"][0].as_object_mut().unwrap().remove(field);
                write(&data, CompressionMethod::Zstd);
                assert!(read().is_err());
            }
            write(&original, CompressionMethod::Stored);
            assert!(read().is_err());
        }
    }

    #[test]
    fn invalid_root_or_keymap_is_rejected() {
        let mut p = Project::studio();
        assert!(Bank::collect(&p, &[]).is_err());
        assert!(Bank::collect(&p, &[usize::MAX]).is_err());
        p.patches[0].keymap.insert(60, 999);
        assert!(Bank::collect(&p, &[0]).is_err());
    }
}
