//! 선택 구간의 채널별 필터. 채널마다 지연 상태와 평균을 따로 관리한다.
use anyhow::{Result, ensure};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    Low,
    High,
    Notch,
    Dc,
    Invert,
}
impl Filter {
    pub const ALL: [Self; 5] = [Self::Low, Self::High, Self::Notch, Self::Dc, Self::Invert];
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "저역 통과",
            Self::High => "고역 통과",
            Self::Notch => "노치",
            Self::Dc => "DC 오프셋 제거",
            Self::Invert => "극성 반전",
        }
    }
    pub fn frequency(self) -> bool {
        matches!(self, Self::Low | Self::High | Self::Notch)
    }
    pub fn apply(self, area: &mut [f32], ch: usize, rate: u32, hz: f32) -> Result<()> {
        if self == Self::Invert {
            for v in area {
                *v = -*v;
            }
            return Ok(());
        }
        if self == Self::Dc {
            for c in 0..ch {
                let samples = area[c..].iter().step_by(ch);
                let mean =
                    samples.clone().map(|&v| f64::from(v)).sum::<f64>() / samples.len() as f64;
                for v in area[c..].iter_mut().step_by(ch) {
                    *v -= mean as f32;
                }
            }
            return Ok(());
        }
        ensure!(
            hz > 0. && hz < rate as f32 * 0.5,
            "주파수는 샘플레이트의 절반보다 낮아야 합니다."
        );
        // 2차 바이쿼드. 통과 필터는 버터워스 응답, 노치는 좁은 대역(Q=12)만 줄인다.
        let (sin, cos) = (std::f64::consts::TAU * f64::from(hz) / f64::from(rate)).sin_cos();
        let alpha = if self == Self::Notch {
            sin / 24.
        } else {
            sin * std::f64::consts::FRAC_1_SQRT_2
        };
        let (b0, b1) = match self {
            Self::Low => ((1. - cos) / 2., 1. - cos),
            Self::High => ((1. + cos) / 2., -1. - cos),
            _ => (1., -2. * cos),
        };
        for c in 0..ch {
            let (mut z1, mut z2) = (0., 0.);
            for v in area[c..].iter_mut().step_by(ch) {
                let x = f64::from(*v);
                let y = (b0 * x + z1) / (1. + alpha);
                z1 = b1 * x + 2. * cos * y + z2;
                z2 = b0 * x - (1. - alpha) * y;
                *v = y as f32;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_reject_only_the_expected_frequency_and_keep_channels_separate() {
        let response = |filter: Filter, hz: f32| {
            let mut data: Vec<_> = (0..4800)
                .flat_map(|i| [(std::f32::consts::TAU * hz * i as f32 / 48000.).sin(), 0.])
                .collect();
            filter.apply(&mut data, 2, 48000, 1000.).unwrap();
            assert!(data.iter().skip(1).step_by(2).all(|&v| v == 0.));
            data[4800..].iter().map(|v| v.abs()).fold(0., f32::max)
        };
        for (f, pass, stop) in [
            (Filter::Low, 100., 10000.),
            (Filter::High, 10000., 100.),
            (Filter::Notch, 100., 1000.),
        ] {
            assert!(response(f, pass) > 0.98);
            assert!(response(f, stop) < 0.02);
        }
    }
}
