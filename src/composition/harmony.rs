use super::*;
const NAMES: [&str; 12] = [
    "C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B",
];
const KINDS: &[(&str, &[u8])] = &[
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("dim", &[0, 3, 6]),
    ("aug", &[0, 4, 8]),
    ("sus4", &[0, 5, 7]),
    ("sus2", &[0, 2, 7]),
    ("7", &[0, 4, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("m7", &[0, 3, 7, 10]),
    ("m7♭5", &[0, 3, 6, 10]),
    ("dim7", &[0, 3, 6, 9]),
    ("mMaj7", &[0, 3, 7, 11]),
    ("6", &[0, 4, 7, 9]),
    ("m6", &[0, 3, 7, 9]),
];
fn mask(keys: impl Iterator<Item = u8>) -> u16 {
    keys.fold(0, |m, k| m | 1 << (k % 12))
}

fn chord(keys: impl Iterator<Item = u8>) -> String {
    let mut bass = 128;
    let notes = mask(keys.inspect(|&key| bass = bass.min(key)));
    if notes == 0 {
        return "—".into();
    }
    let bass = bass % 12;
    // 전위된 화음은 실제 최저음을 슬래시 뒤에 붙인다. 모호하면 베이스가 근음인 해석 우선.
    if (3..=4).contains(&notes.count_ones()) {
        for offset in 0..12 {
            let root = (bass + offset) % 12;
            for (suffix, intervals) in KINDS {
                if mask(intervals.iter().map(|&x| root + x)) == notes {
                    let mut s = format!("{}{suffix}", NAMES[root as usize]);
                    if root != bass {
                        s.push('/');
                        s.push_str(NAMES[bass as usize]);
                    }
                    return s;
                }
            }
        }
    }
    NAMES
        .iter()
        .enumerate()
        .filter_map(|(i, n)| (notes & (1 << i) != 0).then_some(*n))
        .collect::<Vec<_>>()
        .join(" ")
}

// 키맵의 실제 악기와 음소거·솔로 상태를 분석과 진행 추천에서 동일하게 해석한다.
fn pitched(p: &crate::project::Project, track: &crate::project::Track, n: &Note) -> bool {
    let patch = if track.use_channel_patch {
        track.patch
    } else {
        n.patch.unwrap_or(track.patch)
    };
    n.strength > 0. && p.patches[patch].family != Family::Drums
}
pub(crate) fn analysis(app: &mut Studio) -> String {
    let index = app.timeline_data(app.rhythm.bar_beats());
    let at = app.tr.beat;
    let p = &app.p;
    let solo = p.tracks.iter().any(|t| t.solo);
    chord(
        p.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.mute && (!solo || t.solo))
            .flat_map(|(i, t)| {
                index.lanes[i]
                    .intersecting(&t.notes, at, |b| b <= at)
                    .map(move |id| &t.notes[id])
                    .filter(move |n| pitched(p, t, n))
                    .map(|n| n.key)
            }),
    )
}

pub(super) struct Progression {
    tonic: u8,
    octave: u8,
    minor: bool,
    seventh: bool,
    length: f64,
    degrees: Vec<usize>,
}
impl Default for Progression {
    fn default() -> Self {
        Self {
            tonic: 0,
            octave: 3,
            minor: false,
            seventh: false,
            length: 4.,
            degrees: vec![0, 4, 5, 3],
        }
    }
}
impl Progression {
    fn keys(&self, degree: usize) -> Vec<u8> {
        let scale = if self.minor {
            [0, 2, 3, 5, 7, 8, 10]
        } else {
            [0, 2, 4, 5, 7, 9, 11]
        };
        (0..if self.seventh { 4 } else { 3 })
            .map(|i| {
                let step = degree + i * 2;
                (self.octave + 1) * 12 + self.tonic + scale[step % 7] + (step / 7) as u8 * 12
            })
            .collect()
    }
    fn notes(&self, start: f64, d: &Dynamics) -> Vec<Note> {
        self.degrees
            .iter()
            .enumerate()
            .flat_map(|(i, &degree)| {
                self.keys(degree).into_iter().map(move |key| {
                    note(
                        start + i as f64 * self.length,
                        self.length,
                        key,
                        d.at(i, self.degrees.len()),
                    )
                })
            })
            .collect()
    }
    fn label(&self, degree: usize) -> String {
        chord(self.keys(degree).into_iter())
    }
    fn fit(&mut self, app: &mut Studio) {
        let index = app.timeline_data(app.rhythm.bar_beats());
        let solo = app.p.tracks.iter().any(|t| t.solo);
        let candidates: Vec<_> = (0..7).map(|d| mask(self.keys(d).into_iter())).collect();
        for (i, degree) in self.degrees.iter_mut().enumerate() {
            let at = app.tr.beat + i as f64 * self.length;
            let mut score = [0.; 7];
            for (lane, t) in index.lanes.iter().zip(&app.p.tracks) {
                if t.mute || (solo && !t.solo) {
                    continue;
                }
                for id in lane.intersecting(&t.notes, at, |b| b < at + self.length) {
                    let n = &t.notes[id];
                    if !pitched(&app.p, t, n) {
                        continue;
                    }
                    let weight = ((n.at + n.len).min(at + self.length) - n.at.max(at))
                        * f64::from(n.strength);
                    for (k, &m) in candidates.iter().enumerate() {
                        if m & (1 << (n.key % 12)) != 0 {
                            score[k] += weight;
                        }
                    }
                }
            }
            for j in 0..7 {
                if score[j] > score[*degree] {
                    *degree = j;
                }
            }
        }
    }
    pub(super) fn ui(&mut self, ui: &mut Ui, app: &mut Studio, d: &Dynamics) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("기준음"));
            egui::ComboBox::from_id_salt("tonic")
                .width(55.)
                .selected_text(NAMES[self.tonic as usize])
                .show_ui(ui, |ui| {
                    for (i, key) in NAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.tonic, i as u8, *key);
                    }
                });
            ui.selectable_value(&mut self.minor, false, tr("장조"));
            ui.selectable_value(&mut self.minor, true, tr("단조"));
            ui.checkbox(&mut self.seventh, "7th");
            ui.label(tr("옥타브"));
            ui.add(Number::new(&mut self.octave).range(0..=6));
            ui.label(tr("음표 길이"));
            ui.add(
                Number::new(&mut self.length)
                    .range(0.0625..=64.)
                    .speed(0.25),
            );
        });
        ui.horizontal_wrapped(|ui| {
            for progression in [
                [0, 4, 5, 3],
                [5, 3, 0, 4],
                [1, 4, 0, 0],
                [0, 5, 3, 4],
                [0, 3, 4, 0],
            ] {
                let names = progression.map(|degree| self.label(degree));
                if ui.button(names.join(" · ")).clicked() {
                    self.degrees = progression.to_vec();
                }
            }
            if ui.button(tr("선율에 맞추기")).clicked() {
                self.fit(app);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for i in 0..self.degrees.len() {
                egui::ComboBox::from_id_salt(("degree", i))
                    .width(72.)
                    .selected_text(self.label(self.degrees[i]))
                    .show_ui(ui, |ui| {
                        for j in 0..7 {
                            let label = self.label(j);
                            ui.selectable_value(&mut self.degrees[i], j, label);
                        }
                    });
            }
            if ui
                .add_enabled(self.degrees.len() < 32, egui::Button::new("＋"))
                .clicked()
            {
                self.degrees.push(0);
            }
            if ui
                .add_enabled(self.degrees.len() > 1, egui::Button::new("−"))
                .clicked()
            {
                self.degrees.pop();
            }
        });
        if ui.button(tr("음표 추가")).clicked() {
            apply(
                app,
                "코드 진행",
                &BTreeSet::new(),
                self.notes(app.tr.beat, d),
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inversions_and_scales() {
        assert_eq!(chord([52, 55, 60, 72].into_iter()), "C/E");
        assert_eq!(chord([60, 64, 67, 71].into_iter()), "Cmaj7");
        let mut p = Progression::default();
        assert_eq!(p.notes(4., &Dynamics::default())[9].at, 16.);
        assert_eq!(p.label(5), "Am");
        p.minor = true;
        assert_eq!(p.keys(0), [48, 51, 55]);
        p.seventh = true;
        p.octave = 6;
        p.tonic = 11;
        assert!(p.keys(6).iter().all(|n| *n < 128));
    }
}
