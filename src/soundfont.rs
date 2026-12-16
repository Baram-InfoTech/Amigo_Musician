//! SoundFont preset catalog. Sample data stays in the open file until selection.
use crate::{
    bank::Bank,
    project::{Family, Pcm, PcmFormat, PlayMode, Project, Region, Sample},
};
use amm_runtime::tone::Tone;
use anyhow::{Context, Result, ensure};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::Arc,
};

fn word(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn long(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn label(b: &[u8]) -> String {
    let bytes = b[..20].split(|x| *x == 0).next().unwrap();
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .unwrap_or_else(|_| bytes.iter().map(|&x| char::from(x)).collect())
        .trim()
        .to_owned()
}

#[derive(Clone, Copy)]
struct Chunk {
    at: u64,
    size: u64,
}
impl Chunk {
    fn read(self, file: &mut File, offset: u64, len: u64) -> Result<Vec<u8>> {
        ensure!(
            offset <= self.size && len <= self.size - offset,
            "잘못된 사운드폰트 데이터 범위"
        );
        file.seek(SeekFrom::Start(self.at + offset))?;
        let mut buf = vec![0; usize::try_from(len)?];
        file.read_exact(&mut buf)?;
        Ok(buf)
    }
}
fn chunks(file: &mut File, parent: Chunk) -> Result<HashMap<[u8; 4], Chunk>> {
    let end = parent.at + parent.size;
    let mut at = parent.at;
    let mut result = HashMap::new();
    while at < end {
        ensure!(end - at >= 8, "잘린 RIFF 헤더");
        file.seek(SeekFrom::Start(at))?;
        let mut header = [0; 8];
        file.read_exact(&mut header)?;
        let size = u64::from(long(&header, 4));
        at += 8;
        ensure!(size <= end - at, "잘린 RIFF 데이터");
        let mut key: [u8; 4] = header[..4].try_into()?;
        let mut chunk = Chunk { at, size };
        if &key == b"LIST" {
            ensure!(size >= 4, "잘린 RIFF 목록");
            file.read_exact(&mut key)?;
            chunk = Chunk {
                at: at + 4,
                size: size - 4,
            };
        }
        result.insert(key, chunk);
        at += size;
        if size % 2 != 0 && at < end {
            // SF3 permits unpadded compressed smpl chunks and their enclosing sdta LIST.
            if matches!(&key, b"smpl" | b"sdta") {
                file.seek(SeekFrom::Start(at))?;
                let mut next = [0];
                file.read_exact(&mut next)?;
                at += u64::from(next[0] == 0);
            } else {
                at += 1;
            }
        }
    }
    Ok(result)
}
type Directory = HashMap<[u8; 4], Chunk>;
fn entry(dir: &Directory, id: &[u8; 4]) -> Result<Chunk> {
    dir.get(id)
        .copied()
        .with_context(|| format!("사운드폰트 테이블 누락: {}", String::from_utf8_lossy(id)))
}
fn table<const N: usize>(file: &mut File, dir: &Directory, id: &[u8; 4]) -> Result<Vec<[u8; N]>> {
    let ch = entry(dir, id)?;
    ensure!(
        ch.size % N as u64 == 0 && ch.size >= N as u64 && ch.size / N as u64 <= 65536,
        "잘못된 사운드폰트 테이블 크기"
    );
    // 행 수를 먼저 검증했으므로 중간 바이트 버퍼나 행별 복사 없이 표에 직접 읽는다.
    let mut rows = vec![[0u8; N]; (ch.size / N as u64) as usize];
    file.seek(SeekFrom::Start(ch.at))?;
    file.read_exact(rows.as_flattened_mut())?;
    Ok(rows)
}

fn modulators(file: &mut File, dir: &Directory, id: &[u8; 4]) -> Result<Vec<[u8; 10]>> {
    if dir.get(id).is_none_or(|chunk| chunk.size == 0) {
        return Ok(Vec::new());
    }
    table(file, dir, id)
}

#[derive(Default, Clone)]
struct Zone {
    generators: HashMap<u16, u16>,
    routes: Vec<amm_runtime::tone::SfRoute>,
}
impl std::ops::Deref for Zone {
    type Target = HashMap<u16, u16>;
    fn deref(&self) -> &Self::Target {
        &self.generators
    }
}
struct ZoneTable {
    bags: Vec<[u8; 4]>,
    gens: Vec<[u8; 4]>,
    mods: Vec<[u8; 10]>,
}
impl ZoneTable {
    fn zones(&self, start: u16, end: u16, selector: u16) -> Result<Vec<Zone>> {
        let bags = self
            .bags
            .get(usize::from(start)..=usize::from(end))
            .context("잘못된 영역 인덱스")?;
        let mut global = Zone::default();
        let mut result = Vec::new();
        for (i, pair) in bags.windows(2).enumerate() {
            let first = usize::from(word(&pair[0], 0));
            let last = usize::from(word(&pair[1], 0));
            let mut zone = global.clone();
            for generator in self.gens.get(first..last).context("잘못된 생성기 범위")? {
                zone.generators
                    .insert(word(generator, 0), word(generator, 2));
            }
            let range = usize::from(word(&pair[0], 2))..usize::from(word(&pair[1], 2));
            for raw in self.mods.get(range).context("잘못된 모듈레이터 범위")? {
                let route = amm_runtime::tone::SfRoute {
                    source: word(raw, 0),
                    destination: word(raw, 2),
                    amount: word(raw, 4) as i16,
                    secondary: word(raw, 6),
                    transform: word(raw, 8),
                };
                zone.routes.retain(|old| !route.same_path(old));
                zone.routes.push(route);
            }
            if zone.contains_key(&selector) {
                result.push(zone)
            } else if i == 0 {
                global = zone
            }
        }
        Ok(result)
    }
}

pub fn is_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("sf2") || ext.eq_ignore_ascii_case("sf3"))
}

pub struct Catalog {
    file: File,
    pcm: Chunk,
    low_bits: Option<Chunk>,
    presets: Vec<[u8; 38]>,
    instruments: Vec<[u8; 22]>,
    samples: Vec<[u8; 46]>,
    preset_zones: ZoneTable,
    instrument_zones: ZoneTable,
}
impl Catalog {
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path)?;
        let mut h = [0; 12];
        file.read_exact(&mut h)?;
        let size = u64::from(long(&h, 4));
        ensure!(
            &h[..4] == b"RIFF"
                && &h[8..] == b"sfbk"
                && size >= 4
                && size + 8 <= file.metadata()?.len(),
            "SF2/SF3 사운드폰트가 아닙니다"
        );
        let root = chunks(
            &mut file,
            Chunk {
                at: 12,
                size: size - 4,
            },
        )?;
        let sd = chunks(&mut file, entry(&root, b"sdta")?)?;
        let pd = chunks(&mut file, entry(&root, b"pdta")?)?;
        let presets = table(&mut file, &pd, b"phdr")?;
        ensure!(presets.len() > 1, "프리셋이 없습니다");
        Ok(Self {
            presets,
            pcm: entry(&sd, b"smpl")?,
            low_bits: sd.get(b"sm24").copied(),
            instruments: table(&mut file, &pd, b"inst")?,
            samples: table(&mut file, &pd, b"shdr")?,
            preset_zones: ZoneTable {
                bags: table(&mut file, &pd, b"pbag")?,
                gens: table(&mut file, &pd, b"pgen")?,
                mods: modulators(&mut file, &pd, b"pmod")?,
            },
            instrument_zones: ZoneTable {
                bags: table(&mut file, &pd, b"ibag")?,
                gens: table(&mut file, &pd, b"igen")?,
                mods: modulators(&mut file, &pd, b"imod")?,
            },
            file,
        })
    }
    pub fn names(&self) -> impl Iterator<Item = String> + '_ {
        self.presets[..self.presets.len() - 1]
            .iter()
            .map(preset_name)
    }
    fn sample(&mut self, h: &[u8; 46]) -> Result<Sample> {
        let start = u64::from(long(h, 20));
        let end = u64::from(long(h, 24));
        let rate = long(h, 36);
        ensure!(
            start < end && rate > 0 && word(h, 44) & 0x8000 == 0,
            "지원하지 않는 ROM 또는 잘못된 샘플"
        );
        let mut s = if word(h, 44) & 16 != 0 {
            // Writers use both inclusive and exclusive end offsets. Stop at the last Ogg page.
            let limit = end.saturating_add(1).min(self.pcm.size);
            ensure!(end <= self.pcm.size, "SF3 샘플 끝 위치 오류");
            let mut raw = self.pcm.read(&mut self.file, start, limit - start)?;
            let mut offset = 0;
            loop {
                let page = raw.get(offset..).context("잘린 SF3 스트림")?;
                ensure!(
                    page.len() >= 27 && page.starts_with(b"OggS"),
                    "잘못된 SF3 Ogg 페이지"
                );
                let laces = page
                    .get(27..27 + usize::from(page[26]))
                    .context("잘린 SF3 페이지")?;
                let length =
                    27 + laces.len() + laces.iter().map(|&n| usize::from(n)).sum::<usize>();
                ensure!(length <= page.len(), "잘린 SF3 오디오 데이터");
                offset += length;
                if page[5] & 4 != 0 {
                    break;
                }
            }
            raw.truncate(offset);
            let sample = crate::sample_import::vorbis(raw)?;
            ensure!(sample.channels == 1, "SF3 샘플은 모노여야 합니다");
            sample
        } else {
            let raw = self
                .pcm
                .read(&mut self.file, start * 2, (end - start) * 2)?;
            let hi = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes([b[0], b[1]]));
            if let Some(low) = self.low_bits {
                let lo = low.read(&mut self.file, start, end - start)?;
                let values = hi
                    .zip(lo)
                    .map(|(h, l)| ((i32::from(h) << 8) + i32::from(l)) as f32 / 8388608.)
                    .collect();
                Sample {
                    rate,
                    channels: 1,
                    pcm: Arc::new(Pcm::from_values(values)),
                    source: String::new(),
                    format: PcmFormat::F32,
                }
            } else {
                Sample::from_i16(rate, hi.collect())
            }
        };
        s.rate = rate;
        s.source = label(h);
        Ok(s)
    }

    #[cfg(test)]
    pub fn append_selected(
        &mut self,
        checked: &[bool],
        dst: &mut Project,
    ) -> Result<(usize, usize)> {
        self.read_selected(checked)?.append(dst)
    }

    pub fn read_selected(&mut self, checked: &[bool]) -> Result<Bank> {
        ensure!(
            checked.len() + 1 == self.presets.len(),
            "잘못된 프리셋 선택"
        );
        let mut stage = Project::empty();
        let mut roots = Vec::new();
        let mut originals = HashMap::<u16, Sample>::new();
        let mut variants = HashMap::new();
        let total = checked.iter().filter(|yes| **yes).count() as u64;
        for (i, _) in checked.iter().enumerate().filter(|(_, yes)| **yes) {
            amm_runtime::progress::report(roots.len() as u64, total);
            let ph = self.presets[i];
            let name = preset_name(&ph);
            let family = match (word(&ph, 22), word(&ph, 20)) {
                (128, _) | (_, 47 | 112..=119) => Family::Drums,
                (_, 24..=51) => Family::Strings,
                (_, 56..=79) => Family::Wind,
                _ => Family::Keys,
            };
            let mut regions = Vec::new();
            for p in self
                .preset_zones
                .zones(word(&ph, 24), word(&self.presets[i + 1], 24), 41)?
            {
                let j = usize::from(p[&41]);
                let inst = self.instruments.get(j..j + 2).context("악기 인덱스 오류")?;
                for z in self
                    .instrument_zones
                    .zones(word(&inst[0], 20), word(&inst[1], 20), 53)?
                {
                    let bounds = |op| {
                        let a = p.get(&op).copied().unwrap_or(0x7f00).to_le_bytes();
                        let b = z.get(&op).copied().unwrap_or(0x7f00).to_le_bytes();
                        [a[0].max(b[0]), a[1].min(b[1]).min(127)]
                    };
                    let keys = bounds(43);
                    let vel = bounds(44);
                    if keys[0] > keys[1] || vel[0] > vel[1] {
                        continue;
                    }
                    let generator = |op, d: i32| {
                        i32::from(*p.get(&op).unwrap_or(&0) as i16)
                            + z.get(&op).map_or(d, |&v| i32::from(v as i16))
                    };
                    let idx = z[&53];
                    let h = *self
                        .samples
                        .get(..self.samples.len() - 1)
                        .and_then(|s| s.get(idx as usize))
                        .context("샘플 인덱스 오류")?;
                    if let std::collections::hash_map::Entry::Vacant(v) = originals.entry(idx) {
                        v.insert(self.sample(&h)?);
                    }
                    let original = &originals[&idx];
                    let root = z
                        .get(&58)
                        .copied()
                        .filter(|&v| v < 128)
                        .unwrap_or(if h[40] < 128 { h[40] as u16 } else { 60 })
                        as u8;
                    let cents = generator(51, 0) * 100 + generator(52, 0) + i32::from(h[41] as i8);
                    let tuned = (i32::from(root) - (cents as f32 / 100.).round() as i32)
                        .clamp(0, 127) as u8;
                    let rate = (original.rate as f64
                        * 2f64.powf(
                            f64::from(cents + 100 * (i32::from(tuned) - i32::from(root))) / 1200.,
                        ))
                    .round() as u32;
                    let sid = *variants.entry((idx, rate)).or_insert_with(|| {
                        let mut s = original.clone();
                        s.rate = rate.max(1);
                        stage.samples.push(s);
                        stage.samples.len() - 1
                    });
                    let leaf = stage.add_sample_patch(&label(&h), sid, tuned, family);
                    let frames = stage.samples[sid].frames() as i64;
                    let off = |fine, coarse| {
                        i64::from(generator(fine, 0)) + 32768 * i64::from(generator(coarse, 0))
                    };
                    let start = off(0, 4).clamp(0, frames);
                    let end = (frames + off(1, 12)).clamp(0, frames);
                    ensure!(start < end, "{name}: 빈 재생 구간");
                    let base = if word(&h, 44) & 16 != 0 {
                        0
                    } else {
                        i64::from(long(&h, 20))
                    };
                    let a = i64::from(long(&h, 28)) - base + off(2, 45);
                    let b = i64::from(long(&h, 32)) - base + off(3, 50);
                    let mode = generator(54, 0) & 3;
                    let voice = &mut stage.patches[leaf];
                    let mut routes = Vec::new();
                    for (source, destination, amount, secondary) in [
                        (1282, 48, 960, 0),
                        (128 + 7 + 1280, 48, 960, 0),
                        (128 + 11 + 1280, 48, 960, 0),
                        (128 + 10 + 512, 17, 500, 0),
                        (14 + 512, 52, 12700, 16),
                        (258, 8, -2400, 3330),
                        (128 + 91, 16, 200, 0),
                        (128 + 93, 15, 200, 0),
                        (128 + 1, 6, 50, 0),
                        (13, 6, 50, 0),
                    ] {
                        let route = amm_runtime::tone::SfRoute {
                            source,
                            destination,
                            amount,
                            secondary,
                            transform: 0,
                        };
                        if !z.routes.iter().any(|r| r.same_path(&route)) {
                            routes.push(route);
                        }
                    }
                    routes.extend_from_slice(&z.routes);
                    routes.extend_from_slice(&p.routes);
                    voice.soundfont = Some(amm_runtime::tone::SoundFontVoice {
                        chorus: generator(15, 0).clamp(0, 1000) as u16,
                        reverb: generator(16, 0).clamp(0, 1000) as u16,
                        exclusive_class: z.get(&57).copied().unwrap_or(0).min(127) as u8,
                        generators: (5..=56)
                            .filter(|op| matches!(op,5..=7|10..=11|13|17|21..=32|39..=40|48|56))
                            .filter(|op| p.contains_key(op) || z.contains_key(op))
                            .map(|op| {
                                (
                                    op,
                                    generator(
                                        op,
                                        if matches!(op, 21 | 23 | 25..=28 | 30) {
                                            -12000
                                        } else if op == 56 {
                                            100
                                        } else {
                                            0
                                        },
                                    ) as i16,
                                )
                            })
                            .collect(),
                        routes,
                    });
                    voice.auxiliary = true;
                    voice.mode = PlayMode::Gate;
                    voice.points = [start as usize, start as usize, end as usize, end as usize];
                    if mode & 1 != 0 && start <= a && a < b && b <= end {
                        voice.mode = PlayMode::Loop;
                        voice.points = [
                            start as usize,
                            a as usize,
                            b as usize,
                            if mode == 1 { b } else { end } as usize,
                        ];
                    }
                    let seconds = |v: i32| {
                        if v <= -32768 {
                            0.
                        } else {
                            2f32.powf(v as f32 / 1200.).min(60.)
                        }
                    };
                    voice.fade_on_release = Some(true);
                    voice.attack = seconds(generator(34, -12000));
                    voice.release = seconds(generator(38, -12000));
                    voice.tone = Some(Tone {
                        delay: seconds(generator(33, -12000)),
                        hold: seconds(generator(35, -12000)),
                        decay: seconds(generator(36, -12000)),
                        sustain: 10f32.powf(-(generator(37, 0).max(0) as f32) / 200.),
                        cutoff_hz: (8.176 * 2f32.powf(generator(8, 13500) as f32 / 1200.))
                            .clamp(20., 20000.),
                        q: (amm_runtime::tone::DEFAULT_FILTER_Q
                            * 10f32.powf(generator(9, 0) as f32 / 200.))
                        .clamp(0.1, 12.),
                        brightness_octaves: 0.,
                        ..Default::default()
                    });
                    let mut region = Region::new(leaf);
                    region.keys = keys;
                    region.strength = [
                        ((vel[0] as f32 - 0.5) / 127.).max(0.),
                        if vel[1] == 127 {
                            1.
                        } else {
                            ((vel[1] as f32 + 0.5) / 127.).next_down()
                        },
                    ];

                    regions.push(region);
                }
            }
            let first = regions
                .first()
                .with_context(|| format!("{name}: 연주 영역이 없습니다"))?;
            let mut patch = stage.patches[first.target].clone();
            patch.auxiliary = false;
            patch.name = name;
            patch.regions = regions;
            patch.tone = None;
            patch.soundfont = None;
            patch.fade_on_release = None;
            roots.push(stage.patches.len());
            stage.patches.push(patch);
        }
        Bank::collect(&stage, &roots)
    }
}
fn preset_name(ph: &[u8; 38]) -> String {
    format!("{} [{}:{}]", label(ph), word(ph, 22), word(ph, 20))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_modulator_overrides_matching_global_route_even_at_zero() -> Result<()> {
        let raw = |amount: i16| {
            let mut bytes = [0; 10];
            bytes[0..2].copy_from_slice(&129u16.to_le_bytes());
            bytes[2..4].copy_from_slice(&15u16.to_le_bytes());
            bytes[4..6].copy_from_slice(&amount.to_le_bytes());
            bytes
        };
        let zones = ZoneTable {
            bags: vec![[0, 0, 0, 0], [0, 0, 1, 0], [1, 0, 2, 0], [2, 0, 2, 0]],
            gens: vec![[53, 0, 0, 0], [53, 0, 1, 0]],
            mods: vec![raw(100), raw(0)],
        }
        .zones(0, 3, 53)?;
        assert_eq!(zones[0].routes.len(), 1);
        assert_eq!(zones[0].routes[0].amount, 0);
        assert_eq!(zones[1].routes[0].amount, 100);
        Ok(())
    }
    fn exercise(path: &Path) -> Result<()> {
        let mut catalog = Catalog::open(path)?;
        let labels: Vec<_> = catalog.names().collect();
        assert_eq!(labels, ["Keys [0:0]", "Strings [0:1]", "Other [0:2]"]);
        let mut dst = Project::empty();
        let (first, count) = catalog.append_selected(&[true, true, false], &mut dst)?;
        assert_eq!(count, 2);
        assert_eq!(dst.samples.len(), 1);
        let leaf = &dst.patches[dst.patches[first].regions[0].target];
        assert_eq!(leaf.points[1..3], [256, 2048]);
        assert_eq!(dst.patches[first].regions[0].keys, [48, 72]);
        assert!(dst.samples[0].pcm.iter().any(|v| v.abs() > 0.1));
        dst.track("Test", first);
        dst.tracks[0].notes.push(crate::project::Note {
            at: 0.,
            len: 1.,
            key: 60,
            strength: 0.8,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
        let mut player = amm_runtime::Player::from_project(
            dst.clone(),
            44100,
            amm_runtime::spatial::Layout::Stereo,
        )?;
        player.play();
        let mut pcm = vec![0.; 16384];
        player.render(&mut pcm);
        assert!(pcm.iter().any(|v| v.abs() > 0.01));
        // A bad sample in the last preset cannot partially append an earlier selection.
        catalog.samples[1][24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        let before = (dst.samples.len(), dst.patches.len());
        assert!(
            catalog
                .append_selected(&[true, false, true], &mut dst)
                .is_err()
        );
        assert_eq!(before, (dst.samples.len(), dst.patches.len()));
        catalog.append_selected(&[false, true, false], &mut dst)?;
        Ok(())
    }

    #[test]
    fn selective_pcm_and_vorbis_import() -> Result<()> {
        for name in ["test.sf2", "test.sf3"] {
            exercise(
                &Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("src/soundfont/fixtures")
                    .join(name),
            )?;
        }
        Ok(())
    }

    #[test]
    #[ignore = "set AMIGO_SOUNDFONT to a local multi-preset bank"]
    fn import_local_bank() -> Result<()> {
        let mut c = Catalog::open(Path::new(&std::env::var("AMIGO_SOUNDFONT")?))?;
        let mut selected = vec![false; c.names().count()];
        selected[0] = true;
        selected[1] = true;
        let mut p = Project::empty();
        let (_, count) = c.append_selected(&selected, &mut p)?;
        assert_eq!(count, 2);
        println!(
            "{} presets, {} selected samples",
            selected.len(),
            p.samples.len()
        );
        Ok(())
    }
}

#[cfg(test)]
mod reference {
    use super::*;
    use amm_runtime::{
        mixer::Mixer,
        performance::{NoteInput, Performance},
        spatial::Layout,
    };
    use std::io::Write;

    /// Used by tools/compare-soundfont-effects.py with the same event timing as FluidSynth.
    #[test]
    #[ignore = "requires a reference SoundFont and output directory"]
    fn render_effects_reference() -> Result<()> {
        let mut catalog = Catalog::open(Path::new(&std::env::var("AMIGO_SOUNDFONT")?))?;
        let dir = std::path::PathBuf::from(std::env::var("AMIGO_COMPARE_DIR")?);
        for (case, name, key, velocity) in [
            ("mod", "Brass Section [0:61]", 36, 36),
            ("chorus", "Rhodes EP [0:4]", 60, 96),
            ("reverb", "Rhodes EP [0:4]", 60, 96),
            ("choke", "Standard [128:0]", 46, 100),
        ] {
            let selected: Vec<_> = catalog.names().map(|n| n == name).collect();
            ensure!(selected.contains(&true), "missing {name}");
            let mut imported = Project::empty();
            let (root, _) = catalog.append_selected(&selected, &mut imported)?;
            // Exercise the public AMI serialization and reload path before rendering.
            let file = dir.join(format!("{case}.ami"));
            Bank::collect(&imported, &[root])?.save(&file)?;
            let mut p = Project::empty();
            let (root, _) = Bank::open(&file)?.append(&mut p)?;
            for enabled in [true, false] {
                let mut project = p.clone();
                for patch in &mut project.patches {
                    if let Some(sf) = &mut patch.soundfont {
                        if case != "chorus" || !enabled {
                            sf.chorus = 0;
                        }
                        if case != "reverb" || !enabled {
                            sf.reverb = 0;
                        }
                        if case == "mod" && !enabled {
                            sf.routes.retain(|r| {
                                !matches!((r.destination, r.amount), (8, -1000) | (9, -470))
                            });
                        }
                        if case == "choke" && !enabled {
                            sf.exclusive_class = 0;
                        }
                    }
                }
                let mut mixer = Mixer::with_output(44100, Layout::Stereo);
                let mut perf = Performance::default();
                let (tx, rx) = std::sync::mpsc::channel();
                let mut data = Vec::new();
                perf.on(
                    &project,
                    NoteInput::routed(1, 0, root, key, velocity as f32 / 127.),
                    &tx,
                );
                mixer.apply(rx.try_iter());
                mixer.render(16384, |_, v| data.extend(v));
                if case == "choke" {
                    perf.on(&project, NoteInput::routed(2, 0, root, 42, 0.4), &tx);
                } else {
                    perf.off(1, &tx);
                }
                mixer.apply(rx.try_iter());
                mixer.render(65536, |_, v| data.extend(v));
                let mut out = std::io::BufWriter::new(File::create(
                    dir.join(format!("{case}-amigo-{enabled}.pcm")),
                )?);
                for v in data {
                    out.write_all(&v.to_le_bytes())?;
                }
            }
        }
        Ok(())
    }
}
