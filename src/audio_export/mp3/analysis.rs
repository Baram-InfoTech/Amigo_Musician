//! 합성 필터의 전치 연산으로 PCM을 32개 서브밴드로 분리한다.
//! 채널별로 직전 15개 슬롯과 직전 MDCT 반 구간만 유지한다.
use super::{Block, tables::WINDOW};
use std::f64::consts::{FRAC_PI_2, PI};
use std::sync::LazyLock;

struct Kernels {
    window: [f32; 512],
    cosine: [[f32; 64]; 32],
    long: [[f32; 36]; 18],
    short: [[f32; 12]; 6],
    alias: [(f32, f32); 8],
}

fn mdct<const N: usize, const M: usize>() -> [[f32; N]; M] {
    std::array::from_fn(|k| {
        std::array::from_fn(|i| {
            let t = (i as f64 + 0.5) / N as f64;
            ((PI * (t + 0.25) * (2 * k + 1) as f64).cos() * 4. / N as f64) as f32
        })
    })
}

static DATA: LazyLock<Kernels> = LazyLock::new(|| {
    let window = std::array::from_fn(|i| {
        let x = if i <= 256 {
            WINDOW[i]
        } else if i % 64 == 0 {
            WINDOW[512 - i]
        } else {
            -WINDOW[512 - i]
        };
        x as f32 / 2_097_152.
    });
    let cosine = std::array::from_fn(|b| {
        std::array::from_fn(|i| (PI / 64. * ((16 + i) * (2 * b + 1)) as f64).cos() as f32)
    });
    let alias = [
        -0.6f32, -0.535, -0.33, -0.185, -0.095, -0.041, -0.0142, -0.0037,
    ]
    .map(|c| {
        let cos = (1. + c * c).sqrt().recip();
        (cos, c * cos)
    });
    Kernels {
        window,
        cosine,
        long: mdct(),
        short: mdct(),
        alias,
    }
});

fn taper(n: usize, i: usize) -> f32 {
    (FRAC_PI_2 * (2 * i + 1) as f64 / n as f64).sin() as f32
}

fn window(block: Block, i: usize) -> f32 {
    match block {
        Block::Start if i >= 18 => match i {
            18..=23 => 1.,
            24..=29 => taper(12, i - 18),
            _ => 0.,
        },
        Block::Stop => window(Block::Start, 35 - i),
        _ => taper(36, i),
    }
}

pub(super) struct Filter {
    history: [f32; 512],
    previous: [[f32; 18]; 32],
}

impl Filter {
    pub fn new() -> Self {
        Self {
            history: [0.; 512],
            previous: [[0.; 18]; 32],
        }
    }

    pub fn analyze(&mut self, input: &[f32], channel: usize, block: Block) -> [f32; 576] {
        let k = &*DATA;
        let mut bands = [[0.; 18]; 32];
        for (slot, chunk) in input.as_chunks::<64>().0.iter().enumerate() {
            self.history.copy_within(32.., 0);
            for i in 0..32 {
                self.history[480 + i] = chunk[2 * i + channel];
            }
            let mut folded = [0.; 64];
            for j in (0..512).step_by(64) {
                for (i, y) in folded.iter_mut().enumerate() {
                    *y += self.history[j + i] * k.window[j + i];
                }
            }
            for (b, band) in bands.iter_mut().enumerate() {
                let y = dot(&folded, &k.cosine[b]);
                band[slot] = if b & slot & 1 == 1 { -y } else { y };
            }
        }
        let mut spectrum = [0.; 576];
        let win: [f32; 36] = std::array::from_fn(|i| window(block, i));
        for b in 0..32 {
            let mut x = [0.; 36];
            x[..18].copy_from_slice(&self.previous[b]);
            x[18..].copy_from_slice(&bands[b]);
            if block == Block::Short {
                for w in 0..3 {
                    let y = std::array::from_fn(|i| x[6 + 6 * w + i] * taper(12, i));
                    for j in 0..6 {
                        spectrum[192 * w + 6 * b + j] = dot(&y, &k.short[j]);
                    }
                }
            } else {
                for i in 0..36 {
                    x[i] *= win[i];
                }
                for j in 0..18 {
                    spectrum[18 * b + j] = dot(&x, &k.long[j]);
                }
            }
        }
        self.previous = bands;
        if block == Block::Short {
            // 짧은 창은 주파수 대역 안에 세 창의 계수를 시간순으로 넣는다.
            let mut out = [0.; 576];
            let mut pos = 0;
            for pair in super::SHORT.windows(2) {
                for w in 0..3 {
                    let len = pair[1] - pair[0];
                    out[pos..pos + len]
                        .copy_from_slice(&spectrum[w * 192 + pair[0]..w * 192 + pair[1]]);
                    pos += len;
                }
            }
            return out;
        }
        for boundary in (18..576).step_by(18) {
            for (i, &(c, s)) in k.alias.iter().enumerate() {
                let (l, r) = (boundary - 1 - i, boundary + i);
                let (a, b) = (spectrum[l], spectrum[r]);
                spectrum[l] = a * c + b * s;
                spectrum[r] = b * c - a * s;
            }
        }
        spectrum
    }
}

#[inline]
fn dot<const N: usize>(a: &[f32; N], b: &[f32; N]) -> f32 {
    let mut sum = [0.; 4];
    for i in 0..N {
        sum[i % 4] += a[i] * b[i];
    }
    sum.iter().sum()
}
