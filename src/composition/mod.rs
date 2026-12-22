//! 작곡 도구는 일반 음표만 편집한다. 별도 재생 레인이나 AMM 데이터는 만들지 않는다.
mod arp;
mod harmony;
mod rhythm;

use crate::{
    app::Studio,
    formula_input::Number,
    i18n::tr,
    project::{Family, Note, note_name},
};
use amm_runtime::spatial::Easing;
use eframe::egui::{self, Ui};
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct Tools {
    pub open: bool,
    pub ghosts: bool,
    tab: usize,
    drums: rhythm::Drums,
    chords: harmony::Progression,
    arp: arp::Arp,
    dynamics: Dynamics,
}

struct Dynamics {
    from: f32,
    to: f32,
    curve: Easing,
}
impl Default for Dynamics {
    fn default() -> Self {
        Self {
            from: 0.8,
            to: 0.8,
            curve: Easing::Linear,
        }
    }
}

impl Dynamics {
    fn at(&self, i: usize, count: usize) -> f32 {
        if count <= 1 {
            return self.from;
        }
        if i + 1 >= count {
            return self.to;
        }
        let t = i as f32 / (count - 1) as f32;
        (self.from + (self.to - self.from) * self.curve.amount(t)).clamp(0.001, 1.)
    }
    fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("강도"));
            for (label, v) in [("시작", &mut self.from), ("끝", &mut self.to)] {
                ui.label(tr(label));
                ui.add(Number::new(v).range(0.001..=1.).speed(0.01));
            }
        });
        crate::command_ui::curve_picker(ui, &mut self.curve);
    }
}
fn note(at: f64, len: f64, key: u8, strength: f32) -> Note {
    Note {
        at,
        len,
        key,
        strength,
        patch: None,
        pitch_curve: None,
        articulation: None,
    }
}

/// 항상 제거 집합을 먼저 확정한다. 이전 선택 번호가 무관한 새 음표를 가리키지 않게 한다.
fn apply(app: &mut Studio, label: &'static str, remove: &BTreeSet<usize>, add: Vec<Note>) {
    if remove.is_empty() && add.is_empty() {
        return;
    }
    app.remember_channel_edit(label);
    app.clear_note_selection();
    let notes = &mut app.p.tracks[app.track].notes;
    if !remove.is_empty() {
        // 두 집합 모두 원래 인덱스 순서로 처리해 큰 선택도 한 번만 순회한다.
        let mut ids = remove.iter().copied().peekable();
        let mut index = 0;
        notes.retain(|_| {
            let keep = ids.next_if_eq(&index).is_none();
            index += 1;
            keep
        });
    }
    let first = notes.len();
    notes.extend(add);
    if first < notes.len() {
        app.selected_note = first;
        app.note_selection.extend(first..notes.len());
    }
}

pub(crate) fn show(app: &mut Studio, ctx: &egui::Context) {
    if !app.composition.open || app.layout_edit || app.mode != 2 || app.track >= app.p.tracks.len()
    {
        return;
    }
    let mut tools = std::mem::take(&mut app.composition);
    egui::Window::new(tr("작곡 도구"))
        .id("compose-window".into())
        .open(&mut tools.open)
        .default_size([650., 510.])
        .min_width(270.)
        .vscroll(true)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let old = app.track;
                let mut current = old;
                egui::ComboBox::from_id_salt("compose-channel")
                    .width(185.)
                    .selected_text(format!("{:02} · {}", old + 1, app.p.tracks[old].name))
                    .show_ui(ui, |ui| {
                        for (i, t) in app.p.tracks.iter().enumerate() {
                            ui.selectable_value(
                                &mut current,
                                i,
                                format!("{:02} · {}", i + 1, t.name),
                            );
                        }
                    });
                if current != old {
                    app.select_track(current);
                }
                ui.label(tr("시작 박"));
                ui.add_enabled(
                    app.idle(),
                    Number::new(&mut app.tr.beat).range(0.0..=1e6).speed(0.25),
                );
                ui.strong(harmony::analysis(app));
            });
            ui.horizontal_wrapped(|ui| {
                for (i, key) in ["드럼 스텝", "코드 진행", "아르페지오"].iter().enumerate()
                {
                    ui.selectable_value(&mut tools.tab, i, tr(key));
                }
            });
            ui.separator();
            ui.add_enabled_ui(app.idle(), |ui| {
                ui.push_id(tools.tab, |ui| {
                    tools.dynamics.ui(ui);
                    ui.separator();
                    match tools.tab {
                        0 => tools.drums.ui(ui, app, &tools.dynamics),
                        1 => tools.chords.ui(ui, app, &tools.dynamics),
                        _ => tools.arp.ui(ui, app, &tools.dynamics),
                    }
                });
            });
        });
    app.composition = tools;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_curve_reaches_both_velocities() {
        for curve in Easing::ALL {
            let d = Dynamics {
                from: 0.2,
                to: 0.92,
                curve,
            };
            assert_eq!(d.at(0, 8), d.from);
            assert_eq!(d.at(7, 8), d.to);
            for i in 1..7 {
                assert_eq!(
                    d.at(i, 8),
                    (d.from + (d.to - d.from) * curve.amount(i as f32 / 7.)).clamp(0.001, 1.)
                );
            }
        }
    }
}
