//! 외부 곡을 편집 가능한 프로젝트로 변환한다.
//! 형식별로 다른 시간과 음높이 표현을 읽는 단계에서 변환해 편집기에는 공통 단위로 전달한다.

#[path = "import/it.rs"]
mod it;
use crate::project::*;
use anyhow::{Context, Result, bail, ensure};
use std::{fs, path::Path};
pub fn file(path: &Path) -> Result<Project> {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if is_project_path(path) {
        return crate::reconnect::open(path);
    }
    let b = fs::read(path)?;
    let mut p = match ext.as_str() {
        "mid" | "midi" => amm_runtime::midi::read(&b, true)?.project,
        "mod" | "s3m" | "xm" | "it" => tracker(&b, &ext)?,
        "musicxml" | "xml" => crate::score::read(std::str::from_utf8(&b)?)?,
        _ => bail!("지원하지 않는 확장자"),
    };
    if p.title == "새 세션" || p.title.trim().is_empty() {
        p.title = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into()
    }
    p.collect_imported_start();
    p.validate()?;
    Ok(p)
}
fn decode_tracker(data: &[u8], ext: &str) -> Result<xmrs::core::module::Module> {
    use xmrs::core::module::Module;
    match ext {
        "mod" => Module::load_mod(data),
        "xm" => Module::load_xm(data),
        "s3m" => Module::load_s3m(data),
        "it" => Module::load_it(data),
        _ => bail!("지원하지 않는 악기 파일 형식"),
    }
    .map_err(|e| anyhow::anyhow!("트래커 모듈을 읽지 못했습니다: {e:?}"))
}

fn extract_instruments(
    module: &mut xmrs::core::module::Module,
    p: &mut Project,
    ext: &str,
    it: Option<&it::Source>,
) -> (Vec<Option<usize>>, Vec<f32>) {
    use xmrs::core::{instrument::InstrumentType, sample::LoopType};
    let mut mapping = Vec::new();
    let mut sample_pans = vec![0.5; p.patches.len()];
    for (slot, instrument) in module.instrument.iter_mut().enumerate() {
        let InstrumentType::Default(def) = &mut instrument.instr_type else {
            mapping.push(None);
            continue;
        };
        let tracker = it.map(|src| src.instrument(slot, def));
        let mut zones = Vec::new();
        for (zone, sample) in def.sample.iter_mut().enumerate() {
            let Some(s) = sample.as_mut().filter(|s| !s.is_empty()) else {
                zones.push(None);
                continue;
            };
            let n = s.len();
            use xmrs::core::sample::SampleDataType::*;
            let (channels, format, mut pcm): (usize, PcmFormat, Vec<f32>) =
                match s.data.as_ref().unwrap() {
                    Mono8(v) | Stereo8(v) => (
                        if matches!(&s.data, Some(Mono8(_))) {
                            1
                        } else {
                            2
                        },
                        PcmFormat::I16,
                        v.iter().map(|&x| f32::from(x) / 128.).collect(),
                    ),
                    Mono16(v) | Stereo16(v) => (
                        if matches!(&s.data, Some(Mono16(_))) {
                            1
                        } else {
                            2
                        },
                        PcmFormat::I16,
                        v.iter().map(|&x| f32::from(x) / 32768.).collect(),
                    ),
                    StereoFloat(v) => (2, PcmFormat::F32, v.to_vec()),
                };
            let (kind, start, length) =
                if it.is_none() && s.sustain_loop_flag != LoopType::No && s.sustain_loop_length > 0
                {
                    (
                        s.sustain_loop_flag,
                        s.sustain_loop_start,
                        s.sustain_loop_length,
                    )
                } else {
                    (s.loop_flag, s.loop_start, s.loop_length)
                };
            let start = (start as usize).min(n);
            let mut end = start.saturating_add(length as usize).min(n);
            if it.is_none() && kind == LoopType::PingPong && end - start > 2 {
                let reverse: Vec<_> = pcm[(start + 1) * channels..(end - 1) * channels]
                    .chunks_exact(channels)
                    .rev()
                    .flatten()
                    .copied()
                    .collect();
                let extra = reverse.len() / channels;
                pcm.splice(end * channels..end * channels, reverse);
                end += extra;
            }
            let name = if s.name.trim().is_empty() {
                &instrument.name
            } else {
                &s.name
            };
            let tuning = f64::from(s.finetune.into_q15().raw()) / 32768.;
            let rate = (8363. * 2f64.powf(tuning / 12.)).round() as u32;
            let tuning = it.and_then(|it| it.tuning(slot, zone));
            let sample = Sample {
                rate: tuning.unwrap_or(rate),
                channels: channels as u16,
                format,
                source: ext.to_uppercase(),
                pcm: std::sync::Arc::new(Pcm::from_values(pcm)),
            };
            let id = p.add_sample(
                name,
                sample,
                if tuning.is_some() {
                    72
                } else {
                    (60i16 - i16::from(s.relative_pitch)).clamp(0, 127) as u8
                },
                Family::Keys,
            );
            let patch = &mut p.patches[id];
            let volume = crate::tracker_mix::fraction(s.volume.as_q15_i16());
            // In MOD/XM/S3M the header supplies a note register that Cxx can replace.
            // IT additionally has a separate per-sample global volume.
            if ext == "it" {
                patch.gain = volume * crate::tracker_mix::fraction(def.voice.volume.as_q15_i16());
                if it.is_some_and(|source| !source.legacy_modplug()) {
                    patch.gain /= amm_runtime::mixer::MASTER_HEADROOM;
                }
                patch.attack = 0.;
                patch.tracker = tracker.clone();
                let a = (s.sustain_loop_start as usize).min(n);
                let b = a.saturating_add(s.sustain_loop_length as usize).min(n);
                let sustain = (s.sustain_loop_flag != LoopType::No && a < b).then_some([a, b]);
                if sustain.is_some() || kind == LoopType::PingPong {
                    patch.sample_loops = Some(amm_runtime::tracker::SampleLoops {
                        normal_ping_pong: kind == LoopType::PingPong,
                        sustain,
                        sustain_ping_pong: s.sustain_loop_flag == LoopType::PingPong,
                    });
                }
                patch.default_level =
                    crate::tracker_mix::fraction(s.default_note_volume.as_q15_i16());
            } else {
                patch.default_level = volume;
            }
            sample_pans.push(crate::tracker_mix::fraction(s.panning.as_q15_i16()));
            if kind != LoopType::No && end > start {
                patch.points = [0, start, end, patch.points[3]];
                patch.mode = PlayMode::Loop;
            }
            zones.push(Some(id));
            s.data = None;
        }
        let Some(first) = zones.iter().flatten().copied().next() else {
            mapping.push(None);
            continue;
        };
        // Use the first sample directly as the instrument. Only other zones
        // need references, so single-sample instruments stay editable.
        let patch = &mut p.patches[first];
        if !instrument.name.trim().is_empty() {
            patch.name = instrument.name.clone();
        }
        if patch.name.trim().is_empty() {
            patch.name = format!("악기 {}", slot + 1);
        }
        for (k, sample) in def.keyboard.sample_for_pitch.iter().take(116).enumerate() {
            // Tracker C-0 is MIDI 12; the editor labels MIDI 60 as C4.
            let key = k as u8 + 12;
            if let Some(target) = sample.and_then(|i| zones.get(i).copied().flatten())
                && target != first
            {
                patch.keymap.insert(key, target);
            }
            if let Some(note) = def.keyboard.note_for_pitch[k].filter(|n| usize::from(*n) != k) {
                patch.note_map.insert(key, note.saturating_add(12).min(127));
            }
        }
        mapping.push(Some(first));
    }
    (mapping, sample_pans)
}

pub fn instrument_bank(path: &Path) -> Result<crate::bank::Bank> {
    let ext = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if ext == crate::bank::EXTENSION {
        return crate::bank::Bank::open(path);
    }
    if ext == "sfz" {
        return crate::sfz::read(path);
    }
    let data = fs::read(path)?;
    let it = (ext == "it").then(|| it::Source::read(&data)).transpose()?;
    let mut module = decode_tracker(&data, &ext)?;
    let mut project = Project::empty();
    let roots: Vec<_> = extract_instruments(&mut module, &mut project, &ext, it.as_ref())
        .0
        .into_iter()
        .flatten()
        .collect();
    crate::bank::Bank::collect(&project, &roots)
}

fn tracker(data: &[u8], ext: &str) -> Result<Project> {
    let mut m = decode_tracker(data, ext)?;
    if ext == "s3m" {
        crate::tracker_mix::s3m_header_pans(data, &mut m);
    }
    let mut p = Project::empty();
    p.title = m.name.clone();
    p.song_info.description = m.comment.trim().to_owned();
    p.bpm = (m.default_bpm as f64).clamp(10., 999.);
    let it = (ext == "it").then(|| it::Source::read(data)).transpose()?;
    if let Some(source) = it {
        let (instruments, _) = extract_instruments(&mut m, &mut p, ext, Some(&source));
        it::arrange(&mut p, &m, &source, &instruments)?;
        p.details = serde_json::to_value(m).context("IT 모듈 메타데이터 변환")?;
        return Ok(p);
    }
    let fallback = p.factory("p0", "GM Piano", 60, Family::Keys)?;

    let (instruments, sample_pans) = extract_instruments(&mut m, &mut p, ext, None);
    let mapping: Vec<_> = instruments
        .into_iter()
        .map(|id| id.unwrap_or(fallback))
        .collect();
    let channels = m.get_num_channels();
    ensure!(channels > 0 && channels <= 256, "잘못된 채널 수");
    for i in 0..channels {
        p.track(&format!("CH {:02}", i + 1), fallback);
    }
    let slides = crate::tracker_mix::Slides::new(&m);
    let mut registers: Vec<_> = (0..channels)
        .map(|ch| {
            let defaults = m.channel_defaults.get(ch);
            p.tracks[ch].mute = defaults.is_some_and(|v| v.muted);
            let volume = defaults
                .and_then(|v| v.volume)
                .map_or(1., |v| crate::tracker_mix::fraction(v.as_q15_i16()));
            let pan = defaults
                .and_then(|v| v.panning)
                .map_or(0.5, |v| crate::tracker_mix::fraction(v.as_q15_i16()));
            crate::tracker_mix::Registers::new(volume, pan)
        })
        .collect();
    let mut last = vec![None::<usize>; channels];
    let mut inst = vec![fallback; channels];
    let mut bpm = p.bpm;
    let mut end = 0.;
    for e in m.timeline_map.entries.iter().filter(|e| e.song == 0) {
        let at = e.tick as f64 / 24.;
        end = at + e.speed_at_row as f64 / 24.;
        let tempo = (e.bpm_at_row as f64).clamp(10., 999.);
        if bpm != tempo {
            p.controls.push(Control {
                beat: at,
                action: Action::Tempo(tempo),
            });
            bpm = tempo
        }
        for (i, (c, id)) in m
            .row_at_with_playhead(0, e.pattern_idx as usize, e.row_idx as usize, e.tick)
            .into_iter()
            .enumerate()
        {
            if let Some(v) = id.and_then(|j| mapping.get(j)) {
                inst[i] = *v
            }
            let reg = &mut registers[i];
            if let Some(pitch) = c.event.pitch() {
                reg.key = (pitch.value() + 12).min(127);
            }
            let (patch_id, patch, _) = p.voice(inst[i], reg.key);
            let sample = (
                patch.default_level,
                (ext == "xm").then(|| sample_pans[patch_id]),
            );
            reg.row(&mut p, i, &c, sample, e, slides.row_rates(&m, i, e.tick));
            if (c.event.pitch().is_some() || c.event.is_release() || c.has_note_off_at_tick_zero())
                && let Some(idx) = last[i].take()
            {
                let n = &mut p.tracks[i].notes[idx];
                n.len = (at - n.at).max(0.001)
            }
            if let Some(pitch) = c.event.pitch() {
                let t = &mut p.tracks[i];
                if t.notes.is_empty() {
                    t.patch = inst[i]
                }
                last[i] = Some(t.notes.len());
                t.notes.push(Note {
                    pitch_curve: None,
                    articulation: None,
                    at,
                    len: 0.25,
                    key: (pitch.value() + 12).min(127),
                    strength: (c.event.velocity().raw().raw() as f32 / 32767.).clamp(0., 1.),
                    patch: Some(inst[i]),
                });
            }
        }
    }
    for (i, idx) in last.into_iter().enumerate() {
        if let Some(j) = idx {
            let n = &mut p.tracks[i].notes[j];
            n.len = (end - n.at).max(0.001)
        }
    }
    crate::tracker_mix::group_by_tick(&mut p.controls);
    p.details = serde_json::to_value(m).context("트래커 명령 변환")?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unused_mod_sample_can_be_added_without_importing_a_song() {
        // 31 sample headers, one empty four-channel pattern, four bytes of PCM.
        let mut bytes = vec![0u8; 1084 + 1024];
        bytes[20..24].copy_from_slice(b"bell");
        bytes[42..44].copy_from_slice(&2u16.to_be_bytes());
        bytes[45] = 64;
        bytes[950] = 1;
        bytes[1080..1084].copy_from_slice(b"M.K.");
        bytes.extend_from_slice(&[0, 64, 0, 192]);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample-only.MOD");
        fs::write(&path, bytes).unwrap();
        let mut dst = Project::studio();
        let old_tracks = dst.tracks.len();
        let (id, count) = instrument_bank(&path).unwrap().append(&mut dst).unwrap();
        assert_eq!(count, 1);
        assert_eq!(dst.tracks.len(), old_tracks);
        assert_eq!(dst.patches[id].name, "bell");
        assert_eq!(dst.voice(id, 60).2.pcm.as_slice(), &[0., 0.5, 0., -0.5]);
    }
    #[test]
    fn mod_volume_commands_override_sample_defaults_and_slide_on_ticks() {
        let mut bytes = vec![0u8; 1084 + 1024];
        bytes[42..44].copy_from_slice(&2u16.to_be_bytes());
        bytes[45] = 0; // Silent by default. C40 must still produce full volume.
        bytes[950] = 1;
        bytes[1080..1084].copy_from_slice(b"M.K.");
        let mut cell = |row: usize, ch: usize, value: [u8; 4]| {
            let at = 1084 + (row * 4 + ch) * 4;
            bytes[at..at + 4].copy_from_slice(&value);
        };
        cell(0, 0, [1, 0xac, 0x1c, 64]); // Note + sample 1 + C40.
        cell(0, 1, [1, 0xac, 0x10, 0]);
        cell(1, 0, [0, 0, 0xc, 32]); // Change a held note.
        cell(1, 2, [0, 0, 0xc, 32]); // Same tick, effect and value as channel 0.
        cell(1, 3, [0, 0, 0xc, 31]); // Nearby value must remain separate.
        cell(2, 2, [0, 0, 0xa, 2]); // Both slides change together on each tick.
        cell(2, 0, [0, 0, 0xa, 2]); // Down 2/64 on ticks 1 through 5.
        cell(3, 0, [0, 0, 0xe, 0xa1]); // Fine slide up once on tick 0.
        cell(4, 0, [0, 0, 0x10, 0]); // Lone instrument reloads default volume.
        bytes.extend_from_slice(&[0, 64, 0, 192]);
        // 실제 파일 열기 경로가 첫 박의 명령만 앨범으로 승격하는지 검사한다.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("start.mod");
        std::fs::write(&path, &bytes).unwrap();
        let imported = file(&path).unwrap();
        let project = tracker(&bytes, "mod").unwrap();
        let zero: Vec<_> = project
            .controls
            .iter()
            .filter(|c| c.beat == 0.)
            .map(|c| c.action.clone())
            .collect();
        assert!(!zero.is_empty());
        assert_eq!(imported.song_info.initial_controls, zero);
        assert!(imported.controls.iter().all(|c| c.beat > 0.));
        let mix = |track, parameter| {
            project
                .controls
                .iter()
                .filter_map(|c| match c.action {
                    Action::Mix {
                        ref tracks,
                        parameter: p,
                        percent,
                        ..
                    } if tracks.contains(&track) && p == parameter => {
                        Some(((c.beat * 24.).round() as u32, percent))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            mix(0, MixParameter::NoteVolume),
            vec![
                (0, 100.),
                (6, 50.),
                (13, 46.875),
                (14, 43.75),
                (15, 40.625),
                (16, 37.5),
                (17, 34.375),
                (18, 35.9375),
                (24, 0.)
            ]
        );
        for tick in [6, 13, 14, 15, 16, 17] {
            let groups: Vec<_> = project
                .controls
                .iter()
                .filter_map(|c| match &c.action {
                    Action::Mix {
                        tracks,
                        parameter: MixParameter::NoteVolume,
                        ..
                    } if c.beat == f64::from(tick) / 24. => Some(tracks.as_slice()),
                    _ => None,
                })
                .collect();
            assert_eq!(groups[0], [0, 2]);
            if tick == 6 {
                assert_eq!(groups[1..], [&[3][..]]);
            } else {
                assert_eq!(groups.len(), 1);
            }
        }
        assert_eq!(mix(1, MixParameter::NoteVolume), vec![(0, 0.)]);
        assert!((mix(0, MixParameter::Pan)[0].1 - 25.).abs() < 0.5);
        assert!((mix(1, MixParameter::Pan)[0].1 - 75.).abs() < 0.5);
        assert_eq!(project.tracks[0].volume, 100);
        assert_eq!(project.tracks[0].notes.len(), 1);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("automation.amm");
        project.save(&path).unwrap();
        let mut loaded = Project::open(&path).unwrap();
        assert_eq!(
            serde_json::to_value(&project.controls).unwrap(),
            serde_json::to_value(&loaded.controls).unwrap()
        );
        loaded.remove_track(0);
        loaded.validate().unwrap();
        assert!(loaded.controls.iter().any(|c|matches!(c.action,Action::Mix{ref tracks,parameter:MixParameter::Pan,percent, .. } if tracks.contains(&0) && percent>75.)));
    }
    #[test]
    fn s3m_volume_column_and_channel_volume_have_independent_registers() {
        let mut bytes = vec![0u8; 144];
        bytes[28..30].copy_from_slice(&[0x1a, 16]);
        bytes[32] = 1; // One order, no instruments, one pattern.
        bytes[36] = 1;
        bytes[40..44].copy_from_slice(&[0x20, 0x13, 2, 0]);
        bytes[44..48].copy_from_slice(b"SCRM");
        bytes[48..52].copy_from_slice(&[64, 6, 125, 0xb0]);
        bytes[64..96].fill(0xff);
        bytes[64] = 0;
        bytes[97] = 9; // Pattern at paragraph 9.
        bytes[53] = 252;
        bytes[99] = 0x2f; // Optional pan table overrides the default left channel.
        let mut pattern = vec![
            0xe0, 0x40, 0, 32, 13, 16, 0, // Volume 32 and M10.
            0x80, 14, 0x10, 0,
        ]; // N10 raises channel gain.
        pattern.extend([0; 62]);
        bytes.extend(((pattern.len() + 2) as u16).to_le_bytes());
        bytes.extend(pattern);
        let p = tracker(&bytes, "s3m").unwrap();
        assert!(p.controls.iter().any(|c|matches!(c.action,Action::Mix{ref tracks,parameter:MixParameter::Pan,percent:100., .. } if tracks.as_slice()==[0])));
        let values: Vec<_> = p
            .controls
            .iter()
            .filter_map(|c| match c.action {
                Action::Mix {
                    ref tracks,
                    parameter,
                    percent,
                    ..
                } if tracks.as_slice() == [0] && parameter != MixParameter::Pan => {
                    Some(((c.beat * 24.).round() as u32, parameter, percent))
                }
                _ => None,
            })
            .collect();
        assert!(values.contains(&(0, MixParameter::NoteVolume, 50.)));
        assert!(values.contains(&(0, MixParameter::Volume, 25.)));
        assert!(values.contains(&(7, MixParameter::Volume, 26.5625)));
        assert!(values.contains(&(11, MixParameter::Volume, 32.8125)));
    }
}
