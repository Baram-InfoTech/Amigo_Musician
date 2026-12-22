//! 비트 0은 원음, 비트 1..N은 각 노드의 출력이다. 앞쪽 노드만 참조해
//! 오디오 콜백에서 위상 정렬이나 순환 검사 없이 한 번에 평가한다.
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct Graph(Vec<u64>);
impl Graph {
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn valid(&self, n: usize) -> bool {
        n <= 32
            && (self.empty()
                || (self.0.len() == n + 1
                    && self
                        .0
                        .iter()
                        .enumerate()
                        .all(|(i, &v)| v != 0 && v < (2u64 << i))))
    }
    pub fn mask(&self, i: usize) -> u64 {
        self.0.get(i).copied().unwrap_or(1 << i)
    }
    fn normalize(&mut self) {
        if self.0.iter().enumerate().all(|(i, &m)| m == 1 << i) {
            self.0.clear();
        }
    }
    pub fn toggle(&mut self, n: usize, source: usize, dest: usize) {
        if source > dest || dest > n || !self.valid(n) {
            return;
        }
        let next = self.mask(dest) ^ (1 << source);
        if next == 0 {
            return;
        }
        if self.empty() {
            self.0 = (0..=n).map(|i| 1 << i).collect();
        }
        self.0[dest] = next;
        self.normalize();
    }
    /// 프리셋을 이어 붙일 때 기존 최종 출력이 새 그래프의 원음이 된다.
    pub fn append(&mut self, n: usize, other: &Self, added: usize) {
        if n + added > 32 || !self.valid(n) || !other.valid(added) || self.empty() && other.empty()
        {
            return;
        }
        let prev = self.mask(n);
        let mut masks: Vec<_> = (0..n).map(|i| self.mask(i)).collect();
        for i in 0..=added {
            let m = other.mask(i);
            masks.push(((m & !1) << n) | if m & 1 == 1 { prev } else { 0 });
        }
        self.0 = masks;
        self.normalize();
    }
    pub fn remove(&mut self, i: usize) {
        if self.empty() {
            return;
        }
        let bypass = self.0.remove(i);
        let bit = 2u64 << i;
        for m in &mut self.0[i..] {
            *m = (*m & (bit - 1))
                | ((*m >> 1) & !(bit - 1))
                | if *m & bit != 0 { bypass } else { 0 };
        }
        self.normalize();
    }
    pub(super) fn mix(&self, idx: usize, results: &[[f32; 8]; 33], dst: &mut [f32]) {
        let mut mask = self.mask(idx);
        let scale = 1. / mask.count_ones() as f32;
        dst.fill(0.);
        while mask != 0 {
            let v = &results[mask.trailing_zeros() as usize];
            for (x, s) in dst.iter_mut().zip(v) {
                *x += s * scale;
            }
            mask &= mask - 1;
        }
    }
}
