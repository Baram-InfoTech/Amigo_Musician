use super::*;
use crate::{
    Player,
    bank::Bank,
    mixer::{RenderMode, Sound},
    performance::{NoteInput, Performance},
    project::{Control, Family, Note, PlayMode, Region},
    spatial::Layout,
};
use anyhow::Result;
const RATE: u32 = 16000;
fn song() -> Project {
    let mut p = Project::empty();
    p.bpm = 120.;
    let id = p.add(
        "lead",
        RATE,
        (0..RATE * 6)
            .map(|i| (2000. * (440. * std::f64::consts::TAU * i as f64 / RATE as f64).sin()) as i16)
            .collect(),
        69,
        Family::Strings,
    );
    p.patches[id].mode = PlayMode::Gate;
    p.track("lead", id);
    p.tracks[0].notes.push(Note {
        at: 0.,
        len: 8.,
        key: 69,
        strength: 1.,
        patch: None,
        articulation: None,
        pitch_curve: None,
    });
    p
}
fn identical(players: u8, sum: Sum) -> Settings {
    Settings {
        players,
        sum,
        ..Settings::solo()
    }
}
fn stem(p: Project) -> Vec<f32> {
    let mut player = Player::from_stem(p, 0, RATE).unwrap();
    player.play();
    let mut pcm = vec![0.; RATE as usize * 8];
    player.render(&mut pcm);
    pcm
}
fn rms(pcm: &[f32]) -> f64 {
    (pcm.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt()
}
#[test]
fn correlated_power_and_channel_override() {
    let mut p = song();
    let single = stem(p.clone());
    for (mode, ratio) in [(Sum::Natural, 2.), (Sum::Matched, 1.), (Sum::Raw, 4.)] {
        p.patches[0].ensemble = Some(identical(4, mode));
        let measured = rms(&stem(p.clone())) / rms(&single);
        assert!((measured - ratio).abs() < 0.0001, "{mode:?} {measured}");
    }
    p.tracks[0].ensemble = Some(Settings::solo());
    assert_eq!(stem(p), single);
}
#[test]
fn all_curves_and_repeated_keys() {
    let mut p = song();
    p.track("other", 0);
    for easing in Easing::ALL {
        p.controls = [(2., 2), (4., 8), (4., 6)]
            .into_iter()
            .map(|(beat, n)| Control {
                beat,
                action: Action::Ensemble {
                    tracks: vec![1, 0],
                    settings: identical(n, Sum::Natural),
                    easing,
                },
            })
            .collect();
        let lanes = lanes(&p);
        for lane in lanes.values() {
            let at = |beat| lane.at(Settings::solo(), beat).count;
            assert_eq!(at(0.), 1.);
            assert_eq!(at(2.), 2.);
            assert!((at(3.) - (2. + 4. * easing.amount(0.5)).clamp(1., 6.)).abs() < 0.0001);
            assert_eq!(at(4.), 6.);
        }
    }
}
#[test]
fn held_voice_changes_size_in_time_and_seek_matches() -> Result<()> {
    let mut p = song();
    p.controls.push(Control {
        beat: 2.,
        action: Action::Tempo(60.),
    });
    p.controls.push(Control {
        beat: 2.,
        action: Action::Ensemble {
            tracks: vec![0],
            settings: Settings::solo(),
            easing: Easing::Jump,
        },
    });
    p.controls.push(Control {
        beat: 4.,
        action: Action::Ensemble {
            tracks: vec![0],
            settings: identical(4, Sum::Natural),
            easing: Easing::Ease,
        },
    });
    let mut player = Player::from_project(p, RATE, Layout::Mono)?;
    player.play();
    let mut pcm = vec![0.; RATE as usize * 4];
    for b in pcm.chunks_mut(317) {
        player.render(b);
    }
    let before = rms(&pcm[4000..8000]);
    let mid = rms(&pcm[31000..33000]);
    let after = rms(&pcm[56000..60000]);
    assert!(
        mid > before * 1.3 && mid < after && (after / before - 2.).abs() < 0.03,
        "{before} {mid} {after}"
    );
    player.seek(3.);
    let mut segment = [0.; 1000];
    player.render(&mut segment);
    assert!(
        segment
            .iter()
            .zip(&pcm[32000..])
            .all(|(a, b)| (a - b).abs() < 1e-5)
    );
    Ok(())
}
#[test]
fn multi_sample_alternates_and_each_control_has_a_valid_range() -> Result<()> {
    let mut p = song();
    p.add("other", RATE, vec![1000; 2000], 69, Family::Strings);
    p.patches[0].regions = (0..2)
        .map(|i| Region {
            sequence: [i as u16 + 1, 2],
            ..Region::new(i)
        })
        .collect();
    for alternate in [false, true] {
        p.patches[0].ensemble = Some(Settings {
            alternate,
            ..Default::default()
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let mut perf = Performance::default();
        perf.on(&p, NoteInput::preview(1, 0, 69, 1.), &tx);
        let Sound::Section(batch) = rx.try_recv()? else {
            panic!("missing section")
        };
        let ids: Vec<_> = batch
            .into_iter()
            .map(|s| {
                if let Sound::On(note) = s {
                    note.patch_id
                } else {
                    panic!()
                }
            })
            .collect();
        assert_eq!(ids, if alternate { [0, 1, 0, 1] } else { [0; 4] });
    }
    for bad in [
        Settings {
            players: 0,
            ..Default::default()
        },
        Settings {
            players: 17,
            ..Default::default()
        },
        Settings {
            spread: f32::NAN,
            ..Default::default()
        },
        Settings {
            delay_ms: -1.,
            ..Default::default()
        },
    ] {
        p.tracks[0].ensemble = Some(bad);
        assert!(p.validate().is_err());
    }
    Ok(())
}

#[test]
fn bank_song_and_parallel_round_trip() -> Result<()> {
    let mut p = song();
    p.patches[0].ensemble = Some(Settings::default());
    let dir = tempfile::tempdir()?;
    let ami = dir.path().join("test.ami");
    Bank::collect(&p, &[0])?.save(&ami)?;
    let bank = Bank::open(&ami)?;
    assert_eq!(bank.patches[bank.roots[0]].ensemble, p.patches[0].ensemble);
    p.tracks[0].ensemble = Some(Settings {
        players: 8,
        ..Default::default()
    });
    p.tracks.resize(3, p.tracks[0].clone());
    p.song_info.initial_controls.push(Action::Ensemble {
        tracks: vec![0, 1],
        settings: Settings {
            players: 8,
            stable: false,
            ..Default::default()
        },
        easing: Easing::Jump,
    });
    let amm = dir.path().join("test.amm");
    p.save(&amm)?;
    let loaded = Project::open(&amm)?;
    assert_eq!(p.tracks, loaded.tracks);
    assert_eq!(
        p.song_info.initial_controls,
        loaded.song_info.initial_controls
    );
    let render = |song, mode, ch: usize| -> Result<Vec<f32>> {
        let mut player = Player::from_project(song, RATE, Layout::Surround71)?;
        player.set_render_mode(mode);
        player.play();
        let mut pcm = vec![0.; 8 * RATE as usize];
        for part in pcm.chunks_mut(8 * ch) {
            player.render(part);
        }
        Ok(pcm)
    };
    let a = render(p, RenderMode::Single, 256)?;
    let b = render(loaded, RenderMode::Dual, 113)?;
    assert!(rms(&a) > 0.);
    assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5));
    Ok(())
}

#[test]
fn independent_round_robin_samples_retain_their_energy() {
    let mut p = song();
    p.add(
        "second",
        RATE,
        (0..RATE * 6)
            .map(|i| (2000. * (660. * std::f64::consts::TAU * i as f64 / RATE as f64).sin()) as i16)
            .collect(),
        69,
        Family::Strings,
    );
    p.patches[0].regions = (0..2)
        .map(|i| Region {
            sequence: [i as u16 + 1, 2],
            ..Region::new(i)
        })
        .collect();
    let base = rms(&stem(p.clone()));
    p.tracks[0].ensemble = Some(identical(2, Sum::Natural));
    let ratio = rms(&stem(p)) / base;
    assert!((ratio - 2f64.sqrt()).abs() < 0.02, "{ratio}");
}

#[test]
fn audition_ignores_track_and_staggered_key_up_finishes_every_member() {
    use crate::mixer::Mixer;
    use std::sync::mpsc;
    let mut p = song();
    p.patches[0].ensemble = Some(Settings {
        delay_ms: 80.,
        ..Default::default()
    });
    p.tracks[0].ensemble = Some(Settings::solo());
    let (tx, rx) = mpsc::channel();
    let mut mixer = Mixer::new(RATE, 2);
    let mut perf = Performance::default();
    perf.live(&p, NoteInput::routed(1, 0, 0, 69, 1.), None, false, &tx);
    mixer.apply(rx.try_iter());
    assert_eq!(mixer.cursors().count(), 1);
    mixer.apply([Sound::Clear]);
    perf.live(&p, NoteInput::routed(2, 0, 0, 69, 1.), None, true, &tx);
    mixer.apply(rx.try_iter());
    assert_eq!(mixer.cursors().count(), 4);
    mixer.render(64, |_, _| {});
    assert_eq!(mixer.cursors().filter(|v| v.frame > 0).count(), 1);
    perf.off(2, &tx);
    mixer.apply(rx.try_iter());
    mixer.render(4800, |_, _| {});
    assert_eq!(mixer.cursors().count(), 0);
}

#[test]
fn player_identity_and_spatial_offsets_are_repeatable() {
    let mut s = Settings::default();
    for stable in [true, false] {
        s.stable = stable;
        let plan = Plan::new(Some(s), None, 0., 8.).unwrap();
        let a = Member::new(&plan, 0, 0, 0, 60);
        let b = Member::new(&plan, 0, 0, 1, 60);
        let right = Member::new(&plan, 3, 0, 0, 60);
        assert_eq!(a.pitch == b.pitch, stable);
        assert_ne!(a.pitch, right.pitch);
        let center = Some([0., 0.3, 0.1]);
        assert!(a.position(center).unwrap()[0] < 0.);
        assert!(right.position(center).unwrap()[0] > 0.);
    }
}

#[test]
fn uncapped_stem_routed_mix_and_editor_transfer_keep_every_member() -> Result<()> {
    use crate::mixer::{Mixer, VoicePolicy};
    let mut p = song();
    p.patches[0].ensemble = Some(identical(8, Sum::Natural));
    p.patches[0].gain = 0.005;
    let track = &mut p.tracks[0];
    track.notes.resize(32, track.notes[0].clone());
    track.effects.eq.enabled = true;
    track.effects.eq.db = [2., -1., 3.];
    let mut stem = Player::from_stem(p.clone(), 0, RATE)?;
    stem.play();
    let mut data = vec![0.; 2048];
    stem.render(&mut data);
    assert_eq!(stem.voice_stats().active, 256);
    p.tracks.push(p.tracks[0].clone());
    p.tracks[1].effects = Default::default();
    let render = |mode| -> Result<_> {
        let mut player = Player::from_project(p.clone(), RATE, Layout::Stereo)?;
        player.set_render_mode(mode);
        player.play();
        let mut pcm = vec![0.; 4096];
        player.render(&mut pcm);
        assert_eq!(player.voice_stats().active, 512);
        assert_eq!(player.voice_stats().omitted, 0);
        Ok((player, pcm))
    };
    let (_, reference) = render(RenderMode::Single)?;
    let (mut player, pcm) = render(RenderMode::Threads(8))?;
    assert!(rms(&reference) > 0.);
    assert!(pcm.iter().zip(reference).all(|(a, b)| (a - b).abs() < 1e-5));
    let mut mixer = Mixer::with_output(RATE, Layout::Stereo);
    player.attach_to_mixer(&mut mixer);
    assert_eq!(mixer.cursors().count(), 512);
    mixer.set_voice_policy(VoicePolicy::Fixed(64));
    assert_eq!(mixer.voice_stats().active, 64);
    assert_eq!(mixer.voice_stats().omitted, 448);
    mixer.set_voice_policy(VoicePolicy::Auto);
    for _ in 0..3 {
        mixer.observe_render(std::time::Duration::from_millis(32), 256);
    }
    assert_eq!(mixer.voice_stats().active, 24);
    Ok(())
}
