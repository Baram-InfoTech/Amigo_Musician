//! 앱에서 읽는 AMM을 메모리에서만 수정한다. 측정 결과에 원곡 자체의 잔향으로 오인되지 않게 표시한다.
use super::*;
use amm_runtime::{
    checkpoint::Cache,
    project::{Pcm, PcmFormat, Sample},
};

fn hall(mut p: Project) -> Project {
    let mut state = 41u32;
    let pcm = (0..RATE * 4)
        .map(|n| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state as i32 as f32 / i32::MAX as f32) * (-3.5 * n as f32 / (RATE * 2) as f32).exp()
        })
        .collect();
    let id = p.add_sample(
        "test IR",
        Sample {
            rate: RATE,
            channels: 2,
            format: PcmFormat::F32,
            source: String::new(),
            pcm: Arc::new(Pcm::from_values(pcm)),
        },
        60,
        Family::Keys,
    );
    let console = &mut p.song_info.console;
    console.impulse = Some(id);
    console.tracks.resize(p.tracks.len(), Default::default());
    for route in &mut console.tracks {
        route.sends[2] = 0.3;
    }
    p
}

fn compare(a: &[f32], b: &[f32]) -> (f32, f64) {
    assert_eq!(a.len(), b.len());
    let mut max = 0f32;
    let mut sum = 0.;
    for (&a, &b) in a.iter().zip(b) {
        assert!(a.is_finite() && b.is_finite());
        max = max.max((a - b).abs());
        sum += f64::from(a - b).powi(2);
    }
    (max, (sum / a.len() as f64).sqrt())
}
fn engine(p: &Project, batch: usize) -> Player {
    let mut e = Player::from_project(p.clone(), RATE, Layout::Stereo).unwrap();
    if batch > 0 {
        assert!(
            crate::audio_gpu::install(&mut e, batch),
            "실제 GPU 및 긴 IR 필요"
        );
    }
    e
}

#[test]
#[ignore = "실제 GPU와 쇼팽·베토벤 AMM 필요"]
fn gpu_offline() {
    for path in [
        "chopin-op11/chopin-op11-complete.amm",
        "studio-classics/beethoven-fifth-i.amm",
    ] {
        let p = hall(Project::open(&Path::new("samples/modules").join(path)).unwrap());
        let run = |batch| {
            let init = Instant::now();
            let mut e = engine(&p, batch);
            let init = init.elapsed();
            let mut pcm = Vec::new();
            let t = Instant::now();
            e.render_export(None, 0, (RATE * 4) as u64, false, |_, v| {
                pcm.extend_from_slice(v);
                Ok(())
            })
            .unwrap();
            let elapsed = t.elapsed();
            if batch > 0 {
                assert!(e.convolution_backend().is_some());
            }
            (init, elapsed, pcm)
        };
        let mut times = [vec![], vec![]];
        for i in 0..3 {
            let (init, cpu, a) = run(0);
            let (setup, gpu, b) = run(16);
            let (peak, rms) = compare(&a, &b);
            assert!(a.iter().any(|v| v.abs() > 1e-5));
            eprintln!(
                "{path} + IR {i} init={init:?}/{setup:?} cpu={cpu:?} gpu={gpu:?} max={peak:e} rms={rms:e}"
            );
            assert!(peak < 0.0001 && rms < 0.00001);
            times[0].push(cpu);
            times[1].push(gpu);
        }
        for t in &mut times {
            t.sort();
        }
        eprintln!("{path} median {:?} {:?}", times[0][1], times[1][1]);
    }
}

fn sustained(n: usize) -> Project {
    let mut p = stress(n);
    p.patches[0].mode = amm_runtime::project::PlayMode::Loop;
    p.patches[0].points = [0, 0, 4096, 4096];
    p.bpm = 100.;
    hall(p)
}

#[test]
#[ignore = "실제 GPU 필요"]
fn gpu_restore() {
    let p = sustained(3);
    let cache = Cache::new(None, 32 << 20);
    let render = |batch| {
        let mut e = engine(&p, batch);
        let mut out = Vec::new();
        let at = e
            .render_export(
                Some(cache.clone()),
                RATE as u64 * 11 + 253,
                RATE as u64 * 12,
                false,
                |_, v| {
                    out.extend_from_slice(v);
                    Ok(())
                },
            )
            .unwrap();
        if batch > 0 {
            assert!(e.convolution_backend().is_some());
        }
        (at, out)
    };
    let (at, cpu) = render(0);
    assert_eq!(at, 0);
    let (at, cold) = render(16);
    assert_eq!(at, 0);
    let (at, warm) = render(16);
    assert!(at > 0);
    let (peak, rms) = compare(&cpu, &cold);
    eprintln!(
        "IR restore {at} CPU-GPU max={peak:e} rms={rms:e} cold-warm {:?}",
        compare(&cold, &warm)
    );
    assert!(peak < 1e-4 && cold == warm);
    assert!(cpu.iter().any(|v| v.abs() > 1e-6));
}

// 512프레임씩 장치에서 요청하는 상황을 재현한다. 첫 데이터가 준비되기 전은 버퍼 부족에서 제외한다.
fn live(p: &Project, batch: usize) {
    let run = |width| {
        let mut player = engine(p, width);
        player.play();
        let mut out = vec![0.; FRAMES * 2 * 512];
        let mut times = vec![];
        for v in out.as_chunks_mut::<{ FRAMES * 2 }>().0 {
            let t = Instant::now();
            player.render_for_playlist(v);
            times.push(t.elapsed().as_secs_f64() * 1000.);
        }
        if width > 0 {
            assert!(player.convolution_backend().is_some());
        }
        times.sort_unstable_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        eprintln!(
            "batch={width} voices={} mean={mean:.4} p99={:.4} max={:.4} overruns={}",
            player.voice_stats().peak,
            times[506],
            times.last().unwrap(),
            times
                .iter()
                .filter(|&&v| v > 1000. * FRAMES as f64 / RATE as f64)
                .count()
        );
        out
    };
    let a = run(0);
    let b = run(batch);
    let (peak, rms) = compare(&a, &b);
    eprintln!("max_diff={peak:e} rms={rms:e}");
    assert!(peak < 1e-4 && rms < 1e-5 && a.iter().any(|v| v.abs() > 1e-6));
    for width in [0, batch] {
        let mut player = engine(p, width);
        player.play();
        let (first, missed) = underruns(player);
        eprintln!(
            "batch={width} start={:.1}ms missed={missed}/{PACKETS}",
            first as f64 * 512000. / RATE as f64
        );
    }
}

#[test]
#[ignore = "실제 GPU 필요"]
fn gpu_ahead() {
    live(&sustained(128), 16);
}

#[test]
#[ignore = "실제 GPU 필요"]
fn gpu_realtime() {
    live(&sustained(128), 1);
}

#[test]
#[ignore = "실제 GPU 필요"]
fn gpu_surround_fallback() {
    // 블록 도중에 장치를 해제하더라도 이미 울린 소리의 잔향이 보존되어야 한다.
    let p = sustained(4);
    let run = |batch| {
        let mut e = Player::from_project(p.clone(), RATE, Layout::Surround71).unwrap();
        if batch > 0 {
            assert!(crate::audio_gpu::install(&mut e, batch));
        }
        let mut pcm = vec![0.; 8 * 32768];
        let (before, after) = pcm.split_at_mut(8 * 17321);
        e.play();
        e.render_for_playlist(before);
        assert_eq!(e.convolution_batch(), batch);
        if batch > 0 {
            e.disable_convolution_tail();
        }
        assert_eq!(e.convolution_batch(), 0);
        e.render_for_playlist(after);
        assert!(after.iter().any(|v| v.abs() > 1e-6));
        pcm
    };
    let cpu = run(0);
    for batch in [1, 16] {
        let (peak, rms) = compare(&cpu, &run(batch));
        eprintln!("7.1 switch {batch} max={peak:e} rms={rms:e}");
        assert!(peak < 1e-4 && rms < 1e-5);
    }
}

#[test]
fn failed_gpu_block_replays_on_cpu() {
    struct Broken;
    impl amm_runtime::fx::ConvolutionTail for Broken {
        fn key(&self) -> &str {
            "test"
        }
        fn process(
            &mut self,
            _: &[&[amm_runtime::fx::Spectrum]],
            _: usize,
            _: bool,
            out: &mut [amm_runtime::fx::Spectrum],
        ) -> bool {
            out[0][0].re = f32::NAN;
            false
        }
    }
    let p = sustained(4);
    let mut a = engine(&p, 0);
    let mut b = engine(&p, 0);
    assert!(b.install_convolution_tail(16, |_, _, _, _| Some(Box::new(Broken))));
    let mut x = vec![0.; 16384];
    let mut y = x.clone();
    a.play();
    b.play();
    a.render_for_playlist(&mut x);
    b.render_for_playlist(&mut y);
    assert!(b.convolution_backend().is_none());
    assert!(x == y && y.iter().any(|v| v.abs() > 1e-5));
}

#[test]
fn auto_skips_missing_and_inactive_impulses_and_short_ranges() {
    use crate::audio_gpu::{Mode, automatic};
    let dry = stress(1);
    assert!(!automatic(&mut engine(&dry, 0), Mode::Ahead));
    let mut p = sustained(4);
    assert!(!automatic(&mut engine(&p, 0), Mode::Offline(4096)));
    p.song_info.console.tracks[0].sends[2] = 0.;
    assert!(!automatic(&mut engine(&p, 0), Mode::Ahead));
}

#[test]
#[ignore = "자동 선택 측정 · GPU 환경변수 없이 실행"]
fn auto_audio() {
    use crate::audio_gpu::{Mode, configure};
    assert!(std::env::var_os("AMIGO_GPU_AUDIO").is_none());
    let p = sustained(128);
    let run = |mode: Option<Mode>| {
        let mut e = engine(&p, 0);
        let mut out = vec![0.; RATE as usize * 2 * 6];
        let now = Instant::now();
        let selected = mode.is_some_and(|m| configure(&mut e, m));
        let setup = now.elapsed();
        assert_eq!(e.convolution_batch(), if selected { 16 } else { 0 });
        e.play();
        for v in out.as_chunks_mut::<{ FRAMES * 2 }>().0 {
            e.render_for_playlist(v);
        }
        let elapsed = now.elapsed();
        eprintln!(
            "auto={mode:?} selected={selected} setup={setup:?} total={elapsed:?} final_batch={}",
            e.convolution_batch()
        );
        (out, selected)
    };
    let (cpu, _) = run(None);
    assert!(cpu.iter().any(|v| v.abs() > 1e-5));
    for mode in [Mode::Offline(6 * u64::from(RATE)), Mode::Ahead] {
        let (out, selected) = run(Some(mode));
        if !selected {
            assert!(
                cpu.iter()
                    .zip(&out)
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
        }
        let (peak, rms) = compare(&cpu, &out);
        eprintln!("auto max={peak:e} rms={rms:e}");
        assert!(peak < 1e-4 && rms < 1e-5);
    }
}
