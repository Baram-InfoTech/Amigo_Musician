use super::*;
use crate::project::{Action, Control, Note};
fn note(at: f64, len: f64) -> Note {
    Note {
        at,
        len,
        key: 60,
        strength: 0.75,
        patch: None,
        pitch_curve: None,
        articulation: None,
    }
}
#[test]
fn score_offsets_follow_tempo_and_retrigger_order() {
    let mut p = Project::studio();
    p.bpm = 120.;
    p.controls.push(Control {
        beat: 1.,
        action: Action::Tempo(60.),
    });
    let list = score(
        &[note(0., 1.), note(1., 1.)],
        &SongTime::new(&p, 48000),
        48000,
    );
    assert_eq!(
        list.iter()
            .map(|(at, e)| (*at, e.on, e.offset, e.id))
            .collect::<Vec<_>>(),
        vec![
            (0, true, 0, 0),
            (24000, false, 192, 0),
            (24000, true, 192, 1),
            (72000, false, 64, 1)
        ]
    );
}
#[test]
fn latency_across_blocks_and_tail_have_exact_frame_counts() -> Result<()> {
    let job = Job {
        rate: 48000,
        frames: 600,
        volume: 1.,
        input: None,
        notes: vec![],
    };
    let mut pos = 0;
    let output = render(job, 513, 101, |_, _| {
        Ok(std::array::from_fn(|_| {
            let value = pos as f32 / 10000.;
            pos += 1;
            [value, -value]
        }))
    })?;
    assert_eq!(output.frames(), 701);
    assert_eq!(&output.pcm[..2], &[0.0513, -0.0513]);
    assert_eq!(&output.pcm[1400..], &[0.1213, -0.1213]);
    Ok(())
}
#[test]
fn wire_rejects_invalid_samples_and_preserves_block_edges() -> Result<()> {
    let mut data = Vec::new();
    let mut pcm = SILENCE;
    pcm[255] = [0.5, -0.5];
    write_pcm(&mut data, &pcm)?;
    assert_eq!(read_pcm(&mut data.as_slice())?, pcm);
    assert!(read_pcm(&mut &data[1..]).is_err());
    data[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(read_pcm(&mut data.as_slice()).is_err());
    Ok(())
}
#[cfg(target_os = "linux")]
#[test]
#[ignore = "AMIGO_TEST_BIN에 빌드한 뮤지션의 절대 경로 지정, cc 필요"]
fn live_worker_and_freeze() -> Result<()> {
    let binary = PathBuf::from(std::env::var_os("AMIGO_TEST_BIN").context("AMIGO_TEST_BIN")?);
    let dir = tempfile::tempdir()?;
    for synth in [false, true] {
        let file = dir
            .path()
            .join(if synth { "synth.clap" } else { "effect.clap" });
        let build = Command::new("cc")
            .args([
                "-shared",
                "-fPIC",
                if synth { "-DSYNTH=1" } else { "-DSYNTH=0" },
                "tools/fixtures/clap-probe.c",
                "-o",
            ])
            .arg(&file)
            .status()?;
        ensure!(build.success(), "시험 플러그인 컴파일 실패");
        let (session, mut slot) = Session::launch(binary.clone(), file, 0, 48000)?;
        assert_eq!(session.info.instrument, synth);
        assert_eq!((session.info.latency, session.info.tail), (13, 389));
        assert!(session.info.floating);
        session.editor();
        std::thread::sleep(Duration::from_millis(35));
        session.editor();
        session.set(session.info.params[0].id, 0.25);
        std::thread::sleep(Duration::from_millis(20));
        slot.on(42, 60, 0.75);
        let mut live = Vec::new();
        for block in 0..8 {
            if block == 1 {
                slot.off(42);
            }
            for _ in 0..BLOCK {
                let mut signal = [1., -1.];
                slot.frame(&mut signal, 1.);
                live.push(signal);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(session.misses.load(Relaxed), 0);
        let expected = if synth { [0.1875; 2] } else { [0.25, -0.25] };
        assert_eq!(live[4 * BLOCK + 12], [0.; 2]);
        assert_eq!(live[4 * BLOCK + 13], expected);
        if synth {
            assert_eq!(live[5 * BLOCK + 13], [0.; 2]);
        }
        let mut p = Project::studio();
        p.bpm = 120.;
        p.tracks[0].notes.push(note(0.25, 0.5));
        let raw = crate::audio_export::sample_range(p.clone(), 0, [0., p.playback_end()])?;
        let frozen = Session::chain(std::slice::from_ref(&session), 0).unwrap().1(p)?;
        assert_eq!(frozen.frames(), raw.frames() + 389);
        for (i, v) in frozen.pcm.iter().enumerate() {
            let expected = if synth {
                if (6000..18000).contains(&(i / 2)) {
                    0.1875
                } else {
                    0.
                }
            } else {
                raw.pcm.get(i).copied().unwrap_or(0.) * 0.25
            };
            assert_eq!(*v, expected, "sample {i}");
        }
    }
    let open = || Session::launch(binary.clone(), dir.path().join("effect.clap"), 0, 48000);
    let (a, mut bridge_a) = open()?;
    let (b, mut bridge_b) = open()?;
    let pair = [a, b];
    for (s, v) in pair.iter().zip([0.5, 0.25]) {
        s.set(s.info.params[0].id, v);
    }
    std::thread::sleep(Duration::from_millis(20));
    // 두 프로세스가 각각 네 블록과 13프레임씩 지연시킨 뒤 두 게인이 곱해진다.
    let mut stream = vec![];
    for _ in 0..12 {
        for _ in 0..BLOCK {
            let mut pair = [1., -1.];
            bridge_a.frame(&mut pair, 1.);
            bridge_b.frame(&mut pair, 1.);
            stream.push(pair);
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    assert_eq!(stream[2 * BUFFER_FRAMES + 25], [0.; 2]);
    assert_eq!(stream[2 * BUFFER_FRAMES + 26], [0.125, -0.125]);
    let mut p = Project::studio();
    p.tracks[0].notes.push(note(0.25, 0.5));
    let raw = crate::audio_export::sample_range(p.clone(), 0, [0., p.playback_end()])?;
    assert!(Session::chain(&pair, 1).is_none());
    let frozen = Session::chain(&pair, 0).unwrap().1(p.clone())?;
    assert_eq!(frozen.frames(), raw.frames() + 778);
    for (a, b) in frozen.pcm.iter().zip(raw.pcm.iter()) {
        assert_eq!(*a, *b * 0.125);
    }
    pair[0].bypass.store(true, Relaxed);
    let frozen = Session::chain(&pair, 0).unwrap().1(p)?;
    assert_eq!(frozen.frames(), raw.frames() + 389);
    for (a, b) in frozen.pcm.iter().zip(raw.pcm.iter()) {
        assert_eq!(*a, *b * 0.25);
    }
    Ok(())
}

// 실제 편집기 재생 경로에서 첫 음, 음소거, 음소거 해제와 마지막 음 끝를 확인한다.
#[test]
fn editor_routes_only_the_selected_channel_to_preview() -> Result<()> {
    use amm_runtime::{
        Player,
        fx::Meters,
        mixer::{Mixer, Sound},
        spatial::Layout,
    };
    struct TestSlot(Option<u64>);
    impl Preview for TestSlot {
        fn track(&self) -> usize {
            0
        }
        fn on(&mut self, id: u64, key: u8, _: f32) {
            assert_eq!(key, 60);
            self.0 = Some(id);
        }
        fn off(&mut self, id: u64) {
            if self.0 == Some(id) {
                self.0 = None;
            }
        }
        fn reset(&mut self) {
            self.0 = None;
        }
        fn frame(&mut self, signal: &mut [f32], gain: f32) {
            signal.fill(if self.0.is_some() { 0.25 * gain } else { 0. });
        }
    }
    let mut p = Project::studio();
    p.bpm = 120.;
    p.tracks[0].notes = vec![note(0., 0.25)];
    let mut levels = p.channel_levels();
    let mut mixer = Mixer::with_output(48000, Layout::Stereo);
    mixer.apply([Sound::ChannelLevels(levels.clone())]);
    mixer.preview(Some(Box::new(TestSlot(None))));
    let mut player = Player::from_project(p, 48000, Layout::Stereo)?;
    player.monitor(Meters::new(1));
    player.seek(0.);
    player.attach_to_mixer(&mut mixer);
    let mut render = |mixer: &mut Mixer, frames| {
        let mut last = 0.;
        player.render_editor(mixer, frames, |_, out| last = out[0]);
        last
    };
    assert!(render(&mut mixer, 256) > 0.1);
    levels[0] = 0.;
    mixer.apply([Sound::ChannelLevels(levels.clone())]);
    assert_eq!(render(&mut mixer, 256), 0.);
    levels[0] = 1.;
    mixer.apply([Sound::ChannelLevels(levels)]);
    assert!(render(&mut mixer, 256) > 0.1);
    assert_eq!(render(&mut mixer, 6000), 0.);
    Ok(())
}
