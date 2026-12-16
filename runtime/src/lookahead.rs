//! 장치가 한 번에 가져가는 프레임 수와 실제 렌더 비용으로 PCM 대기열 깊이를 정한다.
//! 시간 단위는 256프레임 블록이다. 장치 요청보다 작은 버퍼로 시작하지 않는다.
use std::time::Duration;

#[derive(Default)]
pub struct Lookahead {
    pressure: usize,
    reserve: usize,
}
impl Lookahead {
    pub fn observe(&mut self, elapsed: Duration, rate: u32) {
        let cost = elapsed.as_secs_f64() * f64::from(rate) / 256.;
        if cost >= 0.8 {
            self.pressure += 1;
            if self.pressure >= 3 {
                self.reserve = (self.reserve + 4).min(Self::blocks(rate, 500));
                self.pressure = 0;
            }
        } else {
            self.pressure = 0;
        }
        self.reserve = self
            .reserve
            .max(((cost * 4.).ceil() as usize).min(Self::blocks(rate, 250)));
    }
    pub fn starved(&mut self, rate: u32) {
        self.reserve = (self.reserve.max(Self::blocks(rate, 64)) * 2).min(Self::blocks(rate, 500));
    }
    fn blocks(rate: u32, ms: usize) -> usize {
        (rate as usize * ms).div_ceil(256000)
    }
    pub fn target(&self, rate: u32, ms: usize, device_frames: usize) -> usize {
        let need = if ms == 0 {
            Self::blocks(rate, 64).max(self.reserve)
        } else {
            Self::blocks(rate, ms)
        };
        need.max(2 * device_frames.div_ceil(256)).max(4)
    }
}
