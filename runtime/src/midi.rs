//! Standard MIDI Files rendered through the same General MIDI instruments as the editor.
mod export;
use crate::project::*;
use anyhow::{Result, bail, ensure};
pub use export::write;
use std::collections::{BTreeMap, HashMap, VecDeque};

pub struct Sequence {
    pub project: Project,
    pub end: f64,
}

fn channel_control(cc: u8) -> Option<MixParameter> {
    match cc {
        7 => Some(MixParameter::Volume),
        10 => Some(MixParameter::Pan),
        _ => MixParameter::from_cc(cc),
    }
}

// MIDI 가사는 한 구절이 여러 음절 이벤트로 나뉠 수 있다. 줄바꿈이 있는 트랙은
// 첫 음절을 줄 시각으로, 이어지는 음절을 A2 표식으로 보존한다.
fn midi_lyrics(tracks: BTreeMap<usize, Vec<(f64, String)>>, project: &Project) -> String {
    if tracks.is_empty() {
        return String::new();
    }
    let time = crate::SongTime::new(project, 0);
    let stamp =
        |beat| crate::lyrics::format_timestamp_ms((time.seconds(beat) * 1000.).round() as u64);
    let mut lines = Vec::new();
    for events in tracks.into_values() {
        if !events.iter().any(|(_, text)| text.contains('\n')) {
            lines.extend(events);
            continue;
        }
        let mut start = 0.;
        let mut line = String::new();
        for (beat, text) in events {
            for (i, part) in text.split('\n').enumerate() {
                if i > 0 && !line.is_empty() {
                    lines.push((start, std::mem::take(&mut line)));
                }
                if line.is_empty() {
                    start = beat;
                } else if !part.is_empty() {
                    line.push_str(&format!("<{}>", stamp(beat)));
                }
                line.push_str(part);
            }
        }
        if !line.is_empty() {
            lines.push((start, line));
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
        .into_iter()
        .map(|(beat, text)| format!("[{}]{}", stamp(beat), text))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn read(data: &[u8], retain_metadata: bool) -> Result<Sequence> {
    use midly::{MetaMessage, MidiMessage::*, Smf, Timing, TrackEventKind::*};
    let smf = Smf::parse(data)?;
    let Timing::Metrical(div) = smf.header.timing else {
        bail!("SMPTE 시간 기반 MIDI는 지원하지 않습니다")
    };
    ensure!(div.as_int() > 0, "잘못된 분해능");
    ensure!(
        smf.header.format != midly::Format::Sequential,
        "독립 시퀀스 MIDI Type 2는 병합할 수 없습니다"
    );
    let mut end_tick = 0;
    let mut p = Project::empty();
    p.bpm = 120.;
    let mut events = vec![];
    let mut names = HashMap::new();
    for (ti, track) in smf.tracks.iter().enumerate() {
        let mut tick = 0u64;
        for e in track {
            tick += u64::from(e.delta.as_int());
            if let Meta(MetaMessage::TrackName(n)) = e.kind {
                names.insert(ti, String::from_utf8_lossy(n).into_owned());
            }
            events.push((tick, ti, e.kind));
        }
        end_tick = end_tick.max(tick);
    }
    events.sort_by_key(|e| e.0);
    if let Some(name) = names.get(&0).filter(|s| !s.trim().is_empty()) {
        p.title = name.clone();
    }
    let mut programs = [0u8; 16];
    let mut cache = HashMap::new();
    let mut tracks = HashMap::new();
    let mut active: HashMap<(u8, u8), VecDeque<(usize, usize)>> = HashMap::new();
    let mut extra = vec![];
    let mut controllers = Vec::new();
    let mut lyrics: BTreeMap<usize, Vec<(f64, String)>> = BTreeMap::new();
    for (tick, ti, e) in events {
        let at = tick as f64 / div.as_int() as f64;
        if let Meta(meta) = e {
            match meta {
                MetaMessage::Lyric(bytes) => lyrics.entry(ti).or_default().push((
                    at,
                    String::from_utf8_lossy(bytes)
                        .replace("\r\n", "\n")
                        .replace('\r', "\n"),
                )),
                MetaMessage::Text(bytes) => {
                    if !p.song_info.description.is_empty() {
                        p.song_info.description.push('\n');
                    }
                    p.song_info
                        .description
                        .push_str(&String::from_utf8_lossy(bytes));
                }
                _ => {}
            }
        }
        match e {
            Meta(MetaMessage::Tempo(t)) if t.as_int() > 0 => {
                let bpm = (60_000_000. / t.as_int() as f64).clamp(10., 999.);
                if tick == 0 {
                    p.bpm = bpm
                }
                p.controls.push(Control {
                    beat: at,
                    action: Action::Tempo(bpm),
                })
            }
            Midi { channel, message } => {
                let ch = channel.as_int();
                match message {
                    Controller { controller, value }
                        if channel_control(controller.as_int()).is_some() =>
                    {
                        controllers.push((
                            at,
                            ch,
                            channel_control(controller.as_int()).unwrap(),
                            f32::from(value.as_int()) / 127.,
                        ));
                    }
                    Aftertouch { key, vel } => controllers.push((
                        at,
                        ch,
                        MixParameter::KeyPressure(key.as_int()),
                        f32::from(vel.as_int()) / 127.,
                    )),
                    ChannelAftertouch { vel } => controllers.push((
                        at,
                        ch,
                        MixParameter::Pressure,
                        f32::from(vel.as_int()) / 127.,
                    )),
                    PitchBend { bend } => {
                        controllers.push((at, ch, MixParameter::Bend, bend_value(bend.0.as_int())))
                    }
                    ProgramChange { program } => {
                        programs[ch as usize] = program.as_int();
                        if retain_metadata {
                            extra.push(serde_json::json!([
                                tick,
                                ti,
                                ch,
                                "program",
                                program.as_int()
                            ]));
                        }
                    }
                    NoteOn { key, vel } if vel.as_int() > 0 => {
                        let k = key.as_int();
                        let (asset, root, family) = if ch == 9 {
                            (format!("d{}", k.clamp(35, 81)), k, Family::Drums)
                        } else {
                            (format!("p{}", programs[ch as usize]), 60, Family::Keys)
                        };
                        let patch = if let Some(&i) = cache.get(&asset) {
                            i
                        } else {
                            let id = p.factory(&asset, &format!("GM {asset}"), root, family)?;
                            cache.insert(asset, id);
                            id
                        };
                        let t = *tracks.entry((ti, ch)).or_insert_with(|| {
                            p.track(
                                &format!(
                                    "{} · {}",
                                    names.get(&ti).map_or("MIDI", String::as_str),
                                    ch + 1
                                ),
                                patch,
                            )
                        });
                        let notes = &mut p.tracks[t].notes;
                        active
                            .entry((ch, k))
                            .or_default()
                            .push_back((t, notes.len()));
                        notes.push(Note {
                            pitch_curve: None,
                            articulation: None,
                            at,
                            len: 0.25,
                            key: k,
                            strength: f32::from(vel.as_int()) / 127.,
                            patch: Some(patch),
                        });
                    }
                    NoteOff { key, .. } | NoteOn { key, .. } => {
                        let k = key.as_int();
                        if let Some((track, i)) =
                            active.get_mut(&(ch, k)).and_then(VecDeque::pop_front)
                        {
                            let n = &mut p.tracks[track].notes[i];
                            n.len = (at - n.at).max(0.001)
                        }
                    }
                    other if retain_metadata => {
                        extra.push(serde_json::json!([tick, ti, ch, format!("{other:?}")]))
                    }
                    _ => {}
                }
            }
            other if retain_metadata => {
                extra.push(serde_json::json!([tick, ti, format!("{other:?}")]))
            }
            _ => {}
        }
    }
    let mut lanes_by_channel = [const { Vec::new() }; 16];
    for ((_, channel), lane) in tracks {
        lanes_by_channel[usize::from(channel)].push(lane);
    }
    for lanes in &mut lanes_by_channel {
        lanes.sort_unstable();
    }
    for (beat, ch, parameter, value) in controllers {
        let targets = &lanes_by_channel[usize::from(ch)];
        if !targets.is_empty() {
            p.controls.push(Control {
                beat,
                action: Action::Mix {
                    easing: crate::spatial::Easing::Jump,
                    tracks: targets.clone(),
                    parameter,
                    percent: value * 100.,
                },
            });
        }
    }
    ensure!(!p.tracks.is_empty(), "MIDI 음표가 없습니다");
    p.details = serde_json::json!({"source":"midi","ppqn":div.as_int(),"events":extra});
    let end = (end_tick as f64 / div.as_int() as f64).max(
        p.tracks
            .iter()
            .flat_map(|t| &t.notes)
            .map(|n| n.at + n.len)
            .fold(0., f64::max),
    );
    p.collect_imported_start();
    p.song_info.lyrics = midi_lyrics(lyrics, &p);
    Ok(Sequence { project: p, end })
}

#[cfg(test)]
mod expressive_tests {
    use super::*;

    #[test]
    fn lyric_events_keep_line_starts_across_tempo_changes() {
        let track = [
            0, 0x90, 60, 90, 48, 0xff, 5, 2, b'H', b'e', 48, 0xff, 5, 3, b'l', b'l', b'o', 0, 0xff,
            0x51, 3, 0x0f, 0x42, 0x40, // 1초에 한 박
            96, 0xff, 5, 4, b'\r', b'B', b'y', b'e', 1, 0x80, 60, 0, 0, 0xff, 0x2f, 0,
        ];
        let mut smf = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
        smf.extend((track.len() as u32).to_be_bytes());
        smf.extend(track);
        let p = read(&smf, false).unwrap().project;
        assert_eq!(
            p.song_info.lyrics,
            "[00:00.250]He<00:00.500>llo\n[00:01.500]Bye"
        );
        let lyrics = crate::lyrics::Lyrics::parse(&p.song_info.lyrics);
        assert_eq!(lyrics.frame(0.5, 3.).unwrap().line(0).unwrap().sung, "Hel");
    }

    #[test]
    fn channel_pressure_bend_and_wheel_are_timed_track_controls() {
        // Type 0, 96 ticks/beat: note-on followed by pressure, full bend,
        // centred bend, wheel and brightness while the note is held.
        let track = [
            0, 0x90, 60, 90, 12, 0xd0, 95, 12, 0xe0, 127, 127, 12, 0xe0, 0, 64, 12, 0xb0, 1, 100,
            12, 0xb0, 74, 32, 36, 0x80, 60, 0, 0, 0xff, 0x2f, 0,
        ];
        let mut smf = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
        smf.extend((track.len() as u32).to_be_bytes());
        smf.extend(track);
        let project = read(&smf, false).unwrap().project;
        let expected = [
            (MixParameter::Pressure, 95. / 127.),
            (MixParameter::Bend, 1.),
            (MixParameter::Bend, 0.5),
            (MixParameter::Wheel, 100. / 127.),
            (MixParameter::Brightness, 32. / 127.),
        ];
        assert_eq!(project.controls.len(), expected.len());
        for (i, (c, (p, v))) in project.controls.iter().zip(expected).enumerate() {
            assert_eq!(c.beat, (i + 1) as f64 / 8.);
            assert!(
                matches!(&c.action,Action::Mix { tracks,parameter,percent, .. }
                if tracks==&[0] && *parameter==p && (*percent-v*100.).abs()<0.0001)
            );
        }
    }
}
