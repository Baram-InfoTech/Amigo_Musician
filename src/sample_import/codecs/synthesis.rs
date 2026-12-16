//! 주파수 계수를 18개 시간 슬롯으로 되돌리고 직전 15개 슬롯과 합성한다.
use super::{Unit, tables::WINDOW};
use std::{array::from_fn, f64::consts::PI, sync::LazyLock};

struct Matrix {
    long: [[[f32; 36]; 18]; 4],
    short: [[f32; 12]; 6],
    cosine: [[f32; 64]; 32],
    window: [[f32; 32]; 16],
    alias: [(f32, f32); 8],
}
fn mdct<const K: usize, const N: usize>(kind: usize) -> [[f32; N]; K] {
    from_fn(|k| {
        from_fn(|i| {
            let window = |j: usize, n: usize| (PI * (j as f64 + 0.5) / n as f64).sin();
            let j = if kind == 3 { 35 - i } else { i };
            let w = if kind == 0 || j < 18 {
                window(i, N)
            } else if j < 24 {
                1.
            } else if j < 30 {
                window(j - 18, 12)
            } else {
                0.
            };
            (w * (PI * ((i as f64 + 0.5) / N as f64 + 0.25) * (2 * k + 1) as f64).cos()) as f32
        })
    })
}
static MATRIX: LazyLock<Matrix> = LazyLock::new(|| Matrix {
    long: from_fn(mdct),
    short: mdct(0),
    cosine: from_fn(|k| from_fn(|j| (PI / 64. * ((16 + j) * (2 * k + 1)) as f64).cos() as f32)),
    window: from_fn(|t| {
        from_fn(|j| {
            let i = 32 * t + j;
            let x = if i <= 256 {
                WINDOW[i]
            } else if i % 64 == 0 {
                WINDOW[512 - i]
            } else {
                -WINDOW[512 - i]
            };
            x as f32 / 65536.
        })
    }),
    alias: [
        -0.6f32, -0.535, -0.33, -0.185, -0.095, -0.041, -0.0142, -0.0037,
    ]
    .map(|x| {
        let c = (1. + x * x).sqrt().recip();
        (c, c * x)
    }),
});
#[derive(Clone, Copy)]
pub(super) struct Filter {
    overlap: [[f32; 18]; 32],
    history: [[f32; 64]; 16],
    head: usize,
}
impl Default for Filter {
    fn default() -> Self {
        Self {
            overlap: [[0.; 18]; 32],
            history: [[0.; 64]; 16],
            head: 0,
        }
    }
}

impl Filter {
    pub(super) fn run(&mut self, g: &Unit, x: &mut [f32; 576], out: &mut [f32; 576]) {
        let m = &*MATRIX;
        let long = if g.kind != 2 {
            32
        } else if g.mixed {
            2
        } else {
            0
        };
        for k in 1..long {
            for (i, &(c, s)) in m.alias.iter().enumerate() {
                let (l, r) = (18 * k - 1 - i, 18 * k + i);
                let (a, b) = (x[l], x[r]);
                x[l] = a * c - b * s;
                x[r] = b * c + a * s;
            }
        }
        let mut slots = [[0.; 32]; 18];
        for (k, band) in x.as_chunks::<18>().0.iter().enumerate() {
            let mut samples = [0.; 36];
            if band.iter().any(|&v| v != 0.) {
                if k < long {
                    let kind = if g.kind == 2 { 0 } else { g.kind };
                    for (&v, row) in band.iter().zip(&m.long[kind]) {
                        for i in 0..36 {
                            samples[i] += v * row[i]
                        }
                    }
                } else {
                    for w in 0..3 {
                        for (j, row) in m.short.iter().enumerate() {
                            let v = band[j * 3 + w];
                            for i in 0..12 {
                                samples[6 + 6 * w + i] += v * row[i]
                            }
                        }
                    }
                }
            }
            for i in 0..18 {
                let value = samples[i] + self.overlap[k][i];
                slots[i][k] = if i & k & 1 == 1 { -value } else { value };
            }
            self.overlap[k].copy_from_slice(&samples[18..]);
        }
        for (slot, block) in slots.iter().zip(out.as_chunks_mut::<32>().0) {
            self.head = (self.head + 15) & 15;
            let mut v = [0.; 64];
            for (&s, row) in slot.iter().zip(&m.cosine) {
                for i in 0..64 {
                    v[i] += s * row[i]
                }
            }
            self.history[self.head] = v;
            let mut sum = [0.; 32];
            for t in 0..16 {
                let h = &self.history[(self.head + t) & 15];
                let j = (t & 1) * 32;
                for i in 0..32 {
                    sum[i] += m.window[t][i] * h[j + i]
                }
            }
            block.copy_from_slice(&sum);
        }
    }
}
