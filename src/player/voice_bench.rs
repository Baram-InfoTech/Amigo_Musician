//! Run with AMIGO_BUFFER_SONG set to don-fg.amm and --ignored --nocapture.
use super::{Playback, buffer::Renderer};
use amm_runtime::{
    Player,
    mixer::RenderMode,
    project::{Family, Note, Project},
    spatial::Layout,
};
use std::{
    path::Path,
    sync::{Arc, Mutex, atomic::AtomicBool},
    thread,
    time::{Duration, Instant},
};

const RATE: u32 = 48000;
const PACKETS: usize = 200;
const FRAMES: usize = 256;

fn stress(count: usize) -> Project {
    let mut project = Project::empty();
    let wave = (0..4096)
        .map(|i| ((i as f32 * 0.071).sin() * 12000.) as i16)
        .collect();
    let id = project.add("Loop", 44100, wave, 60, Family::Wind);
    project.patches[id].gain = 0.04;
    project.patches[id].tracker = Some(Default::default());
    project.track("Voices", id);
    for n in 0..count {
        project.tracks[0].notes.push(Note {
            pitch_curve: None,
            articulation: None,
            at: 0.,
            len: 32.,
            key: 47 + (n % 44) as u8,
            strength: 0.8,
            patch: None,
        });
    }
    project
}

fn player(project: &Project, beat: f64, mode: RenderMode) -> Player {
    let mut p = Player::from_project(project.clone(), RATE, Layout::Stereo).unwrap();
    p.seek(beat);
    p.set_render_mode(mode);
    p.play();
    p
}

fn offline(mut p: Player, frames: usize, count: usize) -> (f64, f64, Vec<f32>) {
    let mut pcm = vec![0.; count * frames * 2];
    let mut times = Vec::with_capacity(count);
    for block in pcm.chunks_exact_mut(frames * 2) {
        let start = Instant::now();
        p.render(block);
        times.push(start.elapsed().as_secs_f64() * 1000.);
    }
    times.sort_by(f64::total_cmp);
    (
        times.iter().sum::<f64>() / count as f64,
        times[count * 99 / 100],
        pcm,
    )
}

fn underruns(p: Player) -> (usize, usize) {
    let expected = p.convolution_batch();
    let source = Arc::new(Mutex::new(Some(Playback::Sequence(Box::new(p)))));
    let renderer = Renderer::start(
        source.clone(),
        Layout::Stereo,
        RATE,
        Arc::new(AtomicBool::new(false)),
    )
    .unwrap();
    renderer.shared.queue.lock().unwrap().pause(false);
    let clock = Instant::now();
    let mut first = None;
    let mut missed = 0;
    let mut pcm = [0.; 1024];
    for packet in 0..PACKETS {
        let due = clock + Duration::from_secs_f64(packet as f64 * 512. / f64::from(RATE));
        thread::sleep(due.saturating_duration_since(Instant::now()));
        if renderer.shared.read(&mut pcm, 2, 512) == pcm.len() {
            first.get_or_insert(packet);
        } else if first.is_some() {
            missed += 1;
        }
        renderer.shared.notify();
    }
    if expected > 0
        && let Some(Playback::Sequence(engine)) = source.lock().unwrap().as_ref()
    {
        eprintln!(
            "worker requested={expected} final_batch={}",
            engine.convolution_batch()
        );
    }
    (first.expect("never primed"), missed)
}

#[test]
fn dual_mix_matches_single_across_split_sizes() {
    let project = stress(128);
    let mut probe = player(&project, 0., RenderMode::Single);
    probe.render(&mut [0.; FRAMES * 2]);
    let mut mixer = amm_runtime::mixer::Mixer::with_output(RATE, Layout::Stereo);
    probe.attach_to_mixer(&mut mixer);
    assert_eq!(mixer.cursors().count(), 128);
    for frames in [1, 31, 256, 513] {
        let single = offline(player(&project, 0., RenderMode::Single), frames, 12).2;
        let dual = offline(player(&project, 0., RenderMode::Dual), frames, 12).2;
        assert!(single.iter().any(|&x| x != 0.));
        assert!(single.iter().zip(dual).all(|(a, b)| (a - b).abs() < 1e-6));
    }
}

#[test]
#[ignore = "hardware timing and local don-fg.amm required"]
fn voice_parallel_comparison() {
    let file = std::env::var("AMIGO_BUFFER_SONG").unwrap();
    let song = crate::reconnect::open(Path::new(&file)).unwrap();
    let heavy = stress(128);
    for (name, project, beat) in [
        ("intro", &song, 0.),
        ("ensemble", &song, 72.),
        ("128", &heavy, 0.),
    ] {
        let mut reference = Vec::new();
        for mode in [RenderMode::Single, RenderMode::Dual, RenderMode::Auto] {
            let p = player(project, beat, mode);
            let seconds = p.elapsed_seconds();
            let (mean, p99, pcm) = offline(p, FRAMES, PACKETS * 2);
            let (first, missed) = underruns(player(project, beat, mode));
            if reference.is_empty() {
                reference = pcm.clone();
            }
            let mut peak = 0f32;
            let mut squared = 0.;
            for (a, b) in reference.iter().zip(&pcm) {
                let diff = (a - b).abs();
                peak = peak.max(diff);
                squared += f64::from(diff).powi(2);
            }
            let rms = (squared / pcm.len() as f64).sqrt();
            eprintln!(
                "{name} {seconds:.3}s {mode:?}: mean {mean:.3} p99 {p99:.3} ms, first {first}, missed {missed}, peak {peak:.3e}, rms {rms:.3e}"
            );
            assert!(peak < 1e-5);
        }
    }
    for voices in [4, 8, 16, 32, 64, 128] {
        let project = stress(voices);
        for frames in [16, 64, 256] {
            let measure = |mode| offline(player(&project, 0., mode), frames, 100).0;
            eprintln!(
                "sweep {voices}x{frames} single {:.4} dual {:.4}",
                measure(RenderMode::Single),
                measure(RenderMode::Dual)
            );
        }
    }
}

#[test]
#[ignore = "실제 CPU 부하와 재생 대기열 측정"]
fn ensemble_scaling() {
    for n in [128, 256, 512] {
        let mut p = stress(n / 8);
        p.patches[0].ensemble = Some(amm_runtime::ensemble::Settings {
            players: 8,
            ..Default::default()
        });
        let mut reference = None::<Vec<f32>>;
        for mode in [
            RenderMode::Single,
            RenderMode::Dual,
            RenderMode::Threads(4),
            RenderMode::Auto,
        ] {
            let mut probe = player(&p, 0., mode);
            probe.render(&mut [0.; FRAMES * 2]);
            let stats = probe.voice_stats();
            assert_eq!(stats.active, n);
            assert_eq!(stats.omitted, 0);
            let (mean, p99, pcm) = offline(probe, FRAMES, 200);
            let delta = reference.as_ref().map_or(0., |r| {
                r.iter()
                    .zip(&pcm)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0f32, f32::max)
            });
            if reference.is_none() {
                reference = Some(pcm);
            }
            eprintln!(
                "voices={n} {mode:?} threads={} mean={mean:.3} p99={p99:.3} delta={delta:e}",
                stats.threads
            );
            assert!(delta < 0.00001);
        }
        let (start, miss) = underruns(player(&p, 0., RenderMode::Auto));
        eprintln!("voices={n} automatic queue first={start} missed={miss}");
    }
}

#[path = "gpu_bench.rs"]
mod gpu_bench;

/// 렌더 루프 변경 전후에 같은 플랫폼에서 실행해 중앙값과 전체 PCM 해시를 비교한다.
/// 파일 열기와 해시 계산은 측정에서 제외하고, 합산 순서를 고정하기 위해 단일 스레드를 쓴다.
#[test]
#[ignore = "최적화 빌드의 실제 렌더 시간과 PCM 비교"]
fn mixer_regression_profile() {
    use sha2::{Digest, Sha256};
    let measure = |name: &str, project: &Project| {
        let mut reference = None;
        let mut times = [0.; 3];
        for time in &mut times {
            let p = player(project, 0., RenderMode::Single);
            let (mean, _, pcm) = offline(p, FRAMES, 750);
            *time = mean * 750.;
            assert!(pcm.iter().any(|s| s.abs() > 1e-6));
            let hash = Sha256::digest(bytemuck::cast_slice(&pcm));
            assert_eq!(reference.get_or_insert(hash), &hash);
        }
        times.sort_by(f64::total_cmp);
        eprintln!(
            "PCM {name} {:x} median_ms={:.3}",
            reference.unwrap(),
            times[1]
        );
    };
    let mut heavy = stress(128);
    heavy.patches[0].mode = amm_runtime::project::PlayMode::Loop;
    heavy.patches[0].points = [0, 0, 4096, 4096];
    measure("128", &heavy);
    for path in [
        "examples/first-light.amm",
        "samples/modules/switchyard-at-dawn.amm",
        "samples/modules/chopin-op11/chopin-op11-complete.amm",
        "samples/modules/studio-classics/beethoven-fifth-i.amm",
    ] {
        if Path::new(path).is_file() {
            measure(path, &Project::open(Path::new(path)).unwrap());
        } else {
            eprintln!("skip missing {path}");
        }
    }
}
