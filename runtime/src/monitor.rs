//! 뮤지션과 플레이어가 공유하는 출력 관찰 도구.
//! 장치 콜백에서는 최근 샘플만 기록하고, 무거운 주파수 분석은 화면 갱신 시 수행한다.
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::sync::{Arc, Mutex};

pub struct Signal<const N: usize> {
    pcm: [f32; N],
    next: usize,
}
impl<const N: usize> Default for Signal<N> {
    fn default() -> Self {
        Self {
            pcm: [0.; N],
            next: 0,
        }
    }
}
impl<const N: usize> Signal<N> {
    pub fn push(&mut self, value: f32) {
        self.pcm[self.next] = value;
        self.next = (self.next + 1) % N;
    }

    fn copy_into(&self, dest: &mut [f32; N]) {
        // 순환 버퍼를 회전시키지 않고 가장 오래된 위치부터 두 구간만 복사한다.
        let (old, new) = dest.split_at_mut(N - self.next);
        old.copy_from_slice(&self.pcm[self.next..]);
        new.copy_from_slice(&self.pcm[..self.next]);
    }

    pub fn ordered(&self) -> [f32; N] {
        let mut data = [0.; N];
        self.copy_into(&mut data);
        data
    }

    pub fn publish(&self, snapshot: &Mutex<[f32; N]>) {
        // 화면이 읽는 중이면 이번 표시만 건너뛰어 오디오 출력 지연을 막는다.
        if let Ok(mut dst) = snapshot.try_lock() {
            self.copy_into(&mut dst);
        }
    }
}

/// 고정 길이의 Hann 창, FFT 계획 및 임시 메모리를 화면마다 한 번만 준비한다.
pub struct Spectrum<const N: usize> {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    data: Vec<Complex32>,
    scratch: Vec<Complex32>,
    bins: Vec<f32>,
}
impl<const N: usize> Spectrum<N> {
    /// 주기형 창은 분모 N, 대칭형 창은 N-1이다. 각 앱의 기존 주파수 눈금을 유지한다.
    pub fn hann(periodic: bool) -> Self {
        assert!(N >= 2);
        let period = if periodic { N } else { N - 1 } as f32;
        let fft = FftPlanner::new().plan_fft_forward(N);
        Self {
            window: (0..N)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / period).cos())
                .collect(),
            data: vec![Complex32::default(); N],
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            bins: vec![0.; N / 2 + 1],
            fft,
        }
    }

    pub fn magnitudes(&mut self, pcm: &[f32; N]) -> &[f32] {
        for ((slot, &sample), &w) in self.data.iter_mut().zip(pcm).zip(&self.window) {
            *slot = Complex32::new(sample * w, 0.);
        }
        self.fft
            .process_with_scratch(&mut self.data, &mut self.scratch);
        // 실수 입력의 양수 주파수 절반만 표시한다. 단면 스펙트럼과 창의 이득을 함께 보정한다.
        for (dst, c) in self.bins.iter_mut().zip(&self.data) {
            *dst = c.norm() * (4. / N as f32);
        }
        &self.bins
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_wrap_and_busy_reader() {
        let mut signal = Signal::<4>::default();
        let snapshot = Mutex::new([0.; 4]);
        let read = snapshot.lock().unwrap();
        for i in 1..=7 {
            signal.push(i as f32);
            signal.publish(&snapshot);
        }
        assert_eq!(*read, [0.; 4]);
        drop(read);
        signal.publish(&snapshot);
        assert_eq!(signal.ordered(), [4., 5., 6., 7.]);
        assert_eq!(*snapshot.lock().unwrap(), signal.ordered());
    }

    #[test]
    fn both_windows_preserve_amplitude_and_clear_silence() {
        let tone = std::array::from_fn(|i| (std::f32::consts::TAU * i as f32 / 16.).sin() * 0.5);
        for periodic in [true, false] {
            let mut fft = Spectrum::<1024>::hann(periodic);
            assert!((fft.magnitudes(&tone)[64] - 0.5).abs() < 0.001);
            assert!(fft.magnitudes(&[0.; 1024]).iter().all(|&v| v == 0.));
        }
    }
}
