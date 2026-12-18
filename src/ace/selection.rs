//! Part defaults with independent, half-open overrides on the comparison timeline.
use super::{Model, part::choice::auto_regions::Report};
use crate::project::Note;
use amm_runtime::SongTime;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Region {
    pub part: usize,
    pub start: f32,
    pub end: f32,
    pub model: Model,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Selection {
    pub picks: Vec<Model>,
    pub regions: Vec<Region>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<Report>,
}

impl From<Vec<Model>> for Selection {
    fn from(picks: Vec<Model>) -> Self {
        Self {
            picks,
            regions: vec![],
            analysis: None,
        }
    }
}

// Invert the same tempo map as the linear FLAC comparison, including
// tempo controls inside sustained notes. Keep the final edge exact.
pub(super) fn beat_at(clock: &SongTime, seconds: f32, last: f64) -> f64 {
    let t = f64::from(seconds);
    if t <= 0. {
        return 0.;
    }
    if t >= clock.seconds(last) {
        return last;
    }
    let (mut lo, mut hi) = (0., last);
    for _ in 0..52 {
        let mid = (lo + hi) * 0.5;
        if clock.seconds(mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

impl Selection {
    pub fn label(&self) -> &'static str {
        match &self.analysis {
            Some(r) if r.edited => "구간 수정",
            Some(_) => "구간 자동",
            None => "구간",
        }
    }
    pub fn saved_label(&self) -> String {
        if let Some(report) = &self.analysis {
            format!("{} {}박", self.label(), report.beats)
        } else if !self.regions.is_empty() {
            format!("구간 {}개", self.regions.len())
        } else {
            self.picks
                .iter()
                .map(|m| format!("{m:?}"))
                .collect::<Vec<_>>()
                .join(" / ")
        }
    }

    pub fn tab(&self) -> &'static str {
        if self.analysis.is_some() {
            self.label()
        } else {
            "직접 조합"
        }
    }
    pub fn listen_label(&self) -> &'static str {
        if self.analysis.is_some() {
            "저장본 듣기"
        } else {
            "직접 조합 듣기"
        }
    }

    pub fn decode(bytes: &[u8], count: usize) -> Result<Self> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Whole(Vec<Model>),
            Ranges(Selection),
        }
        let plan = match serde_json::from_slice(bytes)? {
            Saved::Whole(picks) => Self::from(picks),
            Saved::Ranges(plan) => plan,
        };
        ensure!(
            count > 0 && plan.picks.len() == count,
            "저장한 파트 개수를 확인하세요."
        );
        let mut ends = vec![0.; count];
        for r in &plan.regions {
            ensure!(
                r.part < count && r.start >= ends[r.part] && r.end.is_finite() && r.end > r.start,
                "저장한 구간의 순서와 시간을 확인하세요."
            );
            ends[r.part] = r.end;
        }
        if let Some(report) = &plan.analysis {
            report.validate(count)?;
        }
        Ok(plan)
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        Ok(if self.regions.is_empty() && self.analysis.is_none() {
            serde_json::to_vec_pretty(&self.picks)?
        } else {
            serde_json::to_vec_pretty(self)?
        })
    }

    pub fn assign(&mut self, new: Region) {
        if self.analysis.is_some()
            && self.in_range(new.part, new.start, new.end) != Some(new.model)
            && let Some(report) = &mut self.analysis
        {
            report.edited = true;
        }
        let mut updated = vec![new];
        for old in self.regions.drain(..) {
            if old.part != new.part || old.end <= new.start || old.start >= new.end {
                updated.push(old);
                continue;
            }
            if old.start < new.start {
                updated.push(Region {
                    end: new.start,
                    ..old
                });
            }
            if old.end > new.end {
                updated.push(Region {
                    start: new.end,
                    ..old
                });
            }
        }
        updated.sort_by(|a, b| a.part.cmp(&b.part).then(a.start.total_cmp(&b.start)));
        for r in updated {
            if let Some(last) = self.regions.last_mut()
                && last.part == r.part
                && last.end == r.start
                && last.model == r.model
            {
                last.end = r.end;
            } else {
                self.regions.push(r);
            }
        }
    }

    // Coalesce transitions at touching endpoints before producing audio or notes.
    pub fn cues(&self, part: usize) -> Vec<(f32, Model)> {
        let base = self.picks[part];
        let mut cues = vec![(0., base)];
        for r in self.regions.iter().filter(|r| r.part == part) {
            if cues.last().is_some_and(|c| c.0 == r.start) {
                cues.pop();
            }
            cues.push((r.start, r.model));
            cues.push((r.end, base));
        }
        cues.dedup_by_key(|c| c.1);
        cues
    }

    pub fn in_range(&self, part: usize, start: f32, end: f32) -> Option<Model> {
        let cues = self.cues(part);
        let i = cues.partition_point(|c| c.0 <= start);
        if cues.get(i).is_some_and(|c| c.0 < end) {
            None
        } else {
            Some(cues[i - 1].1)
        }
    }

    pub fn notes(
        &self,
        part: usize,
        clock: &SongTime,
        mut takes: [Vec<Note>; 2],
    ) -> Result<Vec<Note>> {
        let cues = self.cues(part);
        if cues.len() == 1 {
            return Ok(std::mem::take(
                &mut takes[usize::from(cues[0].1 == Model::Lego)],
            ));
        }
        for take in &mut takes {
            take.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        let last = takes
            .iter()
            .flatten()
            .map(|n| n.at + n.len)
            .fold(0., f64::max);
        let mut boundaries: Vec<_> = cues.iter().map(|&(s, _)| beat_at(clock, s, last)).collect();
        boundaries.push(last);
        let mut result = Vec::new();
        for (index, notes) in takes.iter().enumerate() {
            let other = &takes[1 - index];
            for note in notes {
                let end = note.at + note.len;
                let first = boundaries
                    .partition_point(|&b| b <= note.at)
                    .saturating_sub(1);
                // Original notes shared by both candidates retain their full
                // articulation, including polyphony and notes spanning a cut.
                let equal = &other[other.partition_point(|n| n.at < note.at)
                    ..other.partition_point(|n| n.at <= note.at)];
                if equal.contains(note) {
                    if index == 0 {
                        result.push(note.clone());
                    }
                    continue;
                }
                for i in first..cues.len() {
                    if boundaries[i] >= end {
                        break;
                    }
                    if usize::from(cues[i].1 == Model::Lego) != index {
                        continue;
                    }
                    let at = note.at.max(boundaries[i]);
                    let stop = end.min(boundaries[i + 1]);
                    if at == note.at && stop == end {
                        result.push(note.clone());
                    } else if stop - at >= 0.04 {
                        ensure!(
                            note.pitch_curve.is_none() && note.articulation.is_none(),
                            "표현 정보가 있는 음표의 중간을 나눌 수 없습니다."
                        );
                        result.push(Note {
                            at,
                            len: stop - at,
                            ..note.clone()
                        });
                    }
                }
            }
        }
        result.sort_by(|a, b| a.at.total_cmp(&b.at));
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Model::*;
    #[test]
    fn overrides_split_merge_and_round_trip_without_touching_other_parts() -> Result<()> {
        let mut plan = Selection::from(vec![Flash, Lego]);
        let set = |part, start, end, model| Region {
            part,
            start,
            end,
            model,
        };
        plan.assign(set(0, 1., 8., Lego));
        plan.assign(set(1, 2., 9., Flash));
        plan.assign(set(0, 3., 5., Flash));
        assert_eq!(
            plan.cues(0),
            [
                (0., Flash),
                (1., Lego),
                (3., Flash),
                (5., Lego),
                (8., Flash)
            ]
        );
        assert_eq!(plan.in_range(0, 1., 8.), None);
        assert_eq!(plan.in_range(0, 3., 5.), Some(Flash));
        plan.assign(set(0, 3., 5., Lego));
        assert_eq!(plan.regions, [set(0, 1., 8., Lego), set(1, 2., 9., Flash)]);
        assert_eq!(Selection::decode(&plan.encode()?, 2)?, plan);
        assert!(Selection::decode(&plan.encode()?, 1).is_err());
        plan.regions.push(set(1, 8., 10., Flash));
        assert!(Selection::decode(&plan.encode()?, 2).is_err());
        Ok(())
    }
}
