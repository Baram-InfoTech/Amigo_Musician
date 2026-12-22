//! 메트로놈의 클릭 간격과 녹음 격자를 같은 박자 설정에서 계산한다.
use crate::{
    app::Studio,
    audio::Sound,
    project::{Action, Project},
};
use amm_runtime::metronome::Meter;
use eframe::egui::{self, ComboBox, Ui};

pub struct Rhythm {
    pub meter: Meter,
    pub audible: bool,
    pub(crate) snap: bool,
    divisions: u8,
    pub idle_tempo_at: Option<(f64, f64)>,
}

impl Default for Rhythm {
    fn default() -> Self {
        Self {
            meter: Meter::FourFour,
            audible: false,
            snap: true,
            divisions: 4,
            idle_tempo_at: None,
        }
    }
}

impl Rhythm {
    // 마디 이동, 미디 조그, 타임라인 인덱스가 같은 박자표를 사용한다.
    pub(crate) fn bar_beats(&self) -> f64 {
        self.meter.pulse_beats() * f64::from(self.meter.pulses_per_bar())
    }

    pub fn step(&self) -> Option<f64> {
        self.snap
            .then(|| self.meter.pulse_beats() / f64::from(self.divisions))
    }
}

// 패널이 세로로 길면 위에서 아래로 센다. 작은 패널에서는 간격도 비례해서 줄인다.
fn beat_cell(rect: egui::Rect, count: u8, beat: u8) -> egui::Rect {
    let vertical = rect.height() > rect.width() * 1.25;
    let mut size = rect.size();
    let axis = usize::from(vertical);
    size[axis] /= f32::from(count);
    let mut origin = rect.min;
    origin[axis] += f32::from(beat - 1) * size[axis];
    egui::Rect::from_min_size(origin, size).shrink((size.min_elem() * 0.04).min(6.))
}

fn tempo_at(project: &Project, beat: f64, rate: u32) -> f64 {
    // 매니페스트의 명령 배열은 시간순이 아닐 수 있다. 같은 박에서는 마지막 템포가 유효하다.
    let mut most_recent = 0.;
    let mut bpm = project.bpm;
    for (at, action) in project.control_events() {
        if at <= beat
            && at >= most_recent
            && let Action::Tempo(tempo) = action
        {
            most_recent = at;
            bpm = *tempo;
        }
    }
    project.playback_tempo(bpm, rate)
}

impl Studio {
    pub fn refresh_idle_tempo(&mut self) {
        if !self.rhythm.audible || (self.tr.playing && !self.tr.waiting_for_note) {
            return;
        }
        let at = (self.tr.beat, self.p.bpm);
        if self.rhythm.idle_tempo_at != Some(at) {
            let _ = self
                .audio
                .tx
                .send(Sound::Tempo(tempo_at(&self.p, at.0, self.audio.rate)));
            self.rhythm.idle_tempo_at = Some(at);
        }
    }

    pub fn configure_click(&mut self) {
        self.rhythm.idle_tempo_at = None;
        self.refresh_idle_tempo();
        let beat = if !self.tr.playing || self.tr.waiting_for_note {
            0.
        } else if self.tr.record {
            self.tr.beat - self.tr.recording_origin()
        } else {
            self.tr.beat
        };
        let _ = self.audio.tx.send(Sound::Metronome(
            self.rhythm.audible.then_some(self.rhythm.meter),
            beat,
        ));
    }

    pub fn click_switch(&mut self, ui: &mut Ui) {
        let click = ui.checkbox(&mut self.rhythm.audible, crate::i18n::tr("메트로놈"));
        self.shortcuts
            .tell(&click, &[crate::app::shortcuts::midi::Action::Click], 0);
        if click
            .on_hover_text(crate::i18n::tr("정지·녹음 대기 중에도 박자를 들려줍니다."))
            .changed()
        {
            self.configure_click();
        }
    }

    fn visible_pulse(&self) -> (u8, f32) {
        // 꺼진 직후 출력 큐에 남은 클릭도 표시하지 않는다. 막대와 주변 버튼의 위치는 유지한다.
        if self.rhythm.audible {
            self.audio.engine.pulse()
        } else {
            (0, 0.)
        }
    }

    fn beat_indicator(&self, ui: &mut Ui) {
        let (beat, left) = self.visible_pulse();
        let count = self.rhythm.meter.pulses_per_bar();
        let palette = crate::ui_theme::Palette::of(ui);
        let (rect, response) =
            ui.allocate_exact_size(eframe::egui::vec2(52., 18.), eframe::egui::Sense::hover());
        let stride = rect.width() / f32::from(count);
        for i in 1..=count {
            let active = i == beat;
            let height = if active {
                9. + 8. * left * left
            } else if i == 1 {
                8.
            } else {
                4.
            };
            let bar = eframe::egui::Rect::from_center_size(
                eframe::egui::pos2(rect.left() + (f32::from(i) - 0.5) * stride, rect.center().y),
                eframe::egui::vec2(stride - 3., height),
            );
            ui.painter().rect_filled(
                bar,
                2.,
                if active {
                    palette.accent
                } else {
                    palette.muted
                },
            );
        }
        let label = crate::i18n::tr("메트로놈");
        if beat == 0 {
            response.on_hover_text(format!("{label} · {}", self.rhythm.meter.label()));
        } else {
            response.on_hover_text(format!("{label} · {beat} / {count}"));
        }
    }

    fn meter_selector(&mut self, ui: &mut Ui) {
        let previous = self.rhythm.meter;
        ComboBox::from_id_salt("meter")
            .width(64.)
            .selected_text(previous.label())
            .show_ui(ui, |ui| {
                for meter in Meter::ALL {
                    ui.selectable_value(&mut self.rhythm.meter, meter, meter.label());
                }
            })
            .response
            .on_hover_text(crate::i18n::tr(
                "6/8은 점4분음표 두 박, 다른 박자표는 4분음표 한 개마다 클릭합니다.",
            ));
        if self.rhythm.meter != previous && self.rhythm.audible {
            self.configure_click();
        }
    }

    pub fn metronome_panel(&mut self, ui: &mut Ui) {
        let size = ui.available_size();
        // 숫자가 우선이다. 좁은 곳에서는 조작부만 숨기고 상단과 오디오 메뉴를 그대로 쓴다.
        let label = egui::WidgetText::from(crate::i18n::tr("메트로놈"));
        let label_width = label
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Button,
            )
            .size()
            .x;
        if size.y >= 90. && size.x >= label_width + 124. {
            ui.horizontal(|ui| {
                self.click_switch(ui);
                ui.add_enabled_ui(!self.tr.record || self.tr.waiting_for_note, |ui| {
                    self.meter_selector(ui)
                });
            });
        }
        let rect = ui.available_rect_before_wrap();
        if !rect.is_positive() || !rect.is_finite() {
            return;
        }
        ui.allocate_rect(rect, egui::Sense::hover());
        let (beat, left) = self.visible_pulse();
        let count = self.rhythm.meter.pulses_per_bar();
        let colors = crate::ui_theme::Palette::of(ui);
        let painter = ui.painter_at(rect);
        for i in 1..=count {
            let cell = beat_cell(rect, count, i);
            let active = i == beat;
            let fg = if active {
                colors.background
            } else if i == 1 {
                colors.text
            } else {
                colors.muted
            };
            let bg = if active {
                colors.accent
            } else {
                colors.control
            };
            let unit = cell.width().min(cell.height());
            painter.rect_filled(cell, (unit * 0.12).min(14.), bg);
            if unit >= 12. {
                painter.text(
                    cell.center(),
                    egui::Align2::CENTER_CENTER,
                    i.to_string(),
                    egui::FontId::monospace((unit * 0.60).min(192.)),
                    fg,
                );
            }
            // 첫 박의 표시선은 정지 상태에서도 남기고 재생 중인 박은 남은 시간만큼 채운다.
            if unit >= 24. && (active || i == 1) {
                let width = if active { left } else { 0.24 };
                let center = egui::pos2(cell.center().x, cell.bottom() - unit * 0.11);
                let line = egui::Rect::from_center_size(
                    center,
                    egui::vec2(cell.width() * 0.72 * width, (unit * 0.035).clamp(2., 7.)),
                );
                painter.rect_filled(line, 4., fg);
            }
        }
    }

    pub fn rhythm_bar(&mut self, ui: &mut Ui) {
        self.click_switch(ui);
        self.beat_indicator(ui);
        // 상단 줄의 마지막 영역이다. 중첩 레이아웃 대신 각 컨트롤을 남은 폭에 맞게 줄바꿈한다.
        if self.tr.record && !self.tr.waiting_for_note {
            ui.disable();
        }
        if ui.available_rect_before_wrap().width() < 76. {
            ui.end_row();
        }
        self.meter_selector(ui);
        ui.separator();
        let snap = ui.checkbox(&mut self.rhythm.snap, crate::i18n::tr("녹음 스냅"));
        self.shortcuts
            .tell(&snap, &[crate::app::shortcuts::midi::Action::Snap], 0);
        snap.on_hover_text(crate::i18n::tr(
            "클릭한 시작 박은 곡의 격자에 맞춥니다. 녹음한 음표의 시작과 끝은 첫 음을 기준으로 맞춥니다.",
        ));
        if ui.available_rect_before_wrap().width() < 76. {
            ui.end_row();
        }
        ui.add_enabled_ui(self.rhythm.snap, |ui| {
            ComboBox::from_id_salt("divisions")
                .width(68.)
                .selected_text(format!("1/{}", self.rhythm.divisions))
                .show_ui(ui, |ui| {
                    for parts in [1, 2, 3, 4, 6, 8] {
                        ui.selectable_value(
                            &mut self.rhythm.divisions,
                            parts,
                            format!("1/{parts}"),
                        );
                    }
                })
                .response
                .on_hover_text(crate::i18n::tr("클릭 한 박의 분할"));
        });
        self.tr.set_recording_step(self.rhythm.step());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Control;

    #[test]
    fn beat_cells_fit_short_and_tall_panels() {
        for meter in Meter::ALL {
            let count = meter.pulses_per_bar();
            for size in [
                egui::vec2(610., 60.),
                egui::vec2(80., 400.),
                egui::vec2(36., 20.),
            ] {
                let rect = egui::Rect::from_min_size(egui::pos2(10., 25.), size);
                for i in 1..=count {
                    let cell = beat_cell(rect, count, i);
                    assert!(cell.is_positive() && rect.contains_rect(cell));
                    if i > 1 {
                        let prev = beat_cell(rect, count, i - 1);
                        if size.x > size.y {
                            assert!(prev.right() < cell.left());
                        } else {
                            assert!(prev.bottom() < cell.top());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn recording_defaults_and_compound_subdivisions() {
        let mut rhythm = Rhythm::default();
        assert!(!rhythm.audible);
        assert_eq!(rhythm.step(), Some(0.25));
        rhythm.meter = Meter::SixEight;
        assert_eq!(rhythm.step(), Some(0.375));
        rhythm.divisions = 3;
        assert_eq!(rhythm.step(), Some(0.5));
        rhythm.snap = false;
        assert_eq!(rhythm.step(), None);
    }

    #[test]
    fn idle_click_uses_the_last_applicable_tempo_at_the_cursor() {
        let mut p = Project::empty();
        p.song_info.initial_controls = vec![Action::Tempo(80.)];
        p.controls = vec![
            Control {
                beat: 5.,
                action: Action::Tempo(127.),
            },
            Control {
                beat: 2.,
                action: Action::Tempo(92.),
            },
            Control {
                beat: 2.,
                action: Action::Tempo(98.),
            },
        ];
        assert_eq!(tempo_at(&p, 0., 48000), 80.);
        assert_eq!(tempo_at(&p, 2., 48000), 98.);
        assert_eq!(tempo_at(&p, 8., 48000), 127.);
    }
}
