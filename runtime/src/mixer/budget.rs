//! 악보 재생과 내보내기는 기본 무제한이다. 실시간 경로만 실제 처리 시간을
//! 기기 버퍼 길이와 비교해 다음 블록의 동시 발음 예산을 조절한다.
use super::{MixedVoice, Mixer};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoicePolicy {
    #[default]
    Unlimited,
    Fixed(usize),
    Auto,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct VoiceStats {
    pub active: usize,
    pub peak: usize,
    pub omitted: u64,
    pub limit: Option<usize>,
    pub threads: usize,
    pub load: f32,
}

#[derive(Default)]
pub(super) struct Budget {
    pub policy: VoicePolicy,
    limit: Option<usize>,
    load: f32,
    slow: usize,
    fast: usize,
    initial: usize,
    peak: usize,
    omitted: u64,
}
impl Budget {
    fn set(&mut self, policy: VoicePolicy, workers: usize) {
        if policy == self.policy {
            return;
        }
        self.policy = policy;
        self.slow = 0;
        self.fast = 0;
        self.initial = 64 * workers;
        self.limit = match policy {
            VoicePolicy::Unlimited => None,
            VoicePolicy::Fixed(n) => Some(n.max(1)),
            VoicePolicy::Auto => Some(self.initial),
        };
    }
    fn observe(&mut self, n: usize, load: f32) {
        self.load += 0.15 * (load - self.load);
        if self.policy != VoicePolicy::Auto {
            return;
        }
        let limit = self.limit.unwrap();
        if load > 0.90 && n > 16 {
            self.fast = 0;
            self.slow += 1;
            if self.slow >= 3 {
                self.limit =
                    Some(((n as f32 * 0.75 / load.max(self.load)) as usize).clamp(16, limit));
                self.slow = 0;
            }
        } else {
            self.slow = 0;
            // 부하가 사라지면 다음 첫 화음도 원래 수용량까지 발음할 수 있게 복구한다.
            if (n >= limit / 2 || limit < self.initial) && self.load < 0.65 && load < 0.75 {
                self.fast += 1;
                if self.fast >= 32 {
                    let next = limit.saturating_add((limit / 8).max(8));
                    self.limit = Some(if n < limit / 2 {
                        next.min(self.initial)
                    } else {
                        next
                    });
                    self.fast = 0;
                }
            } else {
                self.fast = 0;
            }
        }
    }
    pub fn admit(&mut self, voices: &mut Vec<MixedVoice>, seat: u8, quiet: bool) -> bool {
        if self.limit.is_some_and(|l| voices.len() >= l) {
            self.omitted += 1;
            let Some(i) = victim(voices, seat, quiet) else {
                return false;
            };
            voices.remove(i);
        }
        self.peak = self.peak.max(voices.len() + 1);
        true
    }
}

// 소리가 없는 보이스, 뒷자리 연주자, 가장 오래된 발음 순으로 양보한다.
fn victim(voices: &[MixedVoice], seat: u8, quiet: bool) -> Option<usize> {
    if let Some(i) = voices.iter().position(|v| v.gain.target == [0.; 8]) {
        return Some(i);
    }
    if quiet {
        return None;
    }
    voices
        .iter()
        .enumerate()
        .filter_map(|(i, v)| {
            let n = v.part.as_ref()?.seat();
            (n > seat).then_some((n, i))
        })
        .max_by_key(|&(n, _)| n)
        .map(|(_, i)| i)
        .or((seat == 0).then_some(0))
}

impl Mixer {
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn adaptive(&self) -> bool {
        self.budget.policy == VoicePolicy::Auto
    }
    pub fn set_voice_policy(&mut self, policy: VoicePolicy) {
        self.budget.set(policy, self.worker.capacity());
        self.enforce_limit();
    }
    pub(super) fn enforce_limit(&mut self) {
        if let Some(limit) = self.budget.limit {
            while self.voices.len() > limit {
                let i = victim(&self.voices, 0, false).unwrap();
                self.voices.remove(i);
                self.budget.omitted += 1;
            }
        }
        self.budget.peak = self.budget.peak.max(self.voices.len());
    }
    pub fn observe_render(&mut self, elapsed: Duration, frames: usize) {
        if frames == 0 {
            return;
        }
        self.budget.observe(
            self.voices.len(),
            elapsed.as_secs_f32() * self.rate / frames as f32,
        );
        self.enforce_limit();
    }
    pub fn voice_stats(&self) -> VoiceStats {
        VoiceStats {
            active: self.voices.len(),
            peak: self.budget.peak,
            omitted: self.budget.omitted,
            limit: self.budget.limit,
            threads: self.worker.peak,
            load: self.budget.load,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_spikes_do_not_cut_notes_and_idle_cannot_inflate_capacity() {
        let mut b = Budget::default();
        b.set(VoicePolicy::Auto, 4);
        for _ in 0..300 {
            b.observe(0, 0.);
        }
        assert_eq!(b.limit, Some(256));
        b.observe(256, 1.5);
        b.observe(256, 0.4);
        assert_eq!(b.limit, Some(256));
        for _ in 0..3 {
            b.observe(256, 1.5);
        }
        assert_eq!(b.limit, Some(128));
        for _ in 0..40 {
            b.observe(128, 0.2);
        }
        assert!(b.limit.unwrap() > 128);
        for _ in 0..400 {
            b.observe(0, 0.);
        }
        assert_eq!(b.limit, Some(256));
        b.set(VoicePolicy::Unlimited, 4);
        for _ in 0..10 {
            b.observe(2048, 3.);
        }
        assert_eq!(b.limit, None);
    }
}
