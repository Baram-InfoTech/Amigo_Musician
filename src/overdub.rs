//! 녹음 미리 듣기와 최종 반영은 같은 위치의 같은 건반을 한 번만 발음한다.
//! 인덱스는 한 채널을 합치는 동안에만 유지하고 편집 기록이나 파일에는 저장하지 않는다.
use super::Note;

const ATTACK_EPSILON: f64 = 1e-9;

pub(super) fn same_attack(a: &Note, b: &Note) -> bool {
    a.key == b.key && (a.at - b.at).abs() < ATTACK_EPSILON
}

/// 긴 테이크를 매 화면마다 처음부터 선형 병합하면 음표 수의 제곱만큼 비교하게 된다.
/// 원본 순서를 바꾸지 않고, 같은 건반과 같은 정수 박 안의 후보만 비교한다.
#[derive(Default)]
pub(super) struct Overdub {
    attacks: std::collections::BTreeSet<(u8, i64, usize)>,
    edits: usize,
}

impl Overdub {
    pub(super) fn insert(&mut self, notes: &mut Vec<Note>, note: Note) {
        self.edits += 1;
        // 짧은 연주나 큰 악보에 음 몇 개만 추가할 때는 인덱스를 만드는 편이 더 비싸다.
        if self.edits <= 32 || notes.len() < 128 {
            if let Some(previous) = notes.iter_mut().find(|n| same_attack(n, &note)) {
                *previous = note;
            } else {
                notes.push(note);
            }
            return;
        }
        let entry = |n: &Note, index| (n.key, n.at.floor() as i64, index);
        if self.attacks.is_empty() {
            self.attacks
                .extend(notes.iter().enumerate().map(|(i, n)| entry(n, i)));
        }
        // 정수 경계를 사이에 둔 두 음도 기존 허용 오차 안이면 같은 음이다.
        // 후보가 여러 개일 때는 기존 선형 탐색과 같은 첫 번째 음을 교체한다.
        let lo = (note.key, (note.at - ATTACK_EPSILON).floor() as i64, 0);
        let hi = (
            note.key,
            (note.at + ATTACK_EPSILON).floor() as i64,
            usize::MAX,
        );
        let hit = self
            .attacks
            .range(lo..=hi)
            .filter_map(|&(_, _, i)| same_attack(&notes[i], &note).then_some(i))
            .min();
        if let Some(i) = hit {
            let old = entry(&notes[i], i);
            let next = entry(&note, i);
            if old != next {
                self.attacks.remove(&old);
                self.attacks.insert(next);
            }
            notes[i] = note;
        } else {
            self.attacks.insert(entry(&note, notes.len()));
            notes.push(note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_overdub_matches_first_hit_across_bar_boundaries() {
        let note = |at, key, len| Note {
            at,
            key,
            len,
            strength: 0.5,
            patch: None,
            pitch_curve: None,
            articulation: None,
        };
        let mut notes = vec![note(1., 60, 0.5), note(1. - 0.1e-9, 60, 1.)];
        let mut expected = notes.clone();
        let mut take = Overdub::default();
        for i in 0..1500 {
            let n = if i % 4 == 0 {
                note(
                    1. + if i % 8 == 0 { -0.4e-9 } else { 0.4e-9 },
                    60,
                    i as f64 + 1.,
                )
            } else {
                note((i * 7 % 231) as f64 / 4., (i % 9) as u8 + 60, i as f64 + 1.)
            };
            if let Some(old) = expected.iter_mut().find(|old| same_attack(old, &n)) {
                *old = n.clone();
            } else {
                expected.push(n.clone());
            }
            take.insert(&mut notes, n);
        }
        assert_eq!(notes, expected);
    }
}
