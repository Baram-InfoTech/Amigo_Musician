use super::*;
use rand::seq::SliceRandom;
pub(super) struct Arp {
    by_chord: bool,
    mode: usize,
    octaves: u8,
    repeat: usize,
    gate: f64,
    step: f64,
}
impl Default for Arp {
    fn default() -> Self {
        Self {
            by_chord: true,
            mode: 0,
            octaves: 1,
            repeat: 1,
            gate: 85.,
            step: 0.25,
        }
    }
}

impl Arp {
    fn pattern(&self, selection: &[&Note]) -> Vec<Note> {
        let mut notes: Vec<_> = (0..self.octaves)
            .flat_map(|oct| {
                selection.iter().filter_map(move |n| {
                    let key = n.key + oct * 12;
                    (key <= 127).then(|| Note {
                        key,
                        ..(**n).clone()
                    })
                })
            })
            .collect();
        if self.mode != 4 {
            notes.sort_by_key(|n| n.key);
        }
        if self.mode == 1 || self.mode == 3 {
            notes.reverse();
        }
        if (self.mode == 2 || self.mode == 3) && notes.len() > 2 {
            notes.extend(
                (1..notes.len() - 1)
                    .rev()
                    .map(|i| notes[i].clone())
                    .collect::<Vec<_>>(),
            );
        }
        if self.mode == 5 {
            notes.shuffle(&mut rand::thread_rng());
        }
        notes
    }
    fn render(&self, selection: &[&Note], d: &Dynamics) -> Vec<Note> {
        // 코드 진행을 한꺼번에 변환할 때는 원래 화음 시작 박을 보존한다.
        // 다음 화음과 겹치는 꼬리만 자르고 각 화음에서 다시 패턴을 시작한다.
        let grouped = self.grouped(selection);
        let mut result = Vec::new();
        let mut groups = selection
            .chunk_by(|a, b| !grouped || a.at == b.at)
            .peekable();
        while let Some(group) = groups.next() {
            let start = group[0].at;
            let end = groups.peek().map_or(f64::INFINITY, |g| g[0].at);
            let pattern = self.pattern(group);
            let count = self.repeat * pattern.len();
            for (i, mut n) in pattern.into_iter().cycle().take(count).enumerate() {
                n.at = start + self.step * i as f64;
                if n.at >= end {
                    break;
                }
                n.len = (self.step * self.gate / 100.).min(end - n.at);
                result.push(n);
            }
        }
        let count = result.len();
        for (i, n) in result.iter_mut().enumerate() {
            n.strength = d.at(i, count);
        }
        result
    }
    fn grouped(&self, selection: &[&Note]) -> bool {
        self.by_chord && selection.windows(2).any(|w| w[0].at == w[1].at)
    }
    pub(super) fn ui(&mut self, ui: &mut Ui, app: &mut Studio, d: &Dynamics) {
        let notes = &app.p.tracks[app.track].notes;
        let ids = &app.note_selection;
        if ids.is_empty() || ids.len() > 256 || ids.last().is_some_and(|&i| i >= notes.len()) {
            ui.label(format!("{} · 1–256", tr("선택 음표")));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (i, mode) in ["↑", "↓", "↑↓", "↓↑", "1 2 3", tr("순서 섞기")]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.mode, i, *mode);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("옥타브"));
            ui.add(Number::new(&mut self.octaves).range(1..=4));
            ui.label(tr("반복 횟수"));
            ui.add(Number::new(&mut self.repeat).range(1..=16));
            ui.label(tr("스텝"));
            ui.add(
                Number::new(&mut self.step)
                    .range(0.015625..=16.)
                    .speed(0.0625),
            );
            ui.label(tr("음표 길이"));
            ui.add(Number::new(&mut self.gate).range(1.0..=100.).suffix("%"));
        });
        let mut selected: Vec<_> = ids.iter().map(|&i| &notes[i]).collect();
        selected.sort_by(|a, b| a.at.total_cmp(&b.at));
        if selected.windows(2).any(|w| w[0].at == w[1].at) {
            ui.checkbox(&mut self.by_chord, tr("화음별로 연주"));
        }
        if self.mode != 5 {
            let preview = if self.grouped(&selected) {
                selected.chunk_by(|a, b| a.at == b.at).next().unwrap()
            } else {
                &selected
            };
            let p = self.pattern(preview);
            ui.label(format!(
                "{} × {}",
                p.iter()
                    .take(16)
                    .map(|n| note_name(n.key))
                    .collect::<Vec<_>>()
                    .join("  "),
                self.repeat
            ));
        }
        if ui.button(tr("적용")).clicked() {
            let add = self.render(&selected, d);
            apply(app, "아르페지오", &ids.clone(), add);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arp_orders_and_keeps_source_patch() {
        let mut root = note(3., 1., 60, 0.9);
        root.patch = Some(1);
        let third = note(3., 1., 64, 0.8);
        let fifth = note(3., 1., 67, 0.7);
        let input = [&root, &third, &fifth];
        let a = Arp {
            mode: 2,
            repeat: 2,
            ..Default::default()
        };
        let out = a.render(&input, &Dynamics::default());
        assert_eq!(
            out.iter().map(|n| n.key).collect::<Vec<_>>(),
            [60, 64, 67, 64, 60, 64, 67, 64]
        );
        assert_eq!(out[4].patch, Some(1));
        assert_eq!(out[7].at, 4.75);
    }

    #[test]
    fn progression_keeps_chord_boundaries_and_undo() {
        use crate::{edit_history::History, project::Project};
        let mut p = Project::studio();
        let mut history = History::new(&p);
        let original = vec![
            note(1., 1., 60, 0.7),
            note(1., 1., 64, 0.7),
            note(2., 1., 62, 0.7),
            note(2., 1., 65, 0.7),
        ];
        history.mark("코드 진행", Some(0));
        p.tracks[0].notes = original.clone();
        history.finish(&p);
        let chord_id = history.node_id();
        let a = Arp {
            repeat: 3,
            step: 0.4,
            ..Default::default()
        };
        let generated = a.render(
            &original.iter().collect::<Vec<_>>(),
            &Dynamics {
                from: 0.2,
                to: 1.,
                curve: Easing::Elastic,
            },
        );
        assert_eq!(generated.len(), 9);
        assert_eq!(generated[2].at + generated[2].len, 2.);
        assert_eq!(generated[3].at, 2.);
        assert_eq!(generated[3].key, 62);
        assert_eq!(generated[8].strength, 1.);
        history.mark("아르페지오", Some(0));
        p.tracks[0].notes = generated.clone();
        history.finish(&p);
        let arp_id = history.node_id();
        assert_eq!(history.restore(chord_id).unwrap().tracks[0].notes, original);
        let restored = history.restore(arp_id).unwrap();
        assert_eq!(restored.tracks[0].notes, generated);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("arp.amm");
        restored.save(&path).unwrap();
        assert_eq!(Project::open(&path).unwrap().tracks[0].notes, generated);
    }
}
