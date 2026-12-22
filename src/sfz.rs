//! Import the sample mapping subset of SFZ. Headers inherit in global/master/group order.
use crate::{bank::Bank, project::*, sample_import};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};
type Ops = BTreeMap<String, String>;

/// SFZ, 샘플 파일명, 음높이 편집기가 같은 MIDI 음이름을 사용한다.
/// 대문자 변환이나 문자열 복사 없이 임시표 한 글자만 해석한다.
pub fn note(token: &str) -> Option<u8> {
    if let Ok(n) = token.parse::<u8>() {
        return (n < 128).then_some(n);
    }
    let mut chars = token.chars();
    let pitch = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (acc, octave) = if let Some(s) = rest.strip_prefix(['#', '♯']) {
        (1, s)
    } else if let Some(s) = rest.strip_prefix(['b', 'B', '♭']) {
        (-1, s)
    } else {
        (0, rest)
    };
    let n = (octave.parse::<i16>().ok()?.checked_add(1)? as i32) * 12 + pitch + acc;
    (0..=127).contains(&n).then_some(n as u8)
}
fn sections(text: &str) -> Result<Vec<(String, Ops)>> {
    let mut result = Vec::new();
    let mut key = String::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap().trim();
        ensure!(
            !line.starts_with('#'),
            "SFZ 전처리 지시문은 지원하지 않습니다"
        );
        for token in line
            .replace('<', " <")
            .replace('>', "> ")
            .split_whitespace()
        {
            if token.starts_with('<') {
                ensure!(token.ends_with('>'), "잘못된 SFZ 헤더");
                result.push((token.trim_matches(['<', '>']).to_owned(), Ops::new()));
                key.clear();
                continue;
            }
            let (_, ops) = result.last_mut().context("SFZ 헤더가 필요합니다")?;
            if let Some((name, value)) = token.split_once('=') {
                key = name.to_owned();
                ops.insert(key.clone(), value.to_owned());
            } else if let Some(val) = ops.get_mut(&key) {
                val.push(' ');
                val.push_str(token);
            }
        }
    }
    Ok(result)
}
#[derive(Debug)]
pub struct SampleAccess(PathBuf);
impl std::fmt::Display for SampleAccess {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SFZ 샘플 경로 · {}", self.0.display())
    }
}

pub fn read(path: &Path) -> Result<Bank> {
    read_from(path, path.parent().context("SFZ 경로 없음")?)
}

pub fn read_from(path: &Path, parent: &Path) -> Result<Bank> {
    let text = std::fs::read_to_string(path)?;
    let mut project = Project::empty();
    let mut cache: HashMap<PathBuf, usize> = HashMap::new();
    let mut global = Ops::new();
    let mut master = Ops::new();
    let mut group = Ops::new();
    let mut base = parent.to_owned();
    let mut regions = Vec::new();
    let mut techniques = vec!["기본".to_owned()];
    let mut switches = BTreeMap::new();
    let sections = sections(text.trim_start_matches('\u{feff}'))?;
    for (header, ops) in amm_runtime::progress::items(sections.into_iter()) {
        match header.as_str() {
            "control" => {
                if let Some(p) = ops.get("default_path") {
                    base = parent.join(p.replace('\\', "/"));
                }
                continue;
            }
            "global" => {
                global = ops;
                master.clear();
                group.clear();
                continue;
            }
            "master" => {
                master = ops;
                group.clear();
                continue;
            }
            "group" => {
                group = ops;
                continue;
            }
            "region" => {}
            _ => continue,
        }
        let ops: Ops = global
            .iter()
            .chain(&master)
            .chain(&group)
            .chain(&ops)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let file = base.join(
            ops.get("sample")
                .context("SFZ 영역의 sample 누락")?
                .trim_matches('"')
                .replace('\\', "/"),
        );
        let sample = if let Some(&i) = cache.get(&file) {
            i
        } else {
            std::fs::metadata(&file).with_context(|| SampleAccess(file.clone()))?;
            let s = sample_import::read(&file).with_context(|| file.display().to_string())?;
            let id = project.samples.len();
            project.samples.push(s);
            cache.insert(file.clone(), id);
            id
        };
        let key = |k: &str, d: u8| -> Result<u8> {
            ops.get(k)
                .map_or(Ok(d), |v| note(v).context("잘못된 SFZ 음높이"))
        };
        let number =
            |k: &str, d: u32| -> Result<u32> { ops.get(k).map_or(Ok(d), |s| Ok(s.parse()?)) };
        let root = key("pitch_keycenter", key("key", 60)?)?;
        let frames = project.samples[sample].frames();
        let target = project.add_sample_patch(
            &file.file_stem().unwrap_or_default().to_string_lossy(),
            sample,
            root,
            Family::Keys,
        );
        let p = &mut project.patches[target];
        p.auxiliary = true;
        let start = number("offset", 0)? as usize;
        let end = number("end", frames.saturating_sub(1) as u32)? as usize + 1;
        p.points = [
            start,
            number("loop_start", start as u32)? as usize,
            number("loop_end", (end - 1) as u32)? as usize + 1,
            end,
        ];
        p.mode = match ops.get("loop_mode").map(String::as_str) {
            Some("one_shot") => PlayMode::OneShot,
            Some("loop_continuous") => {
                p.points[3] = p.points[2];
                p.fade_on_release = Some(true);
                PlayMode::Loop
            }
            Some("loop_sustain") => PlayMode::Loop,
            None if ops.contains_key("loop_start") => PlayMode::Loop,
            _ => PlayMode::Gate,
        };
        for (k, v) in [
            ("ampeg_attack", &mut p.attack),
            ("ampeg_release", &mut p.release),
        ] {
            if let Some(n) = ops.get(k) {
                *v = n.parse()?;
            }
        }
        let mut r = Region::new(target);
        r.keys = [
            key("lokey", key("key", 0)?)?,
            key("hikey", key("key", 127)?)?,
        ];
        let low = number("lovel", 0)?;
        let high = number("hivel", 127)?;
        ensure!(low <= high && high <= 127, "잘못된 SFZ 강도 범위");
        r.strength = [
            ((low as f32 - 0.5) / 127.).max(0.),
            if high == 127 {
                1.
            } else {
                ((high as f32 + 0.5) / 127.).next_down()
            },
        ];
        r.sequence = [
            number("seq_position", 1)?.try_into()?,
            number("seq_length", 1)?.try_into()?,
        ];
        if let Some(v) = ops.get("volume") {
            r.gain = 10f32.powf(v.parse::<f32>()? / 20.);
        }
        r.trigger = match ops.get("trigger").map(String::as_str) {
            Some("release") => Trigger::Release,
            Some("legato") => Trigger::Legato,
            Some("first") => Trigger::First,
            Some("attack") | None => Trigger::Attack,
            Some(other) => bail!("지원하지 않는 SFZ 트리거 {other}"),
        };
        if let Some(k) = ops.get("sw_last") {
            let key = note(k).context("잘못된 키스위치")?;
            let id = *switches.entry(key).or_insert_with(|| {
                let i = techniques.len();
                techniques.push(
                    ops.get("sw_label")
                        .cloned()
                        .unwrap_or_else(|| note_name(key)),
                );
                i as u8
            });
            r.technique = id;
        }
        regions.push(r);
    }
    let first = regions.first().context("SFZ 샘플 영역이 없습니다")?.target;
    let mut root = project.patches[first].clone();
    root.name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into();
    if !regions.iter().any(|r| r.technique == 0) {
        techniques.remove(0);
        for r in &mut regions {
            r.technique -= 1;
        }
        for id in switches.values_mut() {
            *id -= 1;
        }
    }
    root.auxiliary = false;
    root.regions = regions;
    root.techniques = techniques;
    root.switches = switches;
    project.patches.push(root);
    Bank::collect(&project, &[project.patches.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inherited_regions_share_audio_and_cover_analog_strength_continuously() {
        let dir = tempfile::tempdir().unwrap();
        let mut w = hound::WavWriter::create(
            dir.path().join("warm string.wav"),
            hound::WavSpec {
                channels: 1,
                sample_rate: 24000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        for _ in 0..64 {
            w.write_sample(100_i16).unwrap();
        }
        w.finalize().unwrap();
        let mapping = dir.path().join("solo.sfz");
        std::fs::write(
            &mapping,
            "<group> key=C4 sample=warm string.wav\n<region> hivel=63\n<region> lovel=64",
        )
        .unwrap();
        let mut p = Project::empty();
        let (root, _) = read(&mapping).unwrap().append(&mut p).unwrap();
        // 포털이 SFZ 파일만 전달해도 사용자가 고른 원래 폴더에서 샘플을 찾는다.
        let exported = tempfile::tempdir().unwrap();
        let isolated = exported.path().join("solo.sfz");
        std::fs::copy(&mapping, &isolated).unwrap();
        assert!(read(&isolated).err().unwrap().is::<SampleAccess>());
        assert!(read_from(&isolated, dir.path()).is_ok());
        assert_eq!(p.samples.len(), 1);
        for n in 0..=1000 {
            let v = n as f32 / 1000.;
            assert_eq!(
                p.patches[root]
                    .regions
                    .iter()
                    .filter(|r| r.matches(60, v, 0, 0, None))
                    .count(),
                1
            );
        }
    }
}
