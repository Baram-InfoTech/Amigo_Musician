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
    first_row: usize,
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
    fn follow_row(&mut self, current: usize, step: f64, playing: bool) {
        // 재생 중에는 화면 위쪽에 직전 5행을 남긴다. 일시 정지해도 보고 있던 행을 유지한다.
        if playing && self.view == View::Steps {
            self.first_row = current.saturating_sub(ROWS / 3);
        } else if playing || self.last_step != step {
            self.first_row = current / ROWS * ROWS;
        }
        self.last_step = step;
    }

    pub fn reset_song(&mut self) {
        *self = Self {
            view: self.view,
            ..Default::default()
        };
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
    keys: [u8; 4],
}
fn cells(index: &LaneIndex, notes: &[Note], step: f64, base: usize) -> [Cell; ROWS] {
    let mut out = [Cell::default(); ROWS];
    // 같은 시작 박은 입력 순서를 유지하므로 첫 번째 번호가 항상 셀의 대표 음이다.
    for &i in index.starts_in(notes, base..base + ROWS, |at| row(at, step)) {
        let cell = &mut out[row(notes[i].at, step) - base];
        cell.first.get_or_insert(i);
        if let Some(key) = cell.keys.get_mut(cell.count) {
            *key = notes[i].key;
        }
        cell.count += 1;
    }
    out
}

impl Cell {
    // 짧은 칸에도 악기 번호와 세기를 남긴다. 생략된 동시음도 선택에는 모두 포함된다.
    fn chord(&self, limit: usize) -> String {
        let shown = limit.min(self.keys.len()).min(self.count);
        let mut name = self.keys[..shown]
            .iter()
            .map(|&k| note_name(k))
            .collect::<Vec<_>>()
            .join(" ");
        if self.count > shown {
            name.push_str(&format!("+{}", self.count - shown));
        }
        name
    }
}

fn tile(
    ui: &mut Ui,
    width: f32,
    height: f32,
    label: RichText,
    fill: egui::Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if resp.hovered() {
            fill.lerp_to_gamma(ui.visuals().widgets.hovered.bg_fill, 0.56)
        } else {
            fill
        };
        ui.painter().rect_filled(rect, 0., bg);
        let text = egui::WidgetText::from(label).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            width - 4.,
            egui::TextStyle::Body,
        );
        ui.painter().galley(
            rect.center() - text.size() * 0.5,
            text,
            ui.visuals().text_color(),
        );
    }
    resp
}

pub fn show(app: &mut Studio, ui: &mut Ui, bar: f64, follow: bool) {
    let live = app.mode == 1;
    let mut step = if live {
        app.rhythm.step().unwrap_or(0.25)
    } else {
        app.edit_step()
    };
    let grid = if live {
        &mut app.live_grid
    } else {
        &mut app.pattern_grid
    };
    let reveal = grid.last_step == 0.;
    let patterns = grid.view == View::Patterns;
    ui.horizontal_wrapped(|ui| {
        if patterns {
            grid.bars = grid.bars.max(1);
            ui.add(
                Number::new(&mut grid.bars)
                    .range(1..=16)
                    .suffix(crate::i18n::tr(" 마디 / 셀")),
            );
            step = bar * grid.bars as f64;
        } else {
            ui.label(format!("{step} {}", crate::i18n::tr("박")));
        }
        let current = row(app.tr.beat, step);
        let following = follow && app.tr.playing;
        grid.follow_row(current, step, following);
        if ui
            .add_enabled(!following && grid.first_row > 0, Button::new("◀"))
            .clicked()
        {
            grid.first_row = grid.first_row.saturating_sub(ROWS);
        }
        let start = grid.first_row;
        let end = start + ROWS - 1;
        let range = if patterns {
            format!("{}–{}", start * grid.bars + 1, (end + 1) * grid.bars)
        } else {
            format!("{start:03X}–{end:03X}")
        };
        if ui
            .add_enabled(!following, Button::new(RichText::new(range).monospace()))
            .on_hover_text(crate::i18n::tr("시작 박이 있는 쪽으로 이동"))
            .clicked()
        {
            grid.first_row = current / ROWS * ROWS;
        }
        if ui.add_enabled(!following, Button::new("▶")).clicked() {
            grid.first_row += ROWS;
        }
        if live {
            ui.weak(crate::i18n::tr("음계 · 악기 번호 · 강도(16진수)"));
            return;
        }
        use crate::app::shortcuts::midi::Action as Cmd;
        let hint = ui.weak(crate::i18n::paragraph(
            ui,
            "셀 선택 후 복사 · 잘라내기 · 붙여넣기",
        ));
        app.shortcuts.tell(
            &hint,
            &[Cmd::CopyBlocks, Cmd::CutBlocks, Cmd::PasteBlocks],
            0,
        );
    });
    let base = grid.first_row;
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
    // 녹음 중인 채널만 임시 음표를 재구성한다. 나머지는 기존 검색 인덱스를 공유한다.
    let previews: Vec<_> = app
        .p
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            app.tr
                .recording_preview(i, &t.notes, base as f64 * step, (base + ROWS) as f64 * step)
        })
        .collect();
    let data: Vec<_> = app
        .p
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| match &previews[i] {
            Some(notes) => cells(&LaneIndex::new(notes), notes, step, base),
            None => cells(&index.lanes[i], &t.notes, step, base),
        })
        .collect();
    let effects = !patterns && !live;
    // 현재 채널의 명령만 별도 열에 투영한다. 다중 대상 명령도 원래 레코드를 편집한다.
    let mut fx: [Vec<usize>; ROWS] = Default::default();
    if effects {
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
    let dark = ui.visuals().dark_mode;
    let canvas = style.canvas(dark);
    let height = ((h - 39.) / ROWS as f32).clamp(21., 35.);
    let count = app.p.tracks.len();
    let gutter = if patterns { 74. } else { 57. };
    let extra = if effects { 169. } else { 0. };
    let normal = ((ui.available_width() - gutter - extra - 90.) / count as f32 - 1.).max(94.);
    let focus = app.track;
    let width = |i: usize| if i == focus { normal + 74. } else { normal };
    let solo = app.p.tracks.iter().any(|t| t.solo);
    let mut header = None;
    egui::ScrollArea::both()
        .id_salt(("pattern-table", patterns))
        .max_height(h)
        .show(ui, |ui| {
            egui::Grid::new("matrix")
                .spacing([1., 0.])
                .min_row_height(0.)
                .striped(false)
                .show(ui, |ui| {
                    tile(
                        ui,
                        gutter,
                        30.,
                        RichText::new(if patterns {
                            crate::i18n::tr("마디")
                        } else {
                            "HEX"
                        })
                        .small()
                        .strong(),
                        style.control,
                    );
                    if effects {
                        tile(
                            ui,
                            168.,
                            30.,
                            RichText::new(format!(
                                "{:02} · {}",
                                app.track + 1,
                                crate::i18n::tr("곡 제어")
                            ))
                            .strong(),
                            style.control,
                        );
                    }
                    for (i, track) in app.p.tracks.iter().enumerate() {
                        let color = if i == app.track {
                            style.selected
                        } else {
                            style.control
                        };
                        let title = RichText::new(format!("{:02}  {}", i + 1, track.name))
                            .size(13.)
                            .strong();
                        let heading = tile(ui, width(i), 30., title, color);
                        if ui.is_rect_visible(heading.rect) {
                            let ink = if i == app.track {
                                crate::ui_theme::AMBER
                            } else {
                                crate::ui_theme::lane_color(i, dark)
                            };
                            ui.painter().hline(
                                heading.rect.x_range(),
                                heading.rect.top() + 1.,
                                (2., ink),
                            );
                        }
                        if heading.on_hover_text(&track.name).clicked() {
                            header = Some(i);
                        }
                    }
                    ui.end_row();
                    for local in 0..ROWS {
                        let r = base + local;
                        let beat = r as f64 * step;
                        let downbeat = (beat / bar - (beat / bar).round()).abs() < 1e-6;
                        let bg = if r == current {
                            style.selected
                        } else if downbeat {
                            style.control
                        } else if beat.fract() < 1e-6 {
                            style.background
                        } else {
                            canvas
                        };
                        let title = if patterns {
                            format!("{:03}", r * bars + 1)
                        } else {
                            format!("{r:03X}")
                        };
                        let (ink, fill) = if r == current {
                            (crate::ui_theme::PLUM, crate::ui_theme::AMBER)
                        } else {
                            (style.muted, bg)
                        };
                        if tile(
                            ui,
                            gutter,
                            height,
                            RichText::new(title).monospace().color(ink),
                            fill,
                        )
                        .on_hover_text(format!("{beat:.3} {}", crate::i18n::tr("박")))
                        .clicked()
                        {
                            selected = Some((app.track, r));
                        }
                        if effects {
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
                            let resp = tile(
                                ui,
                                168.,
                                height,
                                RichText::new(title).size(12.).color(style.muted),
                                bg,
                            );
                            if resp.clicked() && app.idle() && !app.layout_edit {
                                if ids.is_empty() {
                                    app.tr.beat = beat;
                                } else {
                                    app.command_editor = Some(
                                        crate::command_ui::CommandEditor::pick(ids.clone(), &app.p),
                                    );
                                }
                            }
                            if app.idle() && !app.layout_edit {
                                resp.context_menu(|ui| {
                                    app.timeline_command_menu(ui, Some(app.track), beat)
                                });
                            }
                            resp.on_hover_text(format!(
                                "{}{}",
                                lines.iter().map(|s| format!("{s}\n")).collect::<String>(),
                                crate::i18n::tr("곡 제어")
                            ));
                        }
                        for (i, track) in app.p.tracks.iter().enumerate() {
                            let cell = data[i][local];
                            let (text, color) = if let Some(index) = cell.first {
                                let n = &previews[i].as_deref().unwrap_or(&track.notes)[index];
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
                                        "{:<4} {:02X} {:02X}",
                                        cell.chord(if i == app.track { 4 } else { 1 }),
                                        if track.use_channel_patch {
                                            track.patch
                                        } else {
                                            n.patch.unwrap_or(track.patch)
                                        } + 1,
                                        (n.strength * 127.).round() as u8
                                    )
                                };
                                let ink = if app.p.mute_all_channels
                                    || track.mute
                                    || (solo && !track.solo)
                                {
                                    style.muted
                                } else if i == app.track {
                                    style.accent
                                } else {
                                    crate::ui_theme::lane_color(i, dark)
                                        .lerp_to_gamma(style.text, if dark { 0. } else { 0.38 })
                                };
                                (txt, ink)
                            } else {
                                (
                                    if patterns {
                                        "···"
                                    } else {
                                        "···  ·· ··"
                                    }
                                    .into(),
                                    style.muted.lerp_to_gamma(bg, 0.48),
                                )
                            };
                            let fill = if i != app.track {
                                bg
                            } else if selected_rows[local] || r == current {
                                style.selected.lerp_to_gamma(
                                    crate::ui_theme::AMBER,
                                    if dark { 0.14 } else { 0.4 },
                                )
                            } else {
                                bg.lerp_to_gamma(style.selected, 0.36)
                            };
                            let response = tile(
                                ui,
                                width(i),
                                height,
                                RichText::new(text).monospace().size(12.).color(color),
                                fill,
                            )
                            .on_hover_text(format!(
                                "{} · {beat:.4} {} · {} × {}",
                                track.name,
                                crate::i18n::tr("박"),
                                crate::i18n::tr("음표"),
                                cell.count
                            ));
                            if i == app.track
                                && r == current
                                && (reveal
                                    || (follow
                                        && app.tr.playing
                                        && !ui.clip_rect().contains_rect(response.rect)))
                            {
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
    if app.tr.record || app.layout_edit {
        return;
    }
    if let Some(i) = header {
        app.select_track(i);
    }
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
                .button(crate::i18n::tr("구절 등록"))
                .on_hover_text(crate::i18n::tr(
                    "현재 셀의 음표를 등록합니다. 곡 제어는 원래 위치에 유지합니다.",
                ))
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
                .button(crate::i18n::tr("연결 배치"))
                .on_hover_text(crate::i18n::tr(
                    "빈 구간에 배치합니다. 어느 구간에서 음표를 편집하든 함께 바뀝니다.",
                ))
                .clicked()
            {
                place_mode = Some((Some(selected), true));
            }
            if ui.button(crate::i18n::tr("사본 배치")).clicked() {
                place_mode = Some((Some(selected), false));
            }
            unlink = ui
                .add_enabled(
                    g.slots.contains(&slot),
                    Button::new(crate::i18n::tr("연결 해제")),
                )
                .on_hover_text(crate::i18n::tr("현재 위치의 음표는 남겨 둡니다."))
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
    fn tracker_keeps_playback_context_and_resets_only_song_state() {
        let mut grid = Grid {
            view: View::Steps,
            ..Default::default()
        };
        grid.follow_row(3, 0.25, true);
        assert_eq!(grid.first_row, 0);
        grid.follow_row(32, 0.25, true);
        assert_eq!(grid.first_row, 27);
        grid.follow_row(33, 0.25, false);
        assert_eq!(grid.first_row, 27);
        grid.reset_song();
        assert!(grid.view == View::Steps);
        assert_eq!(grid.first_row, 0);
        grid.follow_row(32, 0.25, false);
        assert_eq!(grid.first_row, 32);
    }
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
        assert_eq!(cells[1].chord(4), "C4 C4 C4");
        assert_eq!(cells[1].chord(1), "C4+2");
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
