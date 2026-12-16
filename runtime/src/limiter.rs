//! Sample-peak limiter. One gain envelope keeps all output channels in balance.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct PeakLimiter {
    gain: f32,
    recovery: f32,
}

impl PeakLimiter {
    pub fn new(rate: u32) -> Self {
        Self {
            gain: 1.0,
            recovery: 1.0 - (-1.0 / (0.080 * rate as f32)).exp(),
        }
    }

    pub fn process(&mut self, frame: &mut [f32]) {
        let peak = frame
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let ceiling = 0.98;
        let required = if peak > ceiling { ceiling / peak } else { 1.0 };
        self.gain = (self.gain + (1.0 - self.gain) * self.recovery).min(required);
        for sample in frame {
            *sample *= self.gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_first_peak_and_recovers_without_changing_stereo_balance() {
        let mut limiter = PeakLimiter::new(48_000);
        let mut quiet = [0.4, -0.2];
        limiter.process(&mut quiet);
        assert_eq!(quiet, [0.4, -0.2]);
        let mut loud = [2., -1.];
        limiter.process(&mut loud);
        assert_eq!(loud, [0.98, -0.49]);
        limiter.process(&mut quiet);
        assert!(quiet[0] < 0.2);
        for _ in 0..48_000 {
            limiter.process(&mut [0.]);
        }
        assert!(limiter.gain > 0.999);
    }
}
