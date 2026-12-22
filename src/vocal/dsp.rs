//! 10 ms 간격의 단선율 추적과 주기 동기식 합성. 음절의 무성 구간은 원음을 그대로 쓴다.
use super::*;
use crate::project::{Pcm, PcmFormat};
use amm_runtime::progress::report;

pub(super) const HOP: f64 = 0.01;
#[derive(Clone, Copy, Debug)]
pub(super) struct Region {
    pub first: usize,
    pub detected: [usize; 2],
    pub end: usize,
    pub pitch: f32,
    pub key: u8,
}
#[derive(Clone)]
pub(super) struct Analysis {
    pub curve: Vec<f32>,
    pub regions: Vec<Region>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Settings {
    pub amount: f32,
    pub attack: f32,
    pub vibrato: f32,
    pub ease: Easing,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            amount: 80.,
            attack: 50.,
            vibrato: 85.,
            ease: Easing::EaseInOut,
        }
    }
}

fn median(x: &mut [f32]) -> f32 {
    x.sort_unstable_by(f32::total_cmp);
    x[x.len() / 2]
}

// YIN 누적 평균 정규화. 단순 최대 상관보다 배음에 의한 옥타브 오류를 줄인다.
fn yin(frame: &[f32]) -> f32 {
    if frame.iter().map(|x| x * x).sum::<f32>() < 0.000004 * frame.len() as f32 {
        return 0.;
    }
    const LAG: usize = 200;
    let mut score = [1.; LAG + 1];
    let mut sum = 0.;
    for lag in 1..=LAG {
        let diff: f32 = frame[..LAG]
            .iter()
            .zip(&frame[lag..])
            .map(|(&a, &b)| (a - b) * (a - b))
            .sum();
        sum += diff;
        if sum <= 1e-8 {
            continue;
        }
        score[lag] = diff * lag as f32 / sum;
        let i = lag - 1;
        if i >= 10 && score[i] < 0.16 && score[i] <= score[i + 1] && score[i] < score[i - 1] {
            let offset = (score[i - 1] - score[i + 1])
                / (2. * (score[i - 1] + score[i + 1] - 2. * score[i])).max(1e-7);
            return 69. + 12. * (12000. / ((i as f32 + offset) * 440.)).log2();
        }
    }
    0.
}

pub(super) fn analyze(s: Sample, stop: &AtomicBool) -> Result<Analysis> {
    ensure!(s.frames() as f64 <= s.rate as f64 * 600., "≤ 600 s");
    let mut mono = Vec::new();
    // 역상 스테레오가 상쇄되지 않도록 가장 신호가 강한 쪽을 고른다.
    let mut energy = [0.; 2];
    for (i, stereo) in s.stereo_frames(0..s.frames(), 12000)?.enumerate() {
        if i % 12000 == 0 {
            check(stop)?;
        }
        for c in 0..2 {
            energy[c] += stereo[c] * stereo[c];
        }
        mono.push(stereo);
    }
    let side = usize::from(energy[1] > energy[0]);
    let x: Vec<_> = mono.into_iter().map(|v| v[side]).collect();
    ensure!(x.len() >= 600, "≥ 50 ms");
    let mut curve = Vec::new();
    for i in (0..x.len()).step_by(120) {
        check(stop)?;
        report(i as u64, x.len() as u64);
        let pos = (i + 60).saturating_sub(200).min(x.len() - 400);
        curve.push(yin(&x[pos..pos + 400]));
    }
    let raw = curve.clone();
    for i in 1..curve.len() - 1 {
        if raw[i] > 0. {
            curve[i] = median(&mut [raw[i - 1], raw[i], raw[i + 1]]);
        }
    }
    let mut regions = vec![];
    let mut i = 0;
    while i < curve.len() {
        if curve[i] == 0. {
            i += 1;
            continue;
        }
        let first = i;
        let mut avg = curve[i];
        i += 1;
        while i < curve.len() && (curve[i] - avg).abs() < 0.8 {
            avg += (curve[i] - avg) / (i - first + 1) as f32;
            i += 1;
        }
        if i - first >= 5 {
            let pitch = median(&mut curve[first..i].to_vec());
            regions.push(Region {
                first,
                end: i,
                detected: [first, i],
                pitch,
                key: pitch.round() as u8,
            });
        }
    }
    ensure!(
        !regions.is_empty(),
        "{}",
        tr("단음의 기준음을 확인하기 어렵습니다.")
    );
    Ok(Analysis { curve, regions })
}

// 장·단음계 후보 모두에서 체류 시간으로 가중한 가장 가까운 조성을 찾는다.
pub(super) fn nearest(key: u8, scale: usize) -> u8 {
    if scale == 0 {
        return key;
    }
    let tones = if scale <= 12 {
        [0, 2, 4, 5, 7, 9, 11]
    } else {
        [0, 2, 3, 5, 7, 8, 10]
    };
    (key.saturating_sub(1)..=key.saturating_add(1).min(127))
        .filter(|k| tones.contains(&((*k + 12 - ((scale - 1) % 12) as u8) % 12)))
        .min_by_key(|k| k.abs_diff(key))
        .unwrap_or(key)
}
pub(super) fn suggest(regions: &[Region]) -> usize {
    (1..=24)
        .min_by_key(|k| {
            regions
                .iter()
                .map(|r| {
                    let n = r.pitch.round() as u8;
                    let penalty = if nearest(n, *k) != n {
                        10
                    } else if usize::from(n % 12) == (k - 1) % 12 {
                        0
                    } else {
                        1
                    };
                    penalty * (r.end - r.first)
                })
                .sum::<usize>()
        })
        .unwrap_or(0)
}
/// 사용자가 자동을 눌렀을 때만 제안한다. 극단적으로 길거나 짧은 음의 영향을 줄이려고
/// 길이와 오차의 중앙값을 쓴다. 음정이 이미 안정적일수록 미세한 표현을 더 남긴다.
pub(super) fn estimate_correction(notes: &[Region]) -> (f32, f32) {
    let mut lengths: Vec<_> = notes
        .iter()
        .map(|n| (n.end - n.first) as f32 * 10.)
        .collect();
    let mut errors: Vec<_> = notes
        .iter()
        .map(|n| (n.key as f32 - n.pitch).abs())
        .collect();
    (
        (median(&mut errors) * 100. + 45.).round().min(95.),
        (median(&mut lengths) * 0.15).round().clamp(5., 100.),
    )
}

fn period(rate: f64, midi: f32) -> f64 {
    rate / (440. * 2f64.powf((midi as f64 - 69.) / 12.))
}

/// 소스 주기의 길이를 늘이지 않고 원래 간격 그대로 복사하므로 포먼트 변형을 줄인다.
/// 좌우는 같은 주기와 창을 사용하며, 합성 창이 부족한 경계는 원음과 교차한다.
pub(super) fn correct(
    s: Sample,
    a: &Analysis,
    params: Settings,
    stop: &AtomicBool,
) -> Result<Sample> {
    if params.amount == 0. {
        return Ok(s);
    }
    let rate = s.rate as f64;
    let ch = s.channels as usize;
    check(stop)?;
    let mut out = s.pcm.to_vec();
    for (idx, r) in a.regions.iter().enumerate() {
        check(stop)?;
        report(idx as u64, a.regions.len() as u64);
        let start = (r.first as f64 * rate * HOP).round() as usize;
        let end = ((r.end as f64 * rate * HOP).round() as usize).min(s.frames());
        if start >= end {
            continue;
        }
        let width = end - start;
        let mut weights = vec![0f32; width];
        let mut wet = vec![0f32; width * ch];
        let mut src = 0.;
        let mut pos = 0.;
        let frame = |x: f64| a.curve[(r.first + (x / (rate * HOP)) as usize).min(r.end - 1)];
        while pos < width as f64 {
            if (pos as usize) % 16384 < 1024 {
                check(stop)?;
            }
            let f = frame(pos);
            let input = period(rate, f);
            while src + period(rate, frame(src)) * 0.5 < pos {
                src += period(rate, frame(src));
            }
            let target = pos.round() as isize;
            let source = src.round() as isize;
            let radius = input.ceil() as isize;
            for j in -radius..=radius {
                let o = (target + j) as usize;
                let k = (source + j) as usize;
                if o >= width || k >= width {
                    continue;
                }
                let w = (0.5 + 0.5 * (std::f64::consts::PI * j as f64 / input).cos()) as f32;
                weights[o] += w;
                for c in 0..ch {
                    wet[o * ch + c] += w * s.pcm[(start + k) * ch + c];
                }
            }
            let ramp = (pos * 1000. / (rate * params.attack.max(1.) as f64)).min(1.) as f32;
            let gain = (if ramp >= 1. {
                1.
            } else {
                params.ease.amount(ramp)
            }) * params.amount
                / 100.;
            let offset = r.key as f32 - r.pitch + (r.pitch - f) * (1. - params.vibrato / 100.);
            pos += period(rate, f + (gain * offset).clamp(-6., 6.));
        }
        for (k, w) in weights.into_iter().enumerate() {
            if w < 0.01 {
                continue;
            }
            let fade = ((k.min(width - 1 - k)) as f64 / (rate * 0.006)).min(1.) as f32;
            for c in 0..ch {
                let v = &mut out[(start + k) * ch + c];
                *v += fade * (wet[k * ch + c] / w - *v);
            }
        }
    }
    Ok(Sample {
        pcm: Arc::new(Pcm::from_values(out)),
        format: PcmFormat::F32,
        source: String::new(),
        ..s
    })
}
