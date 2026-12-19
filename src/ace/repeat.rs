//! The comparison owns one interval in seconds across all its recordings and stems.
use crate::project::{Patch, Sample};
use amm_runtime::mixer::NoteOn;
use eframe::egui::{self, Ui};

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) struct Repeat {
    pub enabled: bool,
    pub start: f32,
    pub end: f32,
}

impl Repeat {
    pub fn full(length: f32) -> Self {
        Self {
            end: length,
            ..Default::default()
        }
    }

    fn selection(a: f32, b: f32, length: f32) -> Self {
        let min = length.min(0.1);
        let start = a.min(b).clamp(0., length - min);
        Self {
            enabled: true,
            start,
            end: a.max(b).max(start + min).min(length),
        }
    }

    pub fn seek_range(self, length: f32) -> std::ops::RangeInclusive<f32> {
        if self.enabled {
            self.start..=self.end
        } else {
            0.0..=length
        }
    }

    pub fn position(self, seconds: f32) -> f32 {
        if self.enabled && !(self.start..self.end).contains(&seconds) {
            self.start
        } else {
            seconds
        }
    }

    pub fn preview(
        self,
        patch: &Patch,
        sample: &Sample,
        index: usize,
        id: u64,
        seconds: f32,
    ) -> NoteOn {
        let frame = |t: f32| (t * sample.rate as f32).round() as usize;
        let end = if self.enabled {
            frame(self.end).clamp(1, sample.frames())
        } else {
            sample.frames()
        };
        let cursor = frame(self.position(seconds)).min(end - 1);
        let mut note =
            crate::wave_tools::preview(patch, sample, index, id, cursor..end, self.enabled);
        if self.enabled {
            // A switch starts partway through the first pass. Subsequent passes
            // must still return to the original selection, not the switch point.
            note.patch.points[1] = frame(self.start).min(cursor);
        }
        note
    }

    pub fn controls(
        &mut self,
        ui: &mut Ui,
        length: f32,
        position: f32,
        edit: Option<&mut bool>,
    ) -> bool {
        if length <= 0. {
            return false;
        }
        let old = *self;
        if self.end > length {
            self.end = length;
            self.start = self.start.min((length - 0.1).max(0.));
        }
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
            egui::Sense::drag(),
        );
        let response = response.on_hover_cursor(egui::CursorIcon::Crosshair);
        let time = |x| egui::remap_clamp(x, rect.x_range(), 0.0..=length);
        let x = |t| egui::remap_clamp(t, 0.0..=length, rect.x_range());
        // Preview the drag visually, then change the audio just once on release.
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            ui.data_mut(|d| d.insert_temp(response.id, time(p.x)));
        }
        let mut shown = *self;
        if (response.dragged() || response.drag_stopped())
            && let Some(a) = ui.data(|d| d.get_temp::<f32>(response.id))
            && let Some(b) = response
                .interact_pointer_pos()
                .or_else(|| ui.input(|i| i.pointer.latest_pos()))
        {
            shown = Self::selection(a, time(b.x), length);
            if response.drag_stopped() {
                *self = shown;
            }
        }
        let painter = ui.painter();
        painter.rect_filled(rect, 4., ui.visuals().extreme_bg_color);
        if shown.enabled {
            let mut band = rect;
            band.min.x = x(shown.start);
            band.max.x = x(shown.end);
            painter.rect_filled(band, 3., ui.visuals().selection.bg_fill);
        }
        painter.vline(
            x(position),
            rect.y_range(),
            (2., ui.visuals().strong_text_color()),
        );
        let label = if response.dragged() {
            format!("{:.2} – {:.2}초", shown.start, shown.end)
        } else {
            "드래그로 반복 구간 선택".into()
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().text_color(),
        );

        let gap = length.min(0.1);
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.enabled, crate::i18n::tr("구간 반복"));
            ui.label(crate::i18n::tr("시작"));
            let start = ui.add(
                egui::DragValue::new(&mut self.start)
                    .speed(0.05)
                    .range(0.0..=(self.end - gap).max(0.))
                    .fixed_decimals(2)
                    .suffix(crate::i18n::tr("초")),
            );
            ui.label(crate::i18n::tr("끝"));
            let end = ui.add(
                egui::DragValue::new(&mut self.end)
                    .speed(0.05)
                    .range((self.start + gap).min(length)..=length)
                    .fixed_decimals(2)
                    .suffix(crate::i18n::tr("초")),
            );
            if start.changed() || end.changed() {
                self.enabled = true;
            }
            if ui.button(crate::i18n::tr("전체 구간")).clicked() {
                *self = Self {
                    enabled: self.enabled,
                    ..Self::full(length)
                };
            }
            if let Some(edit) = edit {
                if !self.enabled {
                    *edit = false;
                }
                if ui
                    .checkbox(edit, "이 구간만 편집")
                    .on_hover_text(crate::i18n::tr(
                        "켜면 이 구간의 모델을, 끄면 파트 기본값을 바꿉니다.",
                    ))
                    .changed()
                    && *edit
                {
                    self.enabled = true;
                }
            }
        });
        *self != old
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Family, Pcm, PcmFormat, Project};
    use amm_runtime::mixer::{Mixer, Sound};
    use std::sync::Arc;

    #[test]
    fn reverse_drag_and_seek_keep_the_same_half_open_interval() {
        let mut range = Repeat::selection(25., 13., 62.);
        assert_eq!(range.seek_range(62.), 13.0..=25.0);
        assert_eq!(range.position(0.), 13.);
        assert_eq!(range.position(20.), 20.);
        assert_eq!(range.position(25.), 13.);
        range.enabled = false;
        assert_eq!(range.seek_range(62.), 0.0..=62.0);
        assert_eq!(range.position(30.), 30.);
        let short = Repeat::selection(3., 3., 3.);
        assert_eq!((short.start, short.end), (2.9, 3.));
        let clip = Repeat::selection(0., 0., 0.04);
        assert_eq!((clip.start, clip.end), (0., 0.04));
    }

    #[test]
    fn alternating_audio_switches_at_the_exact_frame_and_resumes_on_the_current_model() {
        use super::super::{Alternation, Model, Target};
        let [flash, lego] = [0.1, -0.1].map(|value| Sample {
            rate: 24000,
            channels: 1,
            format: PcmFormat::F32,
            source: String::new(),
            pcm: Arc::new(Pcm::from_values(vec![value; 24000])),
        });
        let mut project = Project::empty();
        let i = project.add_sample("ACE", flash.clone(), 60, Family::Keys);
        let mut alt = Alternation::new(Target::Part(0));
        let range = Repeat::selection(0.25, 0.5, 1.);
        let mut mixer = Mixer::new(48000, 2);
        let [a, b] = alt.order([&flash, &lego]);
        let note = range.preview(&project.patches[i], a, i, 42, 0.375);
        mixer.apply([Sound::Alternate(Box::new(note), b.pcm.clone())]);
        let mut out = Vec::new();
        mixer.render(31000, |_, frame| out.push(frame[0]));
        for (frame, positive) in [(6000, false), (18000, true), (30000, false)] {
            assert_eq!(out[frame - 1] < 0., positive);
            assert_eq!(out[frame] > 0., positive);
        }
        let cursor = mixer.cursors().next().unwrap();
        assert_eq!(cursor.frame, 6499);
        alt.follow(cursor.sample_identity);
        assert_eq!(alt.model, Model::Lego);
        let [first, next] = alt.order([&flash, &lego]);
        assert!(Arc::ptr_eq(&first.pcm, &lego.pcm));
        assert!(Arc::ptr_eq(&next.pcm, &flash.pcm));
        mixer.apply([Sound::Off(42)]);
        mixer.render(512, |_, _| {});
        assert_eq!(mixer.cursors().count(), 0);
    }

    #[test]
    fn sequence_seeks_and_wraps_on_the_same_source_frames() {
        let sample = Sample {
            rate: 24000,
            channels: 1,
            format: PcmFormat::F32,
            source: String::new(),
            pcm: Arc::new(Pcm::from_values(vec![0.1; 24000])),
        };
        let mut project = Project::empty();
        let i = project.add_sample("ACE", sample.clone(), 60, Family::Keys);
        let range = Repeat::selection(0.25, 0.5, 1.);
        let note = range.preview(&project.patches[i], &sample, i, 42, 0.375);
        let other = Arc::new(Pcm::from_values(vec![-0.1; 24000]));
        let mut mixer = Mixer::new(48000, 2);
        mixer.apply([Sound::Sequence(
            Box::new(note),
            vec![(0, sample.pcm.clone()), (9000, other)],
        )]);
        let mut out = Vec::new();
        mixer.render(25000, |_, frame| out.push(frame[0]));
        assert!(out[1000] < 0.);
        for frame in [6000, 18000] {
            assert!(out[frame - 1] < 0. && out[frame] > 0.);
            assert!(out[frame + 5999] > 0. && out[frame + 6000] < 0.);
        }
    }

    #[test]
    fn switching_midway_replays_the_whole_range_on_all_layers() {
        let mut project = Project::empty();
        let range = Repeat::selection(0.25, 0.5, 1.);
        let mut mixer = Mixer::new(48000, 2);
        let batch = [48000, 24000]
            .into_iter()
            .map(|rate| {
                // Negative first half and positive second half expose clamping to
                // the initial seek position even when the cursor wraps correctly.
                let pcm = (0..rate)
                    .map(|i| if i < rate * 3 / 8 { -0.1 } else { 0.1 })
                    .collect();
                let sample = Sample {
                    rate,
                    channels: 1,
                    format: PcmFormat::F32,
                    source: String::new(),
                    pcm: Arc::new(Pcm::from_values(pcm)),
                };
                let i = project.add_sample("ACE", sample.clone(), 60, Family::Keys);
                Sound::On(Box::new(range.preview(
                    &project.patches[i],
                    &sample,
                    i,
                    42,
                    0.375,
                )))
            })
            .collect();
        mixer.apply([Sound::Section(batch)]);
        let mut out = Vec::new();
        mixer.render(31000, |_, frame| out.push(frame[0]));
        assert!(out[1000] > 0.);
        for first in [6000, 18000, 30000] {
            assert!(out[first - 1] > 0. && out[first] < 0.);
        }
        let frames: Vec<_> = mixer.cursors().map(|c| c.frame).collect();
        assert_eq!(frames, [12999, 6499]);
        mixer.apply([Sound::Off(42)]);
        mixer.render(512, |_, _| {});
        assert_eq!(mixer.cursors().count(), 0);
    }
}
