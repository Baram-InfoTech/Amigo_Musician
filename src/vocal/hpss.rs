//! 시간축·주파수축 중앙값에 따른 타악기/지속음 분리.
//! 원음 전체의 스펙트럼을 쌓지 않고 17프레임만 유지한다.
use super::*;
use crate::project::{Pcm, PcmFormat};
use rustfft::{FftPlanner, num_complex::Complex32};

fn median(mut values: [f32; 17]) -> f32 {
    *values.select_nth_unstable_by(8, f32::total_cmp).1
}

pub(super) fn split(s: Sample, stop: &AtomicBool) -> Result<Vec<(String, Sample)>> {
    let channels = s.channels as usize;
    let frames = s.frames();
    ensure!(
        (1..=2).contains(&channels) && frames > 0 && s.pcm.iter().all(|v| v.is_finite()),
        "{}",
        tr("음원")
    );
    let n = (s.rate as usize / 32).next_power_of_two().clamp(512, 4096);
    let hop = n / 4;
    let bins = n / 2 + 1;
    let mut planner = FftPlanner::new();
    let forward = planner.plan_fft_forward(n);
    let inverse = planner.plan_fft_inverse(n);
    let mut scratch = vec![
        Complex32::default();
        forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len())
    ];
    let window: Vec<_> = (0..n)
        .map(|i| (std::f32::consts::PI * i as f32 / n as f32).sin().powi(2))
        .collect();
    let mut ring = vec![vec![Complex32::default(); n * channels]; 17];
    let mut power = vec![vec![0f32; bins]; 17];
    let mut hits = vec![0f32; s.pcm.len()];
    let steps = frames.div_ceil(hop) + 3;
    for step in 0..steps + 16 {
        check(stop)?;
        let slot = step % 17;
        let base = step.saturating_sub(8).min(steps - 1) * hop;
        power[slot].fill(0.);
        for (ch, block) in ring[slot].chunks_exact_mut(n).enumerate() {
            for (j, x) in block.iter_mut().enumerate() {
                let frame = (base + j).wrapping_sub(3 * hop);
                x.re = if frame < frames {
                    s.pcm[frame * channels + ch] * window[j]
                } else {
                    0.
                };
                x.im = 0.;
            }
            forward.process_with_scratch(block, &mut scratch);
            for (v, x) in power[slot].iter_mut().zip(block) {
                *v += x.norm_sqr();
            }
        }
        if step < 16 {
            continue;
        }
        let mid = (step - 8) % 17;
        for k in 0..bins {
            let harmonic = median(std::array::from_fn(|t| power[t][k]));
            let percussion = median(std::array::from_fn(|j| {
                power[mid][(k + j).saturating_sub(8).min(bins - 1)]
            }));
            // 양쪽 채널과 켤레 주파수에 동일한 마스크를 적용해 위상 관계를 보존한다.
            let mask = percussion / (harmonic + percussion + 1e-20);
            for block in ring[mid].chunks_exact_mut(n) {
                block[k] *= mask;
                if k > 0 && k < n / 2 {
                    block[n - k] *= mask;
                }
            }
        }
        for (ch, block) in ring[mid].chunks_exact_mut(n).enumerate() {
            inverse.process_with_scratch(block, &mut scratch);
            for (j, x) in block.iter().enumerate() {
                let frame = ((step - 16) * hop + j).wrapping_sub(3 * hop);
                if frame < frames {
                    // 홉이 창의 1/4일 때 Hann 창 제곱의 합은 1.5다.
                    hits[frame * channels + ch] += x.re * window[j] / (n as f32 * 1.5);
                }
            }
        }
        amm_runtime::progress::report((step - 15) as u64, steps as u64);
    }
    let rest = s.pcm.iter().zip(&hits).map(|(a, b)| a - b).collect();
    let sample = |v: Vec<f32>| Sample {
        source: String::new(),
        format: PcmFormat::F32,
        pcm: Arc::new(Pcm::from_values(v)),
        ..s.clone()
    };
    Ok(vec![
        (format!("HPSS · {}", tr("타악기")), sample(hits)),
        (format!("HPSS · {}", tr("반주")), sample(rest)),
    ])
}
