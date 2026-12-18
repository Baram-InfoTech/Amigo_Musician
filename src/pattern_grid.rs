//! 트래커와 패턴 표는 기존 음표의 시작 박을 투영한다. 셀을 그릴 때 음표를
//! 양자화하거나 자르지 않으므로 세밀한 타이밍, 길이, 겹침과 주법이 보존된다.
use crate::formula_input::Number;
use crate::{
    app::Studio,
    project::{Note, note_name},
    timeline::LaneIndex,
};
use eframe::egui::{self, Button, RichText, Ui};
use std::collections::BTreeSet;

#[derive(Default, Clone, Copy, PartialEq)]
pub enum View {
    #[default]
    Timeline,
    Steps,
    Patterns,
}
#[derive(Default)]
pub struct Grid {
    pub view: View,
    page: usize,
    bars: usize,
    last_step: f64,
    phrase: usize,
}

const ROWS: usize = 16;
fn row(beat: f64, step: f64) -> usize {
    ((beat / step) + 1e-9).floor() as usize
}
fn indices(index: &LaneIndex, notes: &[Note], r: usize, step: f64) -> BTreeSet<usize> {
    index
        .starts_in(notes, r..r + 1, |at| row(at, step))
        .iter()
        .copied()
        .collect()
}

impl Grid {
    pub fn time_step(&self, fallback: f64) -> f64 {
        if self.view == View::Patterns && self.last_step > 0. {
            self.last_step
        } else {
            fallback
        }
    }
    pub fn reveal(&mut self) {
        self.last_step = 0.;
    }
    pub fn origin(&self, beat: f64) -> f64 {
        if self.view != View::Timeline && self.last_step > 0. {
            (row(beat, self.last_step) as f64 * self.last_step).min(beat)
        } else {
            beat
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Cell {
    first: Option<usize>,
    count: usize,
}
fn cells(index: &LaneIndex, notes: &[Note], step: f64, base: usize) -> [Cell; ROWS] {
    let mut out = [Cell::default(); ROWS];
    // 같은 시작 박은 입력 순서를 유지하므로 첫 번째 번호가 항상 셀의 대표 음이다.
    for &i in index.starts_in(notes, base..base + ROWS, |at| row(at, step)) {
        let cell = &mut out[row(notes[i].at, step) - base];
        cell.first.get_or_insert(i);
        cell.count += 1;
    }
    out
}

pub fn show(app: &mut Studio, ui: &mut Ui, bar: f64, follow: bool) {
    let mut step = app.edit_step();
    let grid = &mut app.pattern_grid;
    let reveal = grid.last_step == 0.;
    let patterns = grid.view == View::Patterns;
    ui.horizontal_wrapped(|ui| {
        if patterns {
            grid.bars = grid.bars.max(1);
            ui.add(
                Number::new(&mut grid.bars)
                    .range(1..=16)
                    .suffix(" 마디 / 셀"),
            );
            step = bar * grid.bars as f64;
        } else {
            ui.label(format!("{step} 박 / 행"));
        }
        let page = row(app.tr.beat, step) / ROWS;
        if step != grid.last_step || follow && app.tr.playing {
            grid.page = page;
        }
        grid.last_step = step;
        if ui.add_enabled(grid.page > 0, Button::new("◀")).clicked() {
            grid.page -= 1;
        }
        if ui
            .button(format!("{}쪽", grid.page + 1))
            .on_hover_text("시작 박이 있는 쪽으로 이동")
            .clicked()
        {
            grid.page = page;
        }
        if ui.button("▶").clicked() {
            grid.page += 1;
        }
        use crate::app::shortcuts::midi::Action as Cmd;
        let hint = ui.weak("셀 선택 후 복사 · 잘라내기 · 붙여넣기");
        app.shortcuts.tell(
            &hint,
            &[Cmd::CopyBlocks, Cmd::CutBlocks, Cmd::PasteBlocks],
            0,
        );
    });
    let base = grid.page * ROWS;
    let bars = grid.bars;
    if patterns {
        phrase_bar(app, ui, step);
    }

    let h = ui
        .available_rect_before_wrap()
        .intersect(ui.clip_rect())
        .height()
        .max(100.);
    let current = row(app.tr.beat, step);
    let mut selected_rows = [false; ROWS];
    for &index in &app.note_selection {
        if let Some(note) = app.p.tracks[app.track].notes.get(index)
            && let Some(selected) = selected_rows.get_mut(row(note.at, step).wrapping_sub(base))
        {
            *selected = true;
        }
    }
    let index = app.timeline_data(bar);
    let data: Vec<_> = app
        .p
        .tracks
        .iter()
        .zip(&index.lanes)
        .map(|(t, lane)| cells(lane, &t.notes, step, base))
        .collect();
    // 현재 채널의 명령만 별도 열에 투영한다. 다중 대상 명령도 원래 레코드를 편집한다.
    let mut fx: [Vec<usize>; ROWS] = Default::default();
    if !patterns {
        for (i, c) in app.p.controls.iter().enumerate() {
            if let Some(v) = fx.get_mut(row(c.beat, step).wrapping_sub(base))
                && c.action.targets().is_some_and(|t| t.contains(&app.track))
            {
                v.push(i);
            }
        }
    }
    let mut selected = None;
    let style = crate::ui_theme::Palette::of(ui);
    egui::ScrollArea::both()
        .id_salt("pattern-table")
        .max_height(h)
        .show(ui, |ui| {
            egui::Grid::new("matrix")
                .spacing([3., 2.])
                .striped(true)
                .show(ui, |ui| {
                    ui.strong(if patterns { "마디" } else { "행 · 박" });
                    if !patterns {
                        ui.strong(format!("{:02} · 제어 / 효과", app.track + 1));
                    }
                    for (i, track) in app.p.tracks.iter().enumerate() {
                        if ui
                            .add_sized(
                                [123., 22.],
                                Button::selectable(
                                    i == app.track,
                                    format!("{:02} {}", i + 1, track.name),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&track.name)
                            .clicked()
                        {
                            selected = Some((i, current));
                        }
                    }
                    ui.end_row();
                    for local in 0..ROWS {
                        let r = base + local;
                        let beat = r as f64 * step;
                        let title = if patterns {
                            format!("{:03}", r * bars + 1)
                        } else {
                            format!("{r:03X}  {beat:.3}")
                        };
                        if ui
                            .add_sized(
                                [100., 22.],
                                Button::selectable(r == current, RichText::new(title).monospace()),
                            )
                            .clicked()
                        {
                            selected = Some((app.track, r));
                        }
                        if !patterns {
                            let ids = &fx[local];
                            let lines = ids
                                .iter()
                                .map(|&j| crate::command_ui::command_label(&app.p.controls[j]))
                                .collect::<Vec<_>>();
                            let title = lines.first().map_or_else(
                                || "···".into(),
                                |s| {
                                    if ids.len() > 1 {
                                        format!("({}) {}", ids.len(), s)
                                    } else {
                                        s.clone()
                                    }
                                },
                            );
                            let resp = ui.add_sized([168., 22.], Button::new(title).truncate());
                            if resp.clicked() {
                                if ids.is_empty() {
                                    app.tr.beat = beat;
                                } else if !app.tr.playing {
                                    app.command_editor = Some(
                                        crate::command_ui::CommandEditor::pick(ids.clone(), &app.p),
                                    );
                                }
                            }
                            if !app.tr.playing {
                                resp.context_menu(|ui| {
                                    app.timeline_command_menu(ui, Some(app.track), beat)
                                });
                            }
                            resp.on_hover_text(format!(
                                "{}우클릭으로 명령 추가",
                                lines.iter().map(|s| format!("{s}\n")).collect::<String>()
                            ));
                        }
                        for (i, track) in app.p.tracks.iter().enumerate() {
                            let cell = data[i][local];
                            let (text, color) = if let Some(index) = cell.first {
                                let n = &track.notes[index];
                                let txt = if patterns {
                                    let link = app.p.song_info.phrases.iter().position(|g| {
                                        g.slots
                                            .iter()
                                            .any(|s| s.track == i && s.contains(n, g.beats))
                                    });
                                    let tag =
                                        link.map_or(String::new(), |k| format!("↔{} ", k + 1));
                                    format!("{tag}{}  ·  {}음", note_name(n.key), cell.count)
                                } else {
                                    format!(
                                        "{} {:02X} {:02X}{}",
                                        note_name(n.key),
                                        n.patch.unwrap_or(track.patch) + 1,
                                        (n.strength * 127.).round() as u8,
                                        if cell.count > 1 {
                                            format!(" +{}", cell.count - 1)
                                        } else {
                                            String::new()
                                        }
                                    )
                                };
                                (txt, style.accent)
                            } else {
                                ("···".to_string(), style.muted)
                            };
                            let response = ui
                                .add_sized(
                                    [123., 22.],
                                    Button::selectable(
                                        i == app.track && (r == current || selected_rows[local]),
                                        RichText::new(text).monospace().color(color),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(format!(
                                    "{} · {beat:.4}박부터 {}개 음표",
                                    track.name, cell.count
                                ));
                            if reveal && i == app.track && r == current {
                                response.scroll_to_me(None);
                            }
                            if response.clicked() {
                                selected = Some((i, r));
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    if let Some((i, r)) = selected {
        app.select_track(i);
        if app.idle() && !app.layout_edit {
            app.tr.beat = r as f64 * step;
            app.note_selection = indices(&index.lanes[i], &app.p.tracks[i].notes, r, step);
            app.selected_note = app.note_selection.first().copied().unwrap_or(0);
        }
    }
}

fn phrase_bar(app: &mut Studio, ui: &mut Ui, step: f64) {
    use crate::project::phrases::{Slot, place};
    let slot = Slot {
        track: app.track,
        at: row(app.tr.beat, step) as f64 * step,
    };
    let mut selected = app
        .pattern_grid
        .phrase
        .min(app.p.song_info.phrases.len().saturating_sub(1));
    let mut place_mode = None;
    let mut unlink = false;
    let mut changed = false;
    ui.add_enabled_ui(app.idle() && !app.layout_edit, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("구절 등록")
                .on_hover_text("현재 셀의 음표를 등록합니다. 곡 제어는 원래 위치에 유지합니다.")
                .clicked()
            {
                place_mode = Some((None, true));
            }
            let list = &mut app.p.song_info.phrases;
            if list.is_empty() {
                return;
            }
            egui::ComboBox::from_id_salt("phrases")
                .width(125.)
                .truncate()
                .selected_text(format!("{} · {}", selected + 1, list[selected].name))
                .show_ui(ui, |ui| {
                    for (i, g) in list.iter().enumerate() {
                        ui.selectable_value(
                            &mut selected,
                            i,
                            format!("{} · {} ({}박)", i + 1, g.name, g.beats),
                        );
                    }
                });
            let g = &mut list[selected];
            changed = ui
                .add(
                    egui::TextEdit::singleline(&mut g.name)
                        .char_limit(80)
                        .desired_width(100.),
                )
                .changed();
            if ui
                .button("연결 배치")
                .on_hover_text("빈 구간에 배치합니다. 어느 구간에서 음표를 편집하든 함께 바뀝니다.")
                .clicked()
            {
                place_mode = Some((Some(selected), true));
            }
            if ui.button("사본 배치").clicked() {
                place_mode = Some((Some(selected), false));
            }
            unlink = ui
                .add_enabled(g.slots.contains(&slot), Button::new("연결 해제"))
                .on_hover_text("현재 위치의 음표는 남겨 둡니다.")
                .clicked();
        })
    });
    if unlink {
        let g = &mut app.p.song_info.phrases[selected];
        g.slots.retain(|s| *s != slot);
        if g.slots.is_empty() {
            app.p.song_info.phrases.remove(selected);
        }
        changed = true;
    }
    if let Some((which, link)) = place_mode {
        match place(&mut app.p, which, slot, step, link) {
            Ok(i) => {
                selected = i;
                changed = true;
            }
            Err(e) => app.status = crate::app::Status::Error(e.to_string()),
        }
    }
    if changed {
        app.history.mark("구절 배치", None);
        app.dirty = true;
    }
    app.pattern_grid.phrase = selected;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cells_keep_chords_boundaries_and_leading_rests() {
        let notes = [4.5, 0.25, 4., 3.9999, 4.].map(|at| Note {
            at,
            len: 1.,
            key: 60,
            strength: 0.7,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
        let index = LaneIndex::new(&notes);
        let cells = cells(&index, &notes, 4., 0);
        assert_eq!(cells[1].first, Some(2));
        assert_eq!(cells[1].count, 3);
        assert_eq!(indices(&index, &notes, 1, 4.), BTreeSet::from([0, 2, 4]));
        let grid = Grid {
            view: View::Patterns,
            last_step: 4.,
            ..Default::default()
        };
        assert_eq!(grid.origin(4.5), 4.);
        assert_eq!(grid.origin(0.25), 0.);
    }
}

#[cfg(test)]
mod link_tests {
    use crate::{
        edit_history::History,
        project::{Note, Project, phrases::*},
    };
    #[test]
    fn edits_from_any_slot_preserve_tail_and_survive_history_and_save() {
        let mut p = Project::studio();
        p.tracks[0].notes.push(Note {
            at: 0.5,
            len: 5.,
            strength: 0.8,
            key: 60,
            patch: None,
            pitch_curve: None,
            articulation: None,
        });
        let pos = |track, at| Slot { track, at };
        place(&mut p, None, pos(0, 0.), 4., true).unwrap();
        place(&mut p, Some(0), pos(1, 8.), 4., true).unwrap();
        place(&mut p, Some(0), pos(0, 12.), 4., false).unwrap();
        assert!(place(&mut p, Some(0), pos(0, 3.), 4., true).is_err());
        let mut history = History::new(&p);
        p.tracks[1].notes[0].key = 67;
        history.mark("구절", Some(1));
        assert_eq!(history.sync_phrases(&mut p), (true, false));
        history.finish(&p);
        assert_eq!(p.tracks[1].notes[0].at, 8.5);
        assert_eq!(
            p.tracks[0].notes.iter().find(|n| n.at == 12.5).unwrap().key,
            60
        );
        assert_eq!(
            p.tracks[0].notes.iter().find(|n| n.at == 0.5).unwrap().key,
            67
        );
        assert_eq!(history.restore(0).unwrap().tracks[1].notes[0].key, 60);
        assert_eq!(history.restore(1).unwrap().tracks, p.tracks);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("phrase.amm");
        p.save(&path).unwrap();
        let mut q = Project::open(&path).unwrap();
        assert_eq!(q.song_info.phrases, p.song_info.phrases);
        q.remove_track(0);
        assert_eq!(q.song_info.phrases[0].slots, vec![pos(0, 8.)]);
        assert_eq!(q.tracks[0].notes[0].len, 5.);
    }
}
