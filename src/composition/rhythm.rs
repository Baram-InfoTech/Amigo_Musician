use super::*;
use crate::timeline::LaneIndex;

pub(super) struct Drums {
    steps: usize,
    hits: usize,
    rotate: usize,
    key: u8,
    bars: usize,
    swing: f64,
    gate: f64,
}
impl Default for Drums {
    fn default() -> Self {
        Self {
            steps: 16,
            hits: 4,
            rotate: 0,
            key: 36,
            bars: 1,
            swing: 50.,
            gate: 75.,
        }
    }
}

// 각 구간 전후의 누적 타격 수 차이로 나머지를 분산한다. 첫 타격이 0번에 오도록 정렬한다.
fn pulse(i: usize, n: usize, k: usize, rotation: usize) -> bool {
    ((i + n - rotation % n) % n * k) % n < k
}

impl Drums {
    fn offset(&self, i: usize) -> f64 {
        i as f64
            + if i % 2 == 1 {
                self.swing / 50. - 1.
            } else {
                0.
            }
    }
    // 오프그리드 연주나 다른 악기의 노트는 셀에 흡수하지 않는다.
    fn cells(
        &self,
        lane: &LaneIndex,
        notes: &[Note],
        start: f64,
        step: f64,
        patch: usize,
    ) -> std::collections::BTreeMap<(u8, usize), usize> {
        let mut cells = std::collections::BTreeMap::new();
        for id in lane.intersecting(notes, start - 1e-7, |at| {
            at < start + step * self.steps as f64
        }) {
            let n = &notes[id];
            let position = (n.at - start) / step;
            let i = position.round() as usize;
            if i < self.steps
                && (position - self.offset(i)).abs() < 1e-6
                && n.patch.is_none_or(|p| p == patch)
            {
                cells.entry((n.key, i)).or_insert(id);
            }
        }
        cells
    }
    pub(super) fn ui(&mut self, ui: &mut Ui, app: &mut Studio, d: &Dynamics) {
        let index = app.timeline_data(app.rhythm.bar_beats());
        let track = &app.p.tracks[app.track];
        let patch = &app.p.patches[track.patch];
        let mut pads: Vec<_> = crate::piano::playable_notes(
            patch,
            patch.technique(app.tr.performance.technique(app.track)),
        )
        .collect();
        if pads.is_empty() {
            ui.label(format!("{} · 0", tr("음표")));
            return;
        }
        if !pads.contains(&self.key) {
            self.key = pads[0];
        }
        if patch.family != Family::Drums {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("음표"));
                egui::ComboBox::from_id_salt("tone")
                    .selected_text(note_name(self.key))
                    .show_ui(ui, |ui| {
                        for &key in &pads {
                            ui.selectable_value(&mut self.key, key, note_name(key));
                        }
                    });
            });
            pads = vec![self.key];
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("마디"));
            ui.add(Number::new(&mut self.bars).range(1..=8));
            ui.label(tr("분할"));
            ui.add(Number::new(&mut self.steps).range(1..=64));
            ui.label(tr("스윙"));
            ui.add(Number::new(&mut self.swing).range(50.0..=74.0).suffix("%"));
            ui.label(tr("음표 길이"));
            ui.add(Number::new(&mut self.gate).range(1.0..=100.).suffix("%"));
        });
        let start = app.tr.beat;
        let step = app.rhythm.bar_beats() * self.bars as f64 / self.steps as f64;
        let cells = self.cells(
            &index.lanes[app.track],
            &track.notes,
            start,
            step,
            track.patch,
        );
        let mut remove = BTreeSet::new();
        let mut add = Vec::new();
        let times: Vec<_> = (0..self.steps)
            .map(|i| start + self.offset(i) * step)
            .collect();
        let duration = step * self.gate / 100.;
        let hit = |i: usize, key: u8| note(times[i], duration, key, d.at(i, times.len()));
        let mut edit = None;
        egui::ScrollArea::both()
            .auto_shrink([false, true])
            .max_height(230.)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(3., 3.);
                egui::Grid::new("pads")
                    .min_col_width(23.)
                    .spacing(egui::vec2(3., 3.))
                    .show(ui, |ui| {
                        ui.label(tr("음표"));
                        for i in 0..self.steps {
                            ui.weak(format!("{:02}", i + 1));
                        }
                        ui.end_row();
                        for &key in &pads {
                            let name = patch
                                .keymap
                                .get(&key)
                                .and_then(|&p| app.p.patches.get(p))
                                .unwrap_or(patch);
                            ui.selectable_value(&mut self.key, key, note_name(key))
                                .on_hover_text(&name.name);
                            for i in 0..self.steps {
                                let id = cells.get(&(key, i)).copied();
                                let preview = key == self.key
                                    && pulse(i, self.steps, self.hits.min(self.steps), self.rotate);
                                let mut button = egui::Button::new(if id.is_some() {
                                    "●"
                                } else if preview {
                                    "·"
                                } else {
                                    ""
                                })
                                .selected(id.is_some());
                                if id.is_none() {
                                    let v = ui.visuals();
                                    let shade = if i % 8 < 4 {
                                        v.widgets.inactive.weak_bg_fill
                                    } else {
                                        v.extreme_bg_color
                                    };
                                    button =
                                        button.fill(shade).stroke(v.widgets.inactive.bg_stroke);
                                }

                                let r = ui.add_sized([28., 24.], button).on_hover_text(format!(
                                    "{} · {:.3}",
                                    name.name,
                                    start + self.offset(i) * step
                                ));
                                if r.clicked() {
                                    self.key = key;
                                    if let Some(id) = id {
                                        remove.insert(id);
                                    } else {
                                        add.push(hit(i, key));
                                    }
                                }
                                if let Some(id) = id {
                                    egui::Popup::context_menu(&r)
                                        .close_behavior(
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                        )
                                        .show(|ui| {
                                            let mut n = track.notes[id].clone();
                                            ui.label(tr("강도"));
                                            ui.add(
                                                Number::new(&mut n.strength)
                                                    .range(0.001..=1.)
                                                    .speed(0.01),
                                            );
                                            ui.label(tr("음표 길이"));
                                            ui.add(
                                                Number::new(&mut n.len)
                                                    .range(0.001..=100000.)
                                                    .speed(0.01),
                                            );
                                            if n != track.notes[id] {
                                                edit = Some((id, n));
                                            }
                                        });
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        self.hits = self.hits.min(self.steps);
        self.rotate %= self.steps;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} · {}", tr("유클리드 리듬"), note_name(self.key)));
            ui.label(tr("타격 수"));
            ui.add(Number::new(&mut self.hits).range(0..=self.steps));
            ui.label(tr("회전"));
            ui.add(Number::new(&mut self.rotate).range(0..=self.steps - 1));
        });
        ui.horizontal_wrapped(|ui| {
            let fill = ui.button(tr("추가")).clicked();
            let replace = ui.button(tr("선택 행 교체")).clicked();
            if fill || replace {
                for i in 0..self.steps {
                    let want = pulse(i, self.steps, self.hits, self.rotate);
                    if let Some(&id) = cells.get(&(self.key, i)) {
                        if replace && !want {
                            remove.insert(id);
                        }
                    } else if want {
                        add.push(hit(i, self.key));
                    }
                }
            }
        });
        if let Some((id, n)) = edit {
            app.remember_channel_edit("드럼 스텝");
            app.p.tracks[app.track].notes[id] = n;
        } else {
            apply(app, "드럼 스텝", &remove, add);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn euclidean_is_balanced_for_all_grid_lengths() {
        for n in 1..=64 {
            for k in 0..=n {
                let positions: Vec<_> = (0..n).filter(|&i| pulse(i, n, k, n / 2)).collect();
                assert_eq!(positions.len(), k);
                for (j, &a) in positions.iter().enumerate() {
                    let gap = (positions[(j + 1) % k] + n - a - 1) % n + 1;
                    assert!((n / k..=n.div_ceil(k)).contains(&gap));
                }
            }
        }
    }
    #[test]
    fn cells_keep_unquantized_and_layered_notes() {
        let mut n = note(3., 1., 36, 0.8);
        n.patch = Some(1);
        let notes = [
            n,
            note(3.001, 1., 36, 0.9),
            note(3.3, 0.2, 38, 0.5),
            note(3., 0.2, 36, 0.5),
        ];
        let d = Drums {
            swing: 60.,
            ..Default::default()
        };
        let cells = d.cells(&LaneIndex::new(&notes), &notes, 3., 0.25, 0);
        assert_eq!(cells.len(), 2);
        assert_eq!(cells[&(36, 0)], 3);
        assert_eq!(cells[&(38, 1)], 2);
    }
}
