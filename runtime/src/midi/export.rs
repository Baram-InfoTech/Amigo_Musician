//! 악보 교환용 SMF 1. 반복 경로 대신 편집 타임라인의 각 음표를 한 번 기록한다.
use crate::{
    metronome::Meter,
    project::{Action, Family, MixParameter as Param, Project},
    spatial::Easing,
};
use anyhow::{Result, ensure};
use midly::{
    Format, Header, MetaMessage as Meta, MidiMessage as Msg, Smf, Timing, TrackEvent,
    TrackEventKind as Event,
};
use std::collections::BTreeMap;

const PPQ: u32 = 960;
type Events<'a> = Vec<(u64, u8, Event<'a>)>;
fn tick(beat: f64) -> u64 {
    (beat * f64::from(PPQ)).round() as u64
}
fn finish<'a>(mut events: Events<'a>) -> Result<Vec<TrackEvent<'a>>> {
    // 같은 틱의 note-off를 재타건보다 먼저 기록한다. 동일 우선순위의 명령 순서는 유지한다.
    events.sort_by_key(|e| (e.0, e.1));
    let mut last = 0;
    let mut track = Vec::with_capacity(events.len() + 1);
    for (at, _, kind) in events {
        let dt = at - last;
        ensure!(dt < 1 << 28, "MIDI Δt > 0x0fffffff");
        track.push(TrackEvent {
            delta: (dt as u32).into(),
            kind,
        });
        last = at;
    }
    track.push(TrackEvent {
        delta: 0.into(),
        kind: Event::Meta(Meta::EndOfTrack),
    });
    Ok(track)
}

fn message(param: Param, percent: f32) -> Option<Msg> {
    let level = (percent * 0.01).clamp(0., 1.);
    let value = ((level * 127.).round() as u8).into();
    let cc = match param {
        Param::Volume => 7,
        Param::Pan => 10,
        Param::Pedal => 64,
        Param::Wheel => 1,
        Param::Dynamics => 2,
        Param::Expression => 11,
        Param::Brightness => 74,
        Param::MidiCc(k) if k < 120 => k,
        Param::KeyPressure(k) => {
            return Some(Msg::Aftertouch {
                key: k.into(),
                vel: value,
            });
        }
        Param::Pressure => return Some(Msg::ChannelAftertouch { vel: value }),
        Param::Bend => {
            return Some(Msg::PitchBend {
                bend: midly::PitchBend(((level * 16383.).round() as u16).into()),
            });
        }
        _ => return None,
    };
    Some(Msg::Controller {
        controller: cc.into(),
        value,
    })
}

fn program(name: &str) -> Option<u8> {
    match name {
        "Studio Piano" => Some(0),
        "Finger Bass" => Some(33),
        "Wood Flute" => Some(73),
        _ => name.strip_prefix("GM p")?.parse().ok().filter(|v| *v < 128),
    }
}

type Lane = BTreeMap<u64, (f32, Easing)>;
fn automation(param: Param, points: &Lane, mut send: impl FnMut(u64, Msg)) {
    let mut prev = 0;
    let mut from = param.initial();
    let mut last = None;
    for (&end, &(to, easing)) in points {
        // 일반 구간은 1/24박 간격으로, 긴 구간은 최대 4096개로 제한한다.
        let steps = if param.continuous() && easing != Easing::Jump {
            (end - prev).div_ceil(u64::from(PPQ / 24)).clamp(1, 4096)
        } else {
            1
        };
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let value = if i == steps {
                to
            } else {
                from + (to - from) * easing.amount(t)
            };
            if let Some(msg) = message(param, value)
                && (last != Some(msg) || i == steps)
            {
                send(
                    prev + ((end - prev) as u128 * u128::from(i) / u128::from(steps)) as u64,
                    msg,
                );
                last = Some(msg);
            }
        }
        prev = end;
        from = to;
    }
}

/// 현재 편집 악보를 SMF 형식 1로 변환한다. 음색 합성, 반복 점프, 공간 처리는 포함하지 않는다.
pub fn write(p: &Project, meter: Meter) -> Result<Vec<u8>> {
    let mut smf = Smf::new(Header::new(
        Format::Parallel,
        Timing::Metrical((PPQ as u16).into()),
    ));
    let signature = if meter == Meter::SixEight {
        Meta::TimeSignature(6, 3, 36, 8)
    } else {
        Meta::TimeSignature(meter.pulses_per_bar(), 2, 24, 8)
    };
    let mut conductor = vec![
        (0, 0, Event::Meta(Meta::TrackName(p.title.as_bytes()))),
        (0, 0, Event::Meta(signature)),
    ];
    let mut tempos = BTreeMap::from([(0, p.bpm)]);
    let mut lanes = vec![BTreeMap::<Param, Lane>::new(); p.tracks.len()];
    for (beat, action) in p.control_events() {
        match action {
            Action::Tempo(bpm) => {
                tempos.insert(tick(beat), *bpm);
            }
            Action::Mix {
                parameter,
                percent,
                easing,
                tracks,
            } => {
                for &id in tracks {
                    if let Some(track) = lanes.get_mut(id) {
                        track
                            .entry(*parameter)
                            .or_default()
                            .insert(tick(beat), (*percent, *easing));
                    }
                }
            }
            _ => {}
        }
    }
    for (at, bpm) in tempos {
        let us = (60000000. / bpm).round() as u32;
        ensure!((1..=0xffffff).contains(&us), "MIDI BPM: {bpm}");
        conductor.push((at, 1, Event::Meta(Meta::Tempo(us.into()))));
    }
    smf.tracks.push(finish(conductor)?);
    let (mut melodic, mut drums) = (0usize, 0usize);
    for (t, mut controls) in p.tracks.iter().zip(lanes) {
        if !t.notes.is_empty() && t.notes.iter().all(|n| p.clip_patch(t, n).is_some()) {
            continue;
        }
        let patch = &p.patches[t.patch];
        // GM 타악기는 포트마다 10번 채널을 예약한다. 대편성 곡은 MIDI 포트를 늘린다.
        let (port, channel) = if patch.family == Family::Drums {
            drums += 1;
            (drums - 1, 9)
        } else {
            let ch = (melodic % 15) as u8;
            melodic += 1;
            ((melodic - 1) / 15, if ch >= 9 { ch + 1 } else { ch })
        };
        ensure!(port < 128, "MIDI ports > 128");
        let mut events = vec![
            (0, 0, Event::Meta(Meta::TrackName(t.name.as_bytes()))),
            (0, 0, Event::Meta(Meta::MidiPort((port as u8).into()))),
            (
                0,
                0,
                Event::Meta(Meta::InstrumentName(patch.name.as_bytes())),
            ),
        ];
        let mut push = |at, priority, message| {
            events.push((
                at,
                priority,
                Event::Midi {
                    channel: channel.into(),
                    message,
                },
            ))
        };
        if channel != 9
            && let Some(pg) = program(&patch.name)
        {
            push(0, 1, Msg::ProgramChange { program: pg.into() });
        }
        // 아미고의 채널 페이더와 곡 제어 음량은 곱해진다. CC7로 변환할 때도
        // 두 값을 합성하되 음소거와 솔로는 작업 중 모니터 설정이므로 내보내지 않는다.
        let volume = controls.entry(Param::Volume).or_default();
        volume.entry(0).or_insert((100., Easing::Jump));
        for (value, _) in volume.values_mut() {
            *value *= f32::from(t.volume) / 100.;
        }
        for (param, lane) in controls {
            automation(param, &lane, |at, msg| push(at, 2, msg));
        }
        for n in &t.notes {
            if n.strength <= 0. || p.clip_patch(t, n).is_some() {
                continue;
            }
            let at = tick(n.at);
            let end = tick(n.at + n.len).max(at.saturating_add(1));
            let key = n.key.into();
            push(
                at,
                3,
                Msg::NoteOn {
                    key,
                    vel: ((n.strength * 127.).round().clamp(1., 127.) as u8).into(),
                },
            );
            push(end, 1, Msg::NoteOff { key, vel: 0.into() });
        }
        smf.tracks.push(finish(events)?);
    }
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Control, Note};
    #[test]
    fn roundtrip() {
        let mut p = Project::studio();
        p.song_info.initial_controls.push(Action::Tempo(99.));
        p.controls.push(Control {
            beat: 2.,
            action: Action::Tempo(140.),
        });
        for (i, t) in p.tracks.iter_mut().enumerate() {
            for at in [0.5, 0.] {
                t.notes.push(Note {
                    at,
                    len: 0.5,
                    strength: 0.7,
                    key: if i == 3 { 38 } else { 60 },
                    patch: None,
                    pitch_curve: None,
                    articulation: None,
                });
            }
        }
        p.tracks[0].volume = 50;
        p.controls.push(Control {
            beat: 1.,
            action: Action::Mix {
                tracks: vec![0],
                parameter: Param::Volume,
                percent: 60.,
                easing: Easing::Ease,
            },
        });
        let bytes = write(&p, Meter::SixEight).unwrap();
        let smf = Smf::parse(&bytes).unwrap();
        assert_eq!(smf.tracks.len(), 5);
        let volumes: Vec<_> = smf.tracks[1]
            .iter()
            .filter_map(|e| match e.kind {
                Event::Midi {
                    message: Msg::Controller { controller, value },
                    ..
                } if controller.as_int() == 7 => Some(value.as_int()),
                _ => None,
            })
            .collect();
        assert_eq!(volumes.first(), Some(&64));
        assert_eq!(volumes.last(), Some(&38));
        assert!(
            smf.tracks[4]
                .iter()
                .any(|e| matches!(e.kind,Event::Midi{channel,..} if channel.as_int()==9))
        );
        assert!(
            smf.tracks[0]
                .iter()
                .any(|e| matches!(e.kind, Event::Meta(Meta::TimeSignature(6, 3, 36, 8))))
        );
        let seq = super::super::read(&bytes, true).unwrap();
        assert!((seq.project.bpm - 99.).abs() < 0.001);
        assert!(
            seq.project
                .control_events()
                .any(|(at, a)| at == 2. && matches!(a,Action::Tempo(b) if (b-140.).abs()<0.001))
        );
        assert_eq!(seq.project.tracks.len(), 4);
        for (i, t) in seq.project.tracks.iter().enumerate() {
            assert_eq!(t.notes.len(), 2);
            assert_eq!(t.notes[1].at, 0.5);
            assert_eq!(t.notes[0].len, 0.5);
            assert_eq!(t.notes[0].key, if i == 3 { 38 } else { 60 });
        }
    }
    #[test]
    fn automation_reaches_end_including_jump() {
        for curve in Easing::ALL {
            let mut samples = Vec::new();
            automation(
                Param::Pan,
                &BTreeMap::from([(960, (100., curve))]),
                |t, m| samples.push((t, m)),
            );
            assert_eq!(
                samples.last(),
                Some(&(960, message(Param::Pan, 100.).unwrap()))
            );
            assert_eq!(samples.len() == 1, curve == Easing::Jump);
        }
    }
}
