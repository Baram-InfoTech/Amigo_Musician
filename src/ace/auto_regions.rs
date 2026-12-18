//! Phrase-level decisions on the same linear timeline used by the comparison player.
use super::{Model, Note, Selection, Sources, pitched, rate};
use crate::app::ace::selection::{Region, beat_at};
use amm_runtime::SongTime;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

const MODELS: [Model; 2] = [Model::Flash, Model::Lego];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub beats: u8,
    pub windows: Vec<Window>,
    pub edited: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub start: f32,
    pub end: f32,
    pub parts: Vec<Grade>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grade {
    pub scores: [f32; 2],
    pub selected: Model,
}

impl Report {
    pub fn index_at(&self, pos: f32) -> usize {
        self.windows
            .partition_point(|w| w.end <= pos)
            .min(self.windows.len() - 1)
    }

    pub fn validate(&self, count: usize) -> Result<()> {
        let mut end = 0.;
        ensure!(
            matches!(self.beats, 4 | 8 | 16) && !self.windows.is_empty(),
            "자동 구간 설정을 확인하세요."
        );
        for window in &self.windows {
            ensure!(
                window.start >= end
                    && window.end > window.start
                    && window.end.is_finite()
                    && window.parts.len() == count
                    && window
                        .parts
                        .iter()
                        .all(|g| g.scores.iter().all(|x| x.is_finite())),
                "구간별 평가 기록을 확인하세요."
            );
            end = window.end;
        }
        Ok(())
    }
}

#[derive(Default, Clone, Copy)]
struct Candidate {
    score: f32,
    first: Option<u8>,
    last: Option<u8>,
    cut_in: bool,
    cut_out: bool,
}

// Clip sustains to the window before evaluating harmony and occupancy.
// Shared notes (including existing material) are not competing additions.
fn candidate(
    notes: &[Note],
    backing: &[(f64, f64, u8)],
    start: f64,
    end: f64,
    center: Option<u8>,
) -> Candidate {
    let mut local = Vec::new();
    let mut c = Candidate::default();
    for note in notes.iter().take_while(|n| n.at < end) {
        let stop = note.at + note.len;
        if stop <= start {
            continue;
        }
        let at = note.at.max(start);
        c.cut_in |= note.at < start - 1e-6;
        c.cut_out |= stop > end + 1e-6;
        local.push(Note {
            at,
            len: stop.min(end) - at,
            ..note.clone()
        });
    }
    if let (Some(first), Some(last)) = (local.first(), local.last()) {
        if first.at - start < 0.5 {
            c.first = Some(first.key);
        }
        if end - (last.at + last.len) < 0.5 {
            c.last = Some(last.key);
        }
        c.score = rate(&local, backing, end - start, center, None).total as f32;
    }
    c
}

fn switch_cost(left: Candidate, right: Candidate) -> f32 {
    let leap = match (left.last, right.first) {
        (Some(a), Some(b)) => a.abs_diff(b).saturating_sub(7) as f32,
        _ => 0.,
    };
    1.5 + 1.5 * (u8::from(left.cut_out) + u8::from(right.cut_in)) as f32 + leap.min(12.) * 0.5
}

// Optimize the complete two-state path so a tiny local lead need not cause
// two awkward switches. Equal paths keep the whole-part recommendation.
fn choose(windows: &[[Candidate; 2]], default: Model) -> Vec<usize> {
    let mut previous = Vec::with_capacity(windows.len());
    let mut totals = windows[0].map(|c| c.score);
    for pair in windows.windows(2) {
        let mut from = [0, 1];
        let next = std::array::from_fn(|i| {
            let other = 1 - i;
            let switch = totals[other] - switch_cost(pair[0][other], pair[1][i]);
            if switch > totals[i] {
                from[i] = other;
            }
            pair[1][i].score + totals[i].max(switch)
        });
        previous.push(from);
        totals = next;
    }
    let mut i =
        usize::from(totals[1] > totals[0] || (totals[0] == totals[1] && default == Model::Lego));
    let mut result = vec![i; windows.len()];
    for (j, from) in previous.iter().enumerate().rev() {
        i = from[i];
        result[j] = i;
    }
    result
}

pub fn suggest(dir: &Path, count: usize, length: f32, beats: u8) -> Result<Selection> {
    let (src, mut score, other) = Sources::open(dir, count)?;
    let clock = SongTime::new(&score, crate::audio_export::RATE);
    let last = other
        .iter()
        .flatten()
        .map(|n| n.at + n.len)
        .fold(score.end(), f64::max);
    let [start, stop] = src.range.unwrap_or([0., last]);
    let stop = stop.min(beat_at(&clock, length, last.max(stop)));
    ensure!(
        matches!(beats, 4 | 8 | 16)
            && start >= 0.
            && stop > start
            && (stop - start) / f64::from(beats) <= 10000.,
        "분석할 작곡 구간을 확인하세요."
    );
    let mut edges = vec![start];
    let step = f64::from(beats);
    let mut at = start + step;
    // A very short final fragment belongs to the previous phrase.
    while at + step * 0.25 < stop {
        edges.push(at);
        at += step;
    }
    edges.push(stop);
    let mut report = Report {
        beats,
        edited: false,
        windows: edges
            .windows(2)
            .map(|w| Window {
                start: clock.seconds(w[0]) as f32,
                end: (clock.seconds(w[1]) as f32).min(length),
                parts: Vec::with_capacity(count),
            })
            .collect(),
    };
    let mut plan = Selection::from(src.decisions.iter().map(|d| d.selected).collect::<Vec<_>>());
    let mut candidates = Vec::new();
    for (i, mut alt) in other.into_iter().enumerate() {
        let track = &mut score.tracks[src.tracks[i]];
        let mut original = std::mem::take(&mut track.notes);
        original.sort_by(|a, b| a.at.total_cmp(&b.at));
        alt.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut takes = if plan.picks[i] == Model::Flash {
            [original, alt]
        } else {
            [alt, original]
        };
        let [flash, lego] = &mut takes;
        flash.retain(|note| {
            let lo = lego.partition_point(|n| n.at < note.at);
            let hi = lego.partition_point(|n| n.at <= note.at);
            if let Some(j) = lego[lo..hi].iter().position(|n| n == note) {
                track.notes.push(lego.remove(lo + j));
                false
            } else {
                true
            }
        });
        candidates.push(takes);
    }
    for (part, takes) in candidates.into_iter().enumerate() {
        // As in whole-part selection, include earlier chosen voices in the
        // backing for subsequent decisions, never both versions of a part.
        let backing = pitched(&score);
        let mut keys = takes.iter().flatten().map(|n| n.key).collect::<Vec<_>>();
        keys.sort_unstable();
        let center = keys.get(keys.len() / 2).copied();
        let grades = edges
            .windows(2)
            .map(|w| {
                let local = backing
                    .iter()
                    .copied()
                    .filter(|&(at, len, _)| at < w[1] && at + len > w[0])
                    .collect::<Vec<_>>();
                takes
                    .each_ref()
                    .map(|notes| candidate(notes, &local, w[0], w[1], center))
            })
            .collect::<Vec<_>>();
        let choices = choose(&grades, plan.picks[part]);
        for ((window, c), choice) in report.windows.iter_mut().zip(grades).zip(choices) {
            let model = MODELS[choice];
            window.parts.push(Grade {
                scores: c.map(|x| x.score),
                selected: model,
            });
            let r = Region {
                part,
                start: window.start,
                end: window.end,
                model,
            };
            if let Some(last) = plan.regions.last_mut()
                && last.part == part
                && last.model == model
            {
                last.end = r.end;
            } else {
                plan.regions.push(r);
            }
        }
        score.tracks[src.tracks[part]]
            .notes
            .extend(plan.notes(part, &clock, takes)?);
    }
    report.validate(count)?;
    plan.analysis = Some(report);
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_avoid_brief_marginal_switches_but_keep_strong_local_winners() {
        let pair = |a, b| {
            [a, b].map(|score| Candidate {
                score,
                ..Default::default()
            })
        };
        let windows = [
            pair(90., 50.),
            pair(70., 72.),
            pair(85., 70.),
            pair(40., 80.),
        ];
        assert_eq!(choose(&windows, Model::Flash), [0, 0, 0, 1]);
        assert_eq!(choose(&[pair(0., 0.); 3], Model::Lego), [1, 1, 1]);
        let mut rough = [pair(90., 10.), pair(72., 77.)];
        assert_eq!(choose(&rough, Model::Flash), [0, 1]);
        rough[0][0].last = Some(55);
        rough[1][1].first = Some(86);
        rough[1][1].cut_in = true;
        assert_eq!(choose(&rough, Model::Flash), [0, 0]);
    }
}
