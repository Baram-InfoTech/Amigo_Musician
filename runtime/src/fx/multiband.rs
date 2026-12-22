use super::{Chain, Compressor, Processor};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub low: f32,
    pub high: f32,
    pub bands: [Compressor; 3],
}
impl Default for Split {
    fn default() -> Self {
        let c = Compressor {
            enabled: true,
            threshold_db: -18.,
            ratio: 2.,
            attack_ms: 12.,
            release_ms: 120.,
            makeup_db: 0.,
        };
        Self {
            low: 180.,
            high: 3200.,
            bands: [c; 3],
        }
    }
}
impl Split {
    pub fn valid(self) -> bool {
        (20.0..=18000.).contains(&self.low)
            && (self.low + 1.0..=20000.).contains(&self.high)
            && self.bands.iter().all(|c| c.valid())
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Bands {
    state: [[f32; 8]; 2],
    alpha: [f32; 2],
    processors: [Processor; 3],
}
impl Bands {
    pub fn new(spec: Split, rate: f32, ch: usize) -> Self {
        let mut result = Self {
            state: [[0.; 8]; 2],
            alpha: [0.; 2],
            processors: std::array::from_fn(|_| Processor::new(Chain::default(), rate, ch)),
        };
        result.configure(spec, rate);
        result
    }
    pub fn configure(&mut self, spec: Split, rate: f32) {
        self.alpha = [spec.low, spec.high]
            .map(|f| 1. - (-std::f32::consts::TAU * f.min(rate * 0.45) / rate).exp());
        for (p, c) in self.processors.iter_mut().zip(spec.bands) {
            let mut chain = Chain::default();
            chain.set_compression(c);
            p.configure(chain, false);
        }
    }
    pub fn process(&mut self, x: &mut [f32]) {
        // 두 저역 필터의 차로 중역을 구한다. 압축을 모두 끄면 원 신호와 같은 위상으로 합쳐진다.
        let mut parts = [[0.; 8]; 3];
        for (i, &v) in x.iter().enumerate() {
            for j in 0..2 {
                let z = &mut self.state[j][i];
                *z += self.alpha[j] * (v - *z);
                if z.abs() < 1e-20 {
                    *z = 0.;
                }
            }
            parts[0][i] = self.state[0][i];
            parts[1][i] = self.state[1][i] - self.state[0][i];
            parts[2][i] = v - self.state[1][i];
        }
        for (p, band) in self.processors.iter_mut().zip(&mut parts) {
            p.process(&mut band[..x.len()]);
        }
        for (i, v) in x.iter_mut().enumerate() {
            *v = parts[0][i] + parts[1][i] + parts[2][i];
        }
    }
    pub fn clear(&mut self) {
        self.state = [[0.; 8]; 2];
        for p in &mut self.processors {
            p.clear();
        }
    }
}
