//! 분석은 출력 스레드 바깥에서 수행한다. 전체 곡은 WAV와 같은 48 kHz 스테레오
//! 믹스를 블록 단위로 읽고, 화면의 스펙트럼은 실시간 파형 스냅샷만 읽는다.
use crate::{
    app::{Status, Studio},
    audio_export::RATE,
    project::Project,
    ui_theme::Palette,
};
use amm_runtime::{Player, spatial::Layout};
use anyhow::Result;
use ebur128::{EbuR128, Mode};
use eframe::egui::{self, Ui};
fn meter() -> Result<EbuR128> {
    Ok(EbuR128::new(
        2,
        RATE,
        Mode::I | Mode::TRUE_PEAK | Mode::HISTOGRAM,
    )?)
}
fn levels(m: &EbuR128) -> Result<(f64, f64)> {
    Ok((
        m.loudness_global()?,
        20. * m.true_peak(0)?.max(m.true_peak(1)?).log10(),
    ))
}
#[derive(Clone, Copy)]
pub struct Report {
    original: Measurement,
    targets: [f64; 2],
    preview: Option<(f32, Measurement)>,
}
#[derive(Clone, Copy)]
struct Measurement {
    lufs: f64,
    peak: f64,
    volume: u8,
    node: usize,
}
impl Measurement {
    // 트루 피크 여유를 먼저 확보한다. 원본을 압축하거나 리미터를 자동으로 걸지 않는다.
    fn correction(self, target: f64, ceiling: f64) -> Option<f32> {
        if !self.lufs.is_finite() || !self.peak.is_finite() {
            return None;
        }
        let gain = (target - self.lufs).min(ceiling - self.peak);
        (gain >= -60.).then_some(gain.min(24.) as f32)
    }
}
fn analyze(p: Project, volume: u8, node: usize) -> Result<Measurement> {
    let mut player = Player::from_project(p, RATE, Layout::Stereo)?;
    let mut m = meter()?;
    player.volume(volume);
    let mut buf = [0.; 8192];
    player.play();
    let total = (player.duration_seconds() * f64::from(RATE)).round() as u64;
    while player.playing() {
        let done = (player.elapsed_seconds() * f64::from(RATE)).round() as u64;
        amm_runtime::progress::report(done, total);
        player.render_for_playlist(&mut buf);
        m.add_frames_f32(&buf)?;
    }
    let (l, peak) = levels(&m)?;
    Ok(Measurement {
        lufs: l,
        peak,
        volume,
        node,
    })
}
fn append_gain(setup: &mut amm_runtime::fx::Console, db: f32) {
    setup
        .master_graph
        .append(setup.master.len(), &Default::default(), 1);
    setup.master.push(amm_runtime::fx::Insert::Gain(db));
}
fn recommend(mut p: Project, volume: u8, node: usize, targets: [f64; 2]) -> Result<Report> {
    let original = analyze(p.clone(), volume, node)?;
    let mut report = Report {
        original,
        targets,
        preview: None,
    };
    let [target, ceiling] = targets;
    let Some(mut db) = original.correction(target, ceiling) else {
        return Ok(report);
    };
    if p.song_info.console.master.len() >= 32 || db.abs() < 0.005 {
        return Ok(report);
    }
    append_gain(&mut p.song_info.console, db);
    // 헤드룸 처리와 리미터가 비선형이므로 보정한 사본을 실제 출력 경로로 재측정한다.
    // 최대 세 번까지만 시도하고 상한을 넘는 경우에는 적용을 허용하지 않는다.
    for _ in 0..3 {
        *p.song_info.console.master.last_mut().unwrap() = amm_runtime::fx::Insert::Gain(db);
        let measured = analyze(p.clone(), volume, node)?;
        if !measured.peak.is_finite() || !measured.lufs.is_finite() {
            break;
        }
        if measured.peak <= ceiling {
            report.preview = Some((db, measured));
            break;
        }
        db -= (measured.peak - ceiling + 0.1) as f32;
        if db < -60. {
            break;
        }
    }
    Ok(report)
}
pub fn show(app: &mut Studio, ui: &mut Ui, setup: &mut amm_runtime::fx::Console) {
    use crate::{formula_input::Number, i18n::tr};
    let node = app.history.node_id();
    let volume = app.audio.master_percent;
    if app
        .console
        .report
        .is_some_and(|r| r.original.node != node || r.original.volume != volume)
    {
        app.console.report = None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("마스터링"));
        ui.label(tr("목표 음량"));
        ui.add(
            Number::new(&mut app.console.target_lufs)
                .range(-36.0..=-5.)
                .speed(0.1)
                .suffix(" LUFS"),
        );
        ui.label(tr("트루 피크"));
        ui.add(
            Number::new(&mut app.console.ceiling)
                .range(-12.0..=0.)
                .speed(0.1)
                .suffix(" dBTP"),
        );
    });
    let targets = [app.console.target_lufs, app.console.ceiling];
    if app.console.report.is_some_and(|r| r.targets != targets) {
        app.console.report = None;
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                app.idle(),
                egui::Button::new(crate::i18n::tr("전체 곡 분석")),
            )
            .on_hover_text(crate::i18n::tr(
                "메인 볼륨을 포함한 스테레오 믹스의 통합 음량과 트루 피크를 측정합니다.",
            ))
            .clicked()
        {
            let p = app.p.clone();
            app.console.report = None;
            app.read_file(
                "믹스 음량 분석 중".into(),
                move || recommend(p, volume, node, targets),
                |app, r| match r {
                    Ok(v) => app.console.report = Some(v),
                    Err(e) => app.status = Status::Error(e.to_string()),
                },
            );
        }
        if let Some(r) = app.console.report {
            ui.monospace(format!(
                "Stereo {volume}% · {:.1} LUFS-I · {:.1} dBTP",
                r.original.lufs, r.original.peak
            ));
            if let Some((db, measured)) = r.preview {
                ui.monospace(format!(
                    "{db:+.2} dB → {:.1} LUFS-I · {:.1} dBTP",
                    measured.lufs, measured.peak
                ));
                if ui
                    .add_enabled(
                        app.idle() && setup.master.len() < 32 && db.abs() >= 0.005,
                        egui::Button::new(tr("게인 적용")),
                    )
                    .clicked()
                {
                    append_gain(setup, db);
                    app.console.report = None;
                }
            }
        }
    });
    let (rect, res) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 108.), egui::Sense::hover());
    let pal = Palette::of(ui);
    ui.painter().rect_filled(rect, 4., pal.background);
    let rate = app.audio.rate as f32;
    if rate < 8000. {
        return;
    }
    let data = app
        .console
        .spectrum
        .get_or_insert_with(|| amm_runtime::monitor::Spectrum::hann(true))
        .magnitudes(&app.audio.waveform().unwrap_or([0.; 2048]));
    let n = (rect.width() / 6.).clamp(8., 150.) as usize;
    let hz = |i: usize| 24. * ((rate * 0.5).min(20000.) / 24.).powf(i as f32 / n as f32);
    let bin = |i| ((hz(i) * 2048. / rate) as usize).clamp(1, 1023);
    let w = rect.width() / n as f32;
    for i in 0..n {
        let level = 20.
            * data[bin(i)..bin(i + 1).max(bin(i) + 1)]
                .iter()
                .copied()
                .fold(1e-6, f32::max)
                .log10();
        let h = rect.height() * ((level + 84.) / 84.).clamp(0., 1.);
        let x = rect.left() + w * i as f32;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(x, rect.bottom() - h),
                egui::vec2((w - 1.).max(0.), h),
            ),
            1.,
            pal.accent,
        );
        if res.hover_pos().is_some_and(|p| p.x >= x && p.x < x + w) {
            res.clone().on_hover_text(format!(
                "{:.0}–{:.0} Hz · {level:.1} dBFS",
                hz(i),
                hz(i + 1)
            ));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mastering_round_trip_and_undo() -> Result<()> {
        use amm_runtime::{
            fx::Insert,
            synth::{Engine, Synth},
        };
        let mut p = Project::empty();
        p.bpm = 120.;
        let id = Synth::new(Engine::Fm).add(&mut p, "FM");
        let t = p.track("FM", id);
        p.tracks[t].notes.push(crate::project::Note {
            at: 0.,
            len: 3.,
            key: 69,
            strength: 0.6,
            patch: Some(id),
            articulation: None,
            pitch_curve: None,
        });
        let mut history = crate::edit_history::History::new(&p);
        let c = &mut p.song_info.console;
        c.master = vec![
            Insert::Peak {
                hz: 440.,
                q: 1.,
                db: 2.,
            },
            Insert::Multiband(Default::default()),
        ];
        for (src, dst) in [(0, 1), (1, 1), (1, 2)] {
            c.master_graph.toggle(2, src, dst);
        }
        let before = analyze(p.clone(), 100, 0)?;
        let report = recommend(p.clone(), 100, 0, [before.lufs - 3., before.peak - 3.])?;
        let (db, measured) = report.preview.unwrap();
        assert!(measured.peak <= before.peak - 3.);
        append_gain(&mut p.song_info.console, db);
        history.mark("믹서 경로와 효과", None);
        history.finish(&p);
        let head = history.node_id();
        assert!(history.restore(0)?.song_info.console.master.is_empty());
        let restored = history.restore(head)?;
        assert_eq!(restored.song_info.console, p.song_info.console);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("mix.amm");
        restored.save(&path)?;
        let loaded = Project::open(&path)?;
        assert_eq!(loaded.song_info.console, p.song_info.console);
        let after = analyze(loaded, 100, head)?;
        assert!((after.lufs - measured.lufs).abs() < 1e-5);
        assert!((after.peak - measured.peak).abs() < 1e-5);
        assert!(after.lufs < before.lufs - 2.8);
        Ok(())
    }
    #[test]
    fn peak_budget_limits_master_gain() {
        let mut r = Measurement {
            lufs: -22.,
            peak: -4.,
            volume: 100,
            node: 0,
        };
        assert_eq!(r.correction(-14., -1.), Some(3.));
        assert_eq!(r.correction(-24., -1.), Some(-2.));
        r.lufs = f64::NEG_INFINITY;
        assert_eq!(r.correction(-14., -1.), None);
    }
    #[test]
    fn stereo_sine_and_silence() -> Result<()> {
        let mut m = meter()?;
        m.add_frames_f32(&[0.; 48000])?;
        assert_eq!(levels(&m)?.1, f64::NEG_INFINITY);
        let mut m = meter()?;
        let tone: Vec<_> = (0..48000)
            .map(|i| 0.1 * (std::f64::consts::TAU * i as f64 / 48.).sin() as f32)
            .collect();
        let stereo: Vec<_> = tone.iter().flat_map(|&x| [x, x]).collect();
        for _ in 0..4 {
            m.add_frames_f32(&stereo)?;
        }
        let (l, t) = levels(&m)?;
        println!("1kHz {l:.3} LUFS-I {t:.3} dBTP");
        assert!((l + 20.).abs() < 0.12 && (t + 20.).abs() < 0.1);
        let mut fft = amm_runtime::monitor::Spectrum::<2048>::hann(true);
        let bins = fft.magnitudes(tone[..2048].try_into()?);
        assert_eq!(
            bins.iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0,
            43
        );
        Ok(())
    }
}
