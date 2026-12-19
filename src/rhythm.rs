//! 메트로놈의 클릭 간격과 녹음 격자를 같은 박자 설정에서 계산한다.
use crate::{
    app::Studio,
    audio::Sound,
    project::{Action, Project},
};
use amm_runtime::metronome::Meter;
use eframe::egui::{ComboBox, Ui};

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

    pub fn rhythm_bar(&mut self, ui: &mut Ui) {
        self.click_switch(ui);
        ui.add_enabled_ui(!self.tr.record || self.tr.waiting_for_note, |ui| {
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
                    .on_hover_text(
                        crate::i18n::tr("6/8은 점4분음표 두 박, 다른 박자표는 4분음표 한 개마다 클릭합니다."),
                    );
                if self.rhythm.meter != previous && self.rhythm.audible {
                    self.configure_click();
                }
                ui.separator();
                let snap=ui.checkbox(&mut self.rhythm.snap, crate::i18n::tr("녹음 스냅"));
                self.shortcuts.tell(&snap,&[crate::app::shortcuts::midi::Action::Snap],0);
                snap
                    .on_hover_text(
                        crate::i18n::tr("클릭한 시작 박은 곡의 격자에 맞춥니다. 녹음한 음표의 시작과 끝은 첫 음을 기준으로 맞춥니다."),
                    );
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
                        }).response.on_hover_text(crate::i18n::tr("클릭 한 박의 분할"));
                });
                self.tr.set_recording_step(self.rhythm.step());
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Control;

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
