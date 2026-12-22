//! AMM에는 실제 음표와 편집 연결만 기록한다. 재생기에서 구절을 재귀적으로 펼치지 않는다.
use super::{Note, Project, Track};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Phrase {
    pub name: String,
    pub beats: f64,
    pub slots: Vec<Slot>,
}
#[derive(Serialize, Deserialize, Debug, Copy, Clone, PartialEq)]
pub struct Slot {
    pub track: usize,
    pub at: f64,
}
impl Slot {
    pub fn contains(self, n: &Note, len: f64) -> bool {
        n.at >= self.at && n.at < self.at + len
    }
    fn notes(self, tracks: &[Track], len: f64) -> Vec<Note> {
        tracks[self.track]
            .notes
            .iter()
            .filter(|n| self.contains(n, len))
            .map(|n| {
                let mut n = n.clone();
                n.at -= self.at;
                n
            })
            .collect()
    }
}
pub fn valid(groups: &[Phrase], count: usize) -> bool {
    let mut spans = Vec::new();
    for g in groups {
        if g.slots.is_empty() || !g.beats.is_finite() || g.beats <= 0. || g.name.len() > 512 {
            return false;
        }
        for &s in &g.slots {
            let end = s.at + g.beats;
            if s.track >= count || s.at < 0. || !end.is_finite() || end <= s.at {
                return false;
            }
            spans.push((s.track, s.at, end));
        }
    }
    spans.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    spans
        .windows(2)
        .all(|w| w[0].0 != w[1].0 || w[0].2 <= w[1].1)
}
pub fn place(
    p: &mut Project,
    which: Option<usize>,
    slot: Slot,
    beats: f64,
    link: bool,
) -> Result<usize> {
    // 오디오 클립은 개별적으로 위치와 페이드를 관리한다.
    if which.is_none() {
        let track = &p.tracks[slot.track];
        ensure!(
            !track
                .notes
                .iter()
                .any(|n| slot.contains(n, beats) && p.clip_patch(track, n).is_some()),
            "빈 구간에만 배치할 수 있습니다"
        );
    }
    let mut groups = p.song_info.phrases.clone();
    let i = which.unwrap_or(groups.len());
    if let Some(index) = which {
        let g = &mut groups[index];
        ensure!(
            !p.tracks[slot.track]
                .notes
                .iter()
                .any(|n| slot.contains(n, g.beats)),
            "빈 구간에만 배치할 수 있습니다"
        );
        g.slots.push(slot);
    } else {
        ensure!(
            p.tracks[slot.track]
                .notes
                .iter()
                .any(|n| slot.contains(n, beats)),
            "음표가 있는 셀을 선택하세요"
        );
        groups.push(Phrase {
            name: format!("구절 {}", i + 1),
            beats,
            slots: vec![slot],
        });
    }
    ensure!(
        valid(&groups, p.tracks.len()),
        "이미 연결된 구간과 겹칩니다"
    );
    if which.is_some() {
        let g = &groups[i];
        let notes = g.slots[0].notes(&p.tracks, g.beats);
        p.tracks[slot.track]
            .notes
            .extend(notes.into_iter().map(|mut n| {
                n.at += slot.at;
                n
            }));
    }
    if link || which.is_none() {
        p.song_info.phrases = groups;
    }
    Ok(i)
}

/// 한 번의 편집이 끝났을 때만 전파한다. 서로 다른 편집이 충돌하면 각 연주를 보존한다.
pub fn sync(p: &mut Project, old: &[Track], previous: &[Phrase]) -> (bool, bool) {
    let mut changed = false;
    let mut conflict = false;
    if p.song_info.phrases != previous || p.tracks.len() != old.len() {
        return (false, false);
    }
    p.song_info.phrases.retain(|g| {
        if g.slots.len() < 2 {
            return true;
        }
        let mut source = None;
        for &s in &g.slots {
            let notes = s.notes(&p.tracks, g.beats);
            if notes == s.notes(old, g.beats) {
                continue;
            }
            if let Some((_, ref earlier)) = source
                && &notes != earlier
            {
                conflict = true;
                changed = true;
                return false;
            }
            source = Some((s, notes));
        }
        if let Some((src, notes)) = source {
            for &s in &g.slots {
                if s == src {
                    continue;
                }
                let dest = &mut p.tracks[s.track].notes;
                dest.retain(|n| !s.contains(n, g.beats));
                dest.extend(notes.iter().cloned().map(|mut n| {
                    n.at += s.at;
                    n
                }));
                changed = true;
            }
        }
        true
    });
    (changed, conflict)
}
