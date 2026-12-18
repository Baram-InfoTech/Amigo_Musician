//! 샘플 편집 전용. 대역을 제한해 피치를 바꾼 뒤 파형이 닮은 조각을 겹쳐 길이를 맞춘다.
//! 좌우 채널이 항상 같은 프레임에서 전환되므로 각 채널의 시간차를 유지한다.
use anyhow::{Result, ensure};

pub fn stretch(x: &[f32], ch: usize, rate: usize, length: f64, semi: f64) -> Result<Vec<f32>> {
    process(x, ch, rate, length, semi, crate::compute::enabled())
}

pub(super) fn process(
    x: &[f32],
    ch: usize,
    rate: usize,
    length: f64,
    semi: f64,
    accelerate: bool,
) -> Result<Vec<f32>> {
    ensure!(
        ch > 0 && x.len().is_multiple_of(ch),
        "음원 채널 수가 잘못되었습니다."
    );
    let n = x.len() / ch;
    let dst = (n as f64 * length).round() as usize;
    let pitch = 2f64.powf(semi / 12.);
    let m = (n as f64 / pitch).round() as usize;
    ensure!(m.min(dst) >= 128, "조정할 구간이 너무 짧습니다.");
    if semi == 0. && length == 1. {
        return Ok(x.to_vec());
    }
    let resampled = if pitch == 1. { 0 } else { m };
    let total = resampled + if m == dst { 0 } else { dst };
    let data = if pitch == 1. {
        x.to_vec()
    } else if accelerate
        && m >= 65536
        && let Some(data) = crate::compute::pitch(x, ch, pitch, m)
    {
        amm_runtime::progress::report(m as u64, total as u64);
        data
    } else {
        resample(x, ch, pitch, m, total)?
    };
    if m == dst {
        return Ok(data);
    }
    let hop = (rate / 60).clamp(32, 2048).min(m.min(dst) / 4);
    let mut out = vec![0.; dst * ch];
    out[..2 * hop * ch].copy_from_slice(&data[..2 * hop * ch]);
    let center_at = |i: usize| (i as f64 * (m - 2 * hop) as f64 / (dst - 2 * hop) as f64) as usize;
    let positions = if accelerate && (32..=1026).contains(&(dst / hop)) {
        let centers: Vec<_> = (hop..dst - 2 * hop).step_by(hop).map(center_at).collect();
        crate::compute::alignment(&data, ch, hop, &centers)
    } else {
        None
    };
    for i in (hop..dst - hop).step_by(hop) {
        amm_runtime::progress::report((resampled + i) as u64, total as u64);
        let size = (dst - i).min(hop * 2);
        // 마지막 조각은 원본의 릴리스 끝을 포함한다.
        let best = if i + size == dst {
            m - size
        } else if let Some(indices) = &positions {
            indices[i / hop - 1] as usize
        } else {
            let center = center_at(i).min(m - size);
            let mut best = center;
            let mut score = f32::NEG_INFINITY;
            for k in center.saturating_sub(hop / 2)..=(center + hop / 2).min(m - size) {
                let mut diff = 0.;
                let mut energy = 1e-10;
                for j in (0..hop).step_by((hop / 48).max(1)) {
                    for c in 0..ch.min(2) {
                        let (a, b) = (out[(i + j) * ch + c], data[(k + j) * ch + c]);
                        diff += (a - b) * (a - b);
                        energy += a * a + b * b;
                    }
                }
                let v = -diff / energy - 0.015 * k.abs_diff(center) as f32 / hop as f32;
                if v > score {
                    best = k;
                    score = v;
                }
            }
            best
        };
        for j in 0..size {
            let w = if j >= hop {
                1.
            } else {
                0.5 - 0.5 * (std::f32::consts::PI * j as f32 / hop as f32).cos()
            };
            for c in 0..ch {
                let y = &mut out[(i + j) * ch + c];
                *y += (data[(best + j) * ch + c] - *y) * w;
            }
        }
    }
    Ok(out)
}

// 음정 변경과 클립보드의 샘플레이트 변환에 동일한 보간기를 사용한다.
// pitch는 출력 한 프레임당 진행할 입력 프레임 수다.
pub(super) fn resample(
    x: &[f32],
    ch: usize,
    pitch: f64,
    m: usize,
    total: usize,
) -> Result<Vec<f32>> {
    let n = x.len() / ch;
    let mut data = Vec::new();
    let count = m
        .checked_mul(ch)
        .ok_or_else(|| anyhow::anyhow!("변환 구간이 너무 깁니다."))?;
    data.try_reserve_exact(count)?;
    data.resize(count, 0.);
    // Hann 윈도우를 씌운 sinc. 높은 쪽으로 이조할 때 접힘 잡음을 줄인다.
    let cutoff = 1. / pitch.max(1.);
    for (i, out) in data.chunks_exact_mut(ch).enumerate() {
        if i % 1024 == 0 {
            amm_runtime::progress::report(i as u64, total as u64);
        }
        let t = i as f64 * pitch;
        let mut total = 0.;
        for j in (t as usize).saturating_sub(15)..(t as usize + 17).min(n) {
            let a = std::f64::consts::PI * (t - j as f64);
            let w = if a == 0. {
                cutoff
            } else {
                (a * cutoff).sin() / a
            } * (0.5 + 0.5 * (a / 16.).cos());
            total += w;
            for c in 0..ch {
                out[c] += x[j * ch + c] * w as f32;
            }
        }
        for y in out {
            *y /= total as f32;
        }
    }
    Ok(data)
}

// 5ms 창의 에너지 증가량에서 강한 어택을 찾는다. 박자가 불명확하면 추정값을 생략한다.
pub fn attacks(x: &[f32], ch: usize, rate: usize) -> (Vec<usize>, Option<f64>) {
    let hop = (rate / 200).max(1);
    let mut last = 0.;
    let env: Vec<_> = amm_runtime::progress::items(x.chunks(hop * ch))
        .map(|f| {
            let level = (f.iter().map(|v| v * v).sum::<f32>() / f.len() as f32).sqrt();
            let d = level - last;
            last = level;
            d.max(0.)
        })
        .collect();
    let peak = env.iter().copied().fold(0., f32::max);
    let mut edges = vec![0];
    for (i, &d) in env.iter().enumerate() {
        if d > (peak * 0.18).max(1e-5)
            && i * hop - edges.last().unwrap() >= rate / 16
            && x.len() / ch - i * hop >= 4
            && env[i.saturating_sub(3)..(i + 4).min(env.len())]
                .iter()
                .all(|&v| v <= d)
        {
            edges.push(i * hop);
        }
    }
    edges.push(x.len() / ch);
    let energy = env.iter().map(|v| v * v).sum::<f32>();
    let mut bpm = None;
    let mut best = 0.24 * energy;
    for lag in (rate / (3 * hop)).max(1)..=(rate / hop).min(env.len() / 2) {
        let score = env.iter().zip(&env[lag..]).map(|(a, b)| a * b).sum::<f32>();
        if score > best {
            best = score;
            bpm = Some(60. * rate as f64 / (lag * hop) as f64);
        }
    }
    (edges, bpm)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_duration_and_pitch_are_independent() {
        let x: Vec<_> = (0..16000)
            .flat_map(|i| {
                let a = (std::f32::consts::TAU * 440. * i as f32 / 16000.).sin();
                [a, -a]
            })
            .collect();
        for (time, key, hz) in [(1.5, 0., 440.), (1., 12., 880.), (0.75, -12., 220.)] {
            let y = stretch(&x, 2, 16000, time, key).unwrap();
            assert_eq!(y.len(), (32000. * time) as usize);
            assert!(y.as_chunks::<2>().0.iter().all(|f| f[0] == -f[1]));
            let crossings = y
                .windows(3)
                .step_by(2)
                .filter(|v| v[0] <= 0. && v[2] > 0.)
                .count();
            assert!((crossings as f64 / time - hz).abs() < 4.);
        }
    }
    #[test]
    fn final_frame_survives_stretch() {
        let mut x = vec![0.; 44100];
        x[44099] = 0.5;
        for scale in [0.5, 1.25, 2.] {
            let y = stretch(&x, 1, 44100, scale, 0.).unwrap();
            assert_eq!(y.last(), Some(&0.5));
        }
    }
    #[test]
    fn drum_pulses_and_silence() {
        let mut x = vec![0.; 32000];
        assert_eq!(attacks(&x, 1, 8000), (vec![0, 32000], None));
        for f in x.as_chunks_mut::<4000>().0 {
            f[..50].fill(1.);
        }
        let (edges, bpm) = attacks(&x, 1, 8000);
        assert_eq!(bpm, Some(120.));
        assert_eq!(edges.len(), 9);
        assert_eq!(edges[2], 8000);
    }
}
