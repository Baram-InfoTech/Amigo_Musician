//! 별도 모델이나 파일을 다운로드하지 않는다. 연결된 로컬 Base 설치에서만 실행한다.
use super::*;
use crate::app::Lego;
use std::{fs, process::Stdio};

const TRACKS: [(&str, &str); 12] = [
    ("vocals", "보컬"),
    ("drums", "드럼"),
    ("bass", "베이스"),
    ("guitar", "기타"),
    ("keyboard", "건반"),
    ("strings", "현악기"),
    ("synth", "신디사이저"),
    ("percussion", "타악기"),
    ("brass", "금관악기"),
    ("woodwinds", "목관악기"),
    ("backing_vocals", "코러스"),
    ("fx", "효과"),
];

/// DC 오프셋이나 한두 개의 큰 피크에 가려진 사실상 무음인 추출을 걸러낸다.
fn signal_db(s: &Sample) -> f64 {
    let mut sum = [0.; 2];
    let mut square = 0.;
    for frame in s.pcm.chunks_exact(s.channels as usize) {
        for (ch, &v) in frame.iter().enumerate() {
            sum[ch] += f64::from(v);
            square += f64::from(v).powi(2);
        }
    }
    let variance =
        (square - sum.iter().map(|v| v * v).sum::<f64>() / s.frames() as f64) / s.pcm.len() as f64;
    10. * variance.max(1e-20).log10()
}

fn extract(s: &Sample, mask: [bool; 12], raw: bool, stop: &AtomicBool) -> Result<Outcome> {
    let lego =
        Lego::detect().ok_or_else(|| anyhow::anyhow!("ACE-Step Base · AI → {}", tr("설정")))?;
    let tracks: Vec<_> = TRACKS
        .iter()
        .zip(mask)
        .filter_map(|(t, b)| b.then_some(t))
        .collect();
    ensure!(!tracks.is_empty(), "{}", tr("선택"));
    ensure!(s.frames() as f64 <= s.rate as f64 * 600., "≤ 600 s");
    let temp = tempfile::tempdir()?;
    let dir = temp.path().canonicalize()?;
    let source = dir.join("source.wav");
    save(s, &source, false, stop)?;
    fs::write(
        dir.join("ace_lego.py"),
        include_str!("../../tools/ace_lego.py"),
    )?;
    fs::write(
        dir.join("ace_extract.py"),
        include_str!("../../tools/ace_extract.py"),
    )?;
    let mut child = lego
        .command()?
        .arg(dir.join("ace_extract.py"))
        .arg(&lego.root)
        .arg(&source)
        .arg(&dir)
        .args(raw.then_some("--raw"))
        .args(tracks.iter().map(|t| t.0))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(fs::File::create(dir.join("log"))?)
        .spawn()?;
    loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("{}", tr("취소"));
        }
        if let Some(exit) = child.try_wait()? {
            if !exit.success() {
                let error = fs::read_to_string(dir.join("log")).unwrap_or_default();
                anyhow::bail!(
                    "ACE-Step {exit} · {}",
                    error.lines().last().unwrap_or_default()
                );
            }
            break;
        }
        if let Some(n) = fs::read_to_string(dir.join("progress"))
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
        {
            amm_runtime::progress::report(n, tracks.len() as u64);
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    let mut parts = Vec::new();
    let mut warnings = Vec::new();
    let limit = (signal_db(s) - 40.).max(-80.);
    for (i, t) in tracks.iter().enumerate() {
        check(stop)?;
        let mut sample = crate::sample_import::read(&dir.join(format!("{i}.wav")))?;
        sample.source.clear();
        ensure!(
            (1..=2).contains(&sample.channels)
                && (sample.frames() as f64 / sample.rate as f64
                    - s.frames() as f64 / s.rate as f64)
                    .abs()
                    < 0.001,
            "ACE-Step · {}",
            t.0
        );
        let label = tr(t.1);
        let method = if let Ok(db) = fs::read_to_string(dir.join(format!("{i}.hpss"))) {
            warnings.push(format!("ACE-Step · {label} · RMS {db} dBFS → HPSS"));
            "HPSS"
        } else if raw {
            "ACE-Step"
        } else if matches!(t.0, "drums" | "bass") {
            "ACE-Step + HPSS"
        } else {
            "ACE-Step + STFT"
        };
        let level = signal_db(&sample);
        if level < limit {
            warnings.push(format!(
                "{method} · {label} · RMS {level:.1} < {limit:.1} dBFS"
            ));
            continue;
        }
        parts.push((format!("{label} · {method}"), sample));
    }
    Ok(Outcome::Parts(parts, warnings.join("\n")))
}

pub(super) fn controls(ui: &mut Ui, state: &mut State, s: &Sample) {
    ui.collapsing(format!("ACE-Step Base · {}", tr("음원 분리")), |ui| {
        ui.horizontal_wrapped(|ui| {
            for ((_, label), target) in TRACKS.iter().zip(&mut state.targets) {
                ui.checkbox(target, tr(label));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut state.raw_stems, false, "ACE-Step + STFT / HPSS");
            ui.selectable_value(&mut state.raw_stems, true, "ACE-Step");
        });
        ui.label(tr("로컬 AI 추정 결과입니다. 원음과 비교하세요."));
        if ui
            .add_enabled(
                state.targets.contains(&true),
                egui::Button::new(tr("음원 분리")),
            )
            .clicked()
        {
            let targets = state.targets;
            let s = s.clone();
            let raw = state.raw_stems;
            state.start(move |stop| extract(&s, targets, raw, stop));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Pcm, PcmFormat};
    #[test]
    fn silent_stem_rejects_dc_offset() {
        let mut sample = Sample {
            rate: 48000,
            channels: 2,
            format: PcmFormat::F32,
            pcm: Arc::new(Pcm::from_values([0.1, -0.3].repeat(48000))),
            source: String::new(),
        };
        assert!(signal_db(&sample) < -80.);
        sample.pcm = Arc::new(Pcm::from_values([0.1, -0.3, -0.1, 0.3].repeat(24000)));
        assert!((signal_db(&sample) + 13.01).abs() < 0.01);
    }
}
