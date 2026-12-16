//! 256프레임씩 분할한 overlap-add 컨볼루션. 미리 계산한 IR을 공유하고
//! 입력 채널별 히스토리는 독립적으로 유지한다. 오디오 콜백에서 할당하지 않는다.
use crate::project::Sample;
use rustfft::{Fft, FftPlanner, num_complex::Complex32 as C};
use std::sync::Arc;
const B: usize = 256;
const N: usize = B * 2;
const DIRECT: usize = 16;
pub type Spectrum = [C; N];

/// 실제 CPU 믹서와 장치 선택 시험에서 같은 곱셈 루프를 쓴다.
/// head는 첫 파티션과 곱할 가장 최근 입력의 위치다.
pub fn accumulate_spectrum(
    sum: &mut Spectrum,
    impulse: &[Spectrum],
    history: &[Spectrum],
    head: usize,
) {
    assert!(head < history.len() && impulse.len() <= history.len());
    for (j, h) in impulse.iter().enumerate() {
        let frame = &history[(head + history.len() - j) % history.len()];
        for k in 0..N {
            sum[k] += h[k] * frame[k];
        }
    }
}

/// 장치별 구현은 데스크톱 앱이 제공한다. 루프와 잔향 상태는 기존 CPU 믹서가 소유한다.
pub trait ConvolutionTail: Send + Sync {
    fn key(&self) -> &str;
    fn process(
        &mut self,
        history: &[&[Spectrum]],
        head: usize,
        reset: bool,
        output: &mut [Spectrum],
    ) -> bool;
}

#[derive(Default)]
struct Accelerator {
    kernel: Option<Box<dyn ConvolutionTail>>,
    result: Vec<Spectrum>,
    cursor: usize,
    reset: bool,
}
impl Clone for Accelerator {
    // 장치 버퍼는 다른 재생 인스턴스와 공유하지 않는다.
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Accelerator {
    fn reset(&mut self) {
        self.cursor = 0;
        self.reset = true;
    }
    fn next(&mut self, lanes: &[Lane], head: usize) -> Option<&[Spectrum]> {
        let kernel = self.kernel.as_mut()?;
        if self.cursor == 0 {
            let mut history: [&[Spectrum]; 8] = [&[]; 8];
            for (dst, src) in history.iter_mut().zip(lanes) {
                *dst = &src.past;
            }
            if !kernel.process(&history[..lanes.len()], head, self.reset, &mut self.result) {
                self.kernel = None;
                return None;
            }
            self.reset = false;
        }
        let at = self.cursor;
        self.cursor = (at + lanes.len()) % self.result.len();
        Some(&self.result[at..at + lanes.len()])
    }
}

impl crate::Player {
    /// 오프라인 또는 선행 렌더 작업자 전용. 장치 콜백에서는 호출하지 않는다.
    pub fn install_convolution_tail(
        &mut self,
        batch: usize,
        build: impl FnOnce(&[Spectrum], usize, usize, usize) -> Option<Box<dyn ConvolutionTail>>,
    ) -> bool {
        let Some(ir) = self.mixer.rack.as_mut().and_then(|r| r.reverb.as_mut()) else {
            return false;
        };
        if !(1..=DIRECT).contains(&batch) || ir.impulse.len() / ir.ir_channels <= DIRECT {
            return false;
        }
        let Some(kernel) = build(&ir.impulse, ir.ir_channels, ir.lanes.len(), DIRECT) else {
            return false;
        };
        ir.accelerator = Accelerator {
            kernel: Some(kernel),
            result: vec![[C::default(); N]; batch * ir.lanes.len()],
            cursor: 0,
            reset: true,
        };
        self.checkpoints = None;
        true
    }
    /// CPU 전용이거나 장치가 중단됐으면 0이다.
    pub fn convolution_batch(&self) -> usize {
        let Some(ir) = self.mixer.rack.as_ref().and_then(|r| r.reverb.as_ref()) else {
            return 0;
        };
        if ir.accelerator.kernel.is_some() {
            ir.accelerator.result.len() / ir.lanes.len()
        } else {
            0
        }
    }

    /// 다음 블록부터 현재 순환 버퍼를 그대로 사용한다. 잔향이나 재생 위치를 초기화하지 않는다.
    pub fn disable_convolution_tail(&mut self) {
        if let Some(ir) = self.mixer.rack.as_mut().and_then(|r| r.reverb.as_mut()) {
            ir.accelerator = Accelerator::default();
            self.checkpoints = None;
        }
    }

    pub fn convolution_backend(&self) -> Option<&str> {
        Some(
            self.mixer
                .rack
                .as_ref()?
                .reverb
                .as_ref()?
                .accelerator
                .kernel
                .as_ref()?
                .key(),
        )
    }
}

#[derive(Clone)]
struct Lane {
    past: Vec<[C; N]>,
    out: [f32; N],
}
#[derive(Clone)]
pub(crate) struct Reverb {
    accelerator: Accelerator,
    impulse: Arc<[[C; N]]>,
    lanes: Vec<Lane>,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    scratch: Vec<C>,
    sum: [C; N],
    pos: usize,
    head: usize,
    pub tail: usize,
    ir_channels: usize,
}
impl Reverb {
    pub fn new(sample: &Sample, [start, _, _, end]: [usize; 4], rate: u32, ch: usize) -> Self {
        let mut plan = FftPlanner::new();
        let forward = plan.plan_fft_forward(N);
        let inverse = plan.plan_fft_inverse(N);
        let mut scratch = vec![
            C::default();
            forward
                .get_inplace_scratch_len()
                .max(inverse.get_inplace_scratch_len())
        ];
        let stride = sample.channels as usize;
        let ir_channels = stride.min(ch).min(2);
        let step = sample.rate as f64 / rate as f64;
        let len = (((end - start) as f64 / step).ceil() as usize).clamp(1, rate as usize * 2);
        let parts = len.div_ceil(B);
        let mut impulse = vec![[C::default(); N]; parts * ir_channels];
        for c in 0..ir_channels {
            let mut energy = 0.;
            for i in 0..len {
                let t = i as f64 * step;
                let j = (start + t as usize).min(end - 1);
                let a = sample.pcm[j * stride + c];
                let b = sample.pcm[(j + 1).min(end - 1) * stride + c];
                let v = a + (b - a) * t.fract() as f32;
                impulse[c * parts + i / B][i % B].re = v;
                energy += v * v;
            }
            let scale = 1. / energy.sqrt().max(1.);
            for part in &mut impulse[c * parts..(c + 1) * parts] {
                for x in &mut part[..B] {
                    x.re *= scale;
                }
                forward.process_with_scratch(part, &mut scratch);
            }
        }
        Self {
            accelerator: Accelerator::default(),
            impulse: impulse.into(),
            lanes: vec![
                Lane {
                    past: vec![[C::default(); N]; parts],
                    out: [0.; N]
                };
                ch
            ],
            forward,
            inverse,
            scratch,
            sum: [C::default(); N],
            pos: 0,
            head: 0,
            tail: 0,
            ir_channels,
        }
    }
    pub fn clear(&mut self) {
        self.accelerator.reset();
        self.pos = 0;
        self.head = 0;
        self.tail = 0;
        for lane in &mut self.lanes {
            lane.out.fill(0.);
            lane.past.fill([C::default(); N]);
        }
    }
    pub fn process(&mut self, x: &mut [f32]) {
        let parts = self.impulse.len() / self.ir_channels;
        if x.iter().any(|v| v.abs() > 1e-8) {
            self.tail = (parts + 2) * B;
        }
        if self.tail == 0 {
            x.fill(0.);
            return;
        }
        self.tail -= 1;
        for (lane, v) in self.lanes.iter_mut().zip(x) {
            lane.past[self.head][self.pos] = C::new(*v, 0.);
            *v = lane.out[self.pos];
        }
        self.pos += 1;
        if self.pos < B {
            return;
        }
        self.pos = 0;
        for lane in &mut self.lanes {
            let input = &mut lane.past[self.head];
            input[B..].fill(C::default());
            self.forward.process_with_scratch(input, &mut self.scratch);
        }
        // 최근 16개 파티션은 매번 CPU에서 처리한다. 나머지는 앞선 입력만으로
        // 다음 16블록까지 계산 가능하다. 장치가 실패해도 순환 버퍼에는 원본 FFT가 남는다.
        let batch = self.accelerator.next(&self.lanes, self.head);
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            if let Some(tail) = batch {
                self.sum = tail[i];
            } else {
                self.sum.fill(C::default());
            }
            let limit = if batch.is_some() { DIRECT } else { parts };
            let start = (i % self.ir_channels) * parts;
            accumulate_spectrum(
                &mut self.sum,
                &self.impulse[start..start + limit],
                &lane.past,
                self.head,
            );
            self.inverse
                .process_with_scratch(&mut self.sum, &mut self.scratch);
            for j in 0..B {
                lane.out[j] = lane.out[B + j] + self.sum[j].re / N as f32;
                lane.out[B + j] = self.sum[B + j].re / N as f32;
            }
        }
        self.head = (self.head + 1) % parts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn impulse_matches_direct_product_across_partitions() {
        let mut v = vec![0; 801];
        v[0] = 16384;
        v[401] = -8192;
        v[800] = 4096;
        let ir = Sample::from_i16(48000, v);
        let mut fx = Reverb::new(&ir, [0, 0, 0, 801], 48000, 2);
        for i in 0..2000 {
            let mut x = [if i == 255 { 1. } else { 0. }, 0.];
            fx.process(&mut x);
            let expected = match i {
                511 => 0.5,
                912 => -0.25,
                1311 => 0.125,
                _ => 0.,
            };
            assert!((x[0] - expected).abs() < 1e-5 && x[1] == 0.);
        }
        fx.clear();
        assert_eq!(fx.tail, 0);
    }
}

// FFT 계획과 임펄스 응답은 곡에 귀속된다. 이어 듣기에 필요한 순환 버퍼만 복원한다.
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct History {
    pos: usize,
    head: usize,
    tail: usize,
    lanes: Vec<(Vec<[f32; 2]>, Vec<f32>)>,
}
impl Reverb {
    pub(super) fn history(&self) -> History {
        History {
            pos: self.pos,
            head: self.head,
            tail: self.tail,
            lanes: self
                .lanes
                .iter()
                .map(|lane| {
                    (
                        lane.past.iter().flatten().map(|x| [x.re, x.im]).collect(),
                        lane.out.to_vec(),
                    )
                })
                .collect(),
        }
    }
    pub(super) fn restore(&mut self, h: History) -> Option<()> {
        if h.pos >= B
            || h.lanes.len() != self.lanes.len()
            || self.lanes.iter().zip(&h.lanes).any(|(l, (v, o))| {
                h.head >= l.past.len() || v.len() != l.past.len() * N || o.len() != N
            })
        {
            return None;
        }
        self.accelerator.reset();
        self.pos = h.pos;
        self.head = h.head;
        self.tail = h.tail;
        for (lane, (past, out)) in self.lanes.iter_mut().zip(h.lanes) {
            for (v, [re, im]) in lane.past.iter_mut().flatten().zip(past) {
                *v = C::new(re, im);
            }
            lane.out.copy_from_slice(&out);
        }
        Some(())
    }
}
