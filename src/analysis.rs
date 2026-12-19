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
fn analyze(p: Project, volume: u8) -> Result<String> {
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
    let fmt = |x: f64| {
        if x.is_finite() {
            format!("{x:.1}")
        } else {
            "—".to_string()
        }
    };
    Ok(format!(
        "최근 분석 · 스테레오 {volume}% · {} LUFS-I · {} dBTP",
        fmt(l),
        fmt(peak)
    ))
}
pub fn show(app: &mut Studio, ui: &mut Ui) {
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
            let volume = app.audio.master_percent;
            app.read_file(
                "믹스 음량 분석 중".into(),
                move || analyze(p, volume),
                |app, r| match r {
                    Ok(v) => app.console.report = Some(v),
                    Err(e) => app.status = Status::Error(e.to_string()),
                },
            );
        }
        if let Some(text) = &app.console.report {
            ui.monospace(text);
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
