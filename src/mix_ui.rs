use crate::app::Studio;
use crate::formula_input::Number;
use amm_runtime::fx::{Chain, Equalizer, Stage};
use eframe::egui::{self, Button, Ui};

fn control(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    speed: f32,
) {
    let label = ui.label(crate::i18n::tr(name));
    ui.add(
        Number::new(value)
            .range(range)
            .speed(speed)
            .suffix(suffix)
            .max_decimals(2),
    )
    .labelled_by(label.id);
}

pub fn bands(ui: &mut Ui, eq: &mut Equalizer) {
    for (label, value) in ["저역", "중역", "고역"].into_iter().zip(&mut eq.db) {
        control(ui, label, value, -18.0..=18., " dB", 0.1);
    }
}

pub(crate) fn stage_controls(ui: &mut Ui, chain: &mut Chain, stage: Stage) {
    match stage {
        Stage::Eq => {
            ui.horizontal_wrapped(|ui| bands(ui, &mut chain.eq));
            ui.weak(format!(
                "{} 200 Hz · {} 1 kHz · {} 5 kHz",
                crate::i18n::tr("저역"),
                crate::i18n::tr("중역"),
                crate::i18n::tr("고역")
            ));
        }
        Stage::Compressor => {
            ui.horizontal_wrapped(|ui| {
                control(
                    ui,
                    "임계값",
                    &mut chain.threshold_db,
                    -60.0..=0.,
                    " dB",
                    0.1,
                );
                control(ui, "압축비", &mut chain.ratio, 1.0..=20., ":1", 0.1);
                control(ui, "보상 게인", &mut chain.makeup_db, 0.0..=18., " dB", 0.1);
            });
            ui.horizontal_wrapped(|ui| {
                control(ui, "어택", &mut chain.attack_ms, 0.1..=200., " ms", 0.2);
                control(ui, "릴리스", &mut chain.release_ms, 5.0..=2000., " ms", 1.);
            });
        }
        Stage::Delay => {
            ui.horizontal_wrapped(|ui| {
                control(
                    ui,
                    "딜레이 시간",
                    &mut chain.delay_ms,
                    1.0..=1000.,
                    " ms",
                    1.,
                );
                for (label, value, max) in [
                    ("피드백", &mut chain.feedback, 85.),
                    ("효과음 비율", &mut chain.wet, 100.),
                ] {
                    let mut percent = *value * 100.;
                    ui.label(crate::i18n::tr(label));
                    if ui
                        .add(
                            Number::new(&mut percent)
                                .derived(format!("{} * 100", *value), 0.00002)
                                .range(0.0..=max)
                                .suffix("%")
                                .speed(0.5),
                        )
                        .changed()
                    {
                        *value = percent / 100.;
                    }
                }
            });
        }
    }
}

fn edit_chain(ui: &mut Ui, chain: &mut Chain) {
    for (index, stage) in chain.order.into_iter().enumerate() {
        ui.push_id(stage as u8, |ui| {
            ui.group(|ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (label, enabled) = match stage {
                        Stage::Eq => ("이퀄라이저", &mut chain.eq.enabled),
                        Stage::Compressor => ("컴프레서", &mut chain.compressor),
                        Stage::Delay => ("딜레이", &mut chain.delay),
                    };
                    ui.checkbox(enabled, crate::i18n::tr(label));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(index < 2, Button::new("↓"))
                            .on_hover_text(crate::i18n::tr("아래로 이동"))
                            .clicked()
                        {
                            chain.order.swap(index, index + 1);
                        }
                        if ui
                            .add_enabled(index > 0, Button::new("↑"))
                            .on_hover_text(crate::i18n::tr("위로 이동"))
                            .clicked()
                        {
                            chain.order.swap(index, index - 1);
                        }
                    });
                });
                stage_controls(ui, chain, stage);
            });
        });
    }
}

impl Studio {
    pub fn show_effects(&mut self, ctx: &egui::Context) {
        let Some(mut target) = self.effects_target else {
            return;
        };
        let mut open = true;
        target = target.min(self.p.tracks.len());
        crate::dialogs::window(ctx, "이펙트 체인")
            .open(&mut open)
            .default_width(410.)
            .min_width(330.)
            .max_height((ctx.content_rect().height() - 75.).max(200.))
            .vscroll(true)
            .show(ctx, |ui| {
                let name = |i: usize| {
                    if i == 0 {
                        crate::i18n::tr("마스터").to_owned()
                    } else {
                        format!("{i:02} · {}", self.p.tracks[i - 1].name)
                    }
                };
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("대상"));
                    egui::ComboBox::from_id_salt("fx-target")
                        .width(ui.available_width())
                        .truncate()
                        .selected_text(name(target))
                        .show_ui(ui, |ui| {
                            for i in 0..=self.p.tracks.len() {
                                ui.selectable_value(&mut target, i, name(i));
                            }
                        });
                });
                let chain = if target == 0 {
                    &mut self.p.song_info.master_effects
                } else {
                    &mut self.p.tracks[target - 1].effects
                };
                let before = *chain;
                ui.push_id(target, |ui| edit_chain(ui, chain));
                if before != *chain {
                    self.history.mark("이펙트 체인 변경", None);
                    self.dirty = true;
                    if let Some(layout) = self.audio.layout {
                        let rack = amm_runtime::fx::Rack::monitored(
                            &self.p,
                            self.audio.rate,
                            layout,
                            self.audio.monitoring(),
                        );
                        let _ = self
                            .audio
                            .tx
                            .send(crate::audio::Sound::UpdateEffects(Box::new(rack)));
                    }
                }
            });
        self.effects_target = open.then_some(target);
    }
}

use crate::app::Status;
use crate::audio_export::{Compression, Export, Format, MP3_RATES, Output};

fn mp3_rates(ui: &mut egui::Ui, value: &mut u16) {
    ui.horizontal_wrapped(|ui| {
        for kbps in MP3_RATES {
            ui.selectable_value(value, kbps, kbps.to_string());
        }
        ui.weak("kbps");
    });
}

/// 기본 파형 패널에서는 원본 전체, 확대 편집기에서는 선택 구간도 내보낼 수 있다.
pub(crate) fn sample_menu(
    ui: &mut egui::Ui,
    enabled: bool,
    selection: bool,
) -> Option<(u16, bool)> {
    let mut export = None;
    let button = ui
        .add_enabled(enabled, Button::new("MP3 ↓"))
        .on_hover_text(crate::i18n::tr("오디오 내보내기…"));
    if !enabled {
        return None;
    }
    // 비트레이트를 바꿀 때는 유지하고 내보낼 범위를 누르면 닫는다.
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_max_width(290.);
            ui.strong(crate::i18n::tr("오디오 내보내기"));
            ui.weak(format!("48 kHz · {}", crate::i18n::tr("스테레오")));
            let id = egui::Id::new("sample-mp3-kbps");
            let mut kbps = ui
                .data(|d| d.get_temp(id))
                .unwrap_or_else(|| Output::default().mp3_kbps);
            ui.label(crate::i18n::tr("비트레이트"));
            mp3_rates(ui, &mut kbps);
            ui.data_mut(|d| d.insert_temp(id, kbps));
            ui.separator();
            for (selected, label) in [(false, "전체"), (true, "선택 구간")] {
                if selected && !selection {
                    continue;
                }
                if ui
                    .button(format!("{} · MP3…", crate::i18n::tr(label)))
                    .clicked()
                {
                    export = Some((kbps, selected));
                    ui.close();
                }
            }
        });
    export
}

impl Studio {
    pub(crate) fn export_sample(
        &mut self,
        patch: usize,
        range: Option<std::ops::Range<usize>>,
        kbps: u16,
    ) {
        let p = &self.p.patches[patch];
        let sample = self.p.samples[p.sample].clone();
        let name = std::path::Path::new(&sample.source)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&p.name);
        let suffix = range
            .as_ref()
            .map(|r| format!("-{}-{}", r.start, r.end))
            .unwrap_or_default();
        let Some(path) = self
            .file_dialog
            .clone()
            .add_filter("MP3", &["mp3"])
            .set_file_name(format!(
                "{}{suffix}.mp3",
                crate::audio_export::file_label(name)
            ))
            .save_file()
        else {
            return;
        };
        let range = range.unwrap_or(0..sample.frames());
        self.read_file(
            "오디오 내보내는 중 · MP3".into(),
            move || crate::audio_export::sample_mp3(&sample, range, kbps, &path).map(|()| path),
            |app, result| {
                app.status = match result {
                    Ok(path) => Status::Message(format!("오디오 저장됨 · {}", path.display())),
                    Err(e) => Status::Error(format!("내보내기 실패 · {e:#}")),
                }
            },
        );
    }
}
use amm_runtime::spatial::Layout;

pub struct ExportDialog {
    output: Output,
    flac: Output,
    format: Format,
    selection: bool,
    range: [f64; 2],
    stems: bool,
}

impl Studio {
    pub(crate) fn selected_note_span(&self) -> Option<[f64; 2]> {
        let notes = &self.p.tracks[self.track].notes;
        let end = self.p.playback_end();
        let mut range = [end, 0f64];
        for n in self.note_selection.iter().filter_map(|&i| notes.get(i)) {
            range[0] = range[0].min(n.at);
            range[1] = range[1].max(n.at + n.len);
        }
        (range[0] < range[1]).then_some(range)
    }

    pub fn prepare_export(&mut self) {
        let end = self.p.playback_end();
        let selected = self.selected_note_span();
        let selection = selected.is_some();
        let range = selected.unwrap_or([if self.tr.beat < end { self.tr.beat } else { 0. }, end]);
        self.export_dialog = Some(ExportDialog {
            format: Format::Wav,
            output: Default::default(),
            flac: Output {
                bits: 24,
                ..Default::default()
            },
            selection,
            range,
            stems: false,
        });
    }

    pub fn show_export(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.export_dialog.take() else {
            return;
        };
        let mut save = false;
        let mut close = false;
        let end = self.p.playback_end();
        let dismissed = crate::dialogs::modal(ctx, "export-audio", |ui| {
            ui.set_width(405.);
            ui.heading(crate::i18n::tr("오디오 내보내기"));

            ui.separator();
            egui::Grid::new("export-fields")
                .spacing([18., 12.])
                .show(ui, |ui| {
                    ui.label(crate::i18n::tr("형식"));
                    ui.horizontal(|ui| {
                        for (f, name) in [
                            (Format::Wav, "WAV"),
                            (Format::Flac, "FLAC"),
                            (Format::Mp3, "MP3"),
                            (Format::Ogg, "OGG"),
                        ] {
                            ui.selectable_value(&mut dialog.format, f, name);
                        }
                    });
                    ui.end_row();
                    if matches!(dialog.format, Format::Wav | Format::Flac) {
                        // 형식마다 별도로 보관해 WAV 32비트 설정이 FLAC 전환으로 바뀌지 않게 한다.
                        let wav = dialog.format == Format::Wav;
                        let q = if wav {
                            &mut dialog.output
                        } else {
                            &mut dialog.flac
                        };
                        ui.label(crate::i18n::tr("품질"));
                        ui.horizontal(|ui| {
                            for (name, rate, bits) in [
                                ("CD", 44100, 16),
                                ("표준", 48000, 24),
                                ("고해상도", 96000, 24),
                                ("편집용", 48000, 32),
                            ] {
                                if !wav && bits == 32 {
                                    continue;
                                }
                                if ui
                                    .selectable_label((q.rate, q.bits) == (rate, bits), name)
                                    .on_hover_text(format!(
                                        "{} kHz · {bits} bit · 채널 배치 유지",
                                        rate as f32 / 1000.
                                    ))
                                    .clicked()
                                {
                                    (q.rate, q.bits) = (rate, bits);
                                }
                            }
                        });
                        ui.end_row();
                        ui.label(crate::i18n::tr("샘플레이트"));
                        ui.horizontal(|ui| {
                            for hz in [44100, 48000, 88200, 96000, 176400, 192000] {
                                ui.selectable_value(
                                    &mut q.rate,
                                    hz,
                                    format!("{}", hz as f32 / 1000.),
                                );
                            }
                            ui.weak("kHz");
                        });
                        ui.end_row();
                        ui.label(crate::i18n::tr("정밀도"));
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut q.bits, 16, "16 bit");
                            ui.selectable_value(&mut q.bits, 24, "24 bit");
                            if dialog.format == Format::Wav {
                                ui.selectable_value(&mut q.bits, 32, "32 bit float");
                            }
                        });
                        ui.end_row();
                        ui.label(crate::i18n::tr("채널"));
                        ui.horizontal(|ui| {
                            for layout in [
                                Layout::Mono,
                                Layout::Stereo,
                                Layout::Quad,
                                Layout::Surround51,
                                Layout::Surround71,
                            ] {
                                ui.selectable_value(&mut q.layout, layout, layout.label());
                            }
                        });
                        ui.end_row();
                        if !wav {
                            ui.label(crate::i18n::tr("무손실 압축"));
                            ui.horizontal(|ui| {
                                for (value, label) in [
                                    (Compression::Fast, "빠르게"),
                                    (Compression::Balanced, "균형"),
                                    (Compression::Dense, "최대 압축"),
                                ] {
                                    ui.selectable_value(&mut q.compression, value, label);
                                }
                            });
                            ui.end_row();
                        }
                    } else if dialog.format == Format::Mp3 {
                        ui.label(crate::i18n::tr("비트레이트"));
                        mp3_rates(ui, &mut dialog.output.mp3_kbps);
                        ui.end_row();
                    }
                    ui.label(crate::i18n::tr("범위"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut dialog.selection,
                            false,
                            crate::i18n::tr("전체 곡"),
                        );
                        ui.selectable_value(
                            &mut dialog.selection,
                            true,
                            crate::i18n::tr("선택 구간"),
                        );
                    });
                    ui.end_row();
                    if dialog.selection {
                        ui.label(crate::i18n::tr("박 위치"));
                        ui.horizontal(|ui| {
                            for (name, value) in ["시작", "끝"].into_iter().zip(&mut dialog.range)
                            {
                                ui.label(crate::i18n::tr(name));
                                ui.add(
                                    Number::new(value)
                                        .speed(0.05)
                                        .range(0.0..=end)
                                        .max_decimals(6)
                                        .suffix(crate::i18n::tr(" 박")),
                                );
                            }
                        });
                        ui.end_row();
                    }
                    ui.label(crate::i18n::tr("출력"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut dialog.stems, false, crate::i18n::tr("전체 믹스"));
                        ui.selectable_value(
                            &mut dialog.stems,
                            true,
                            crate::i18n::tr("트랙별 스템"),
                        );
                    });
                    ui.end_row();
                });
            ui.separator();
            ui.weak(match dialog.format {
                Format::Wav => {
                    "WAV · 품질을 고른 뒤 주파수와 정밀도를 따로 조절할 수 있습니다.".to_owned()
                }
                Format::Flac => "FLAC · 압축 단계는 속도와 용량에만 영향을 줍니다.".to_owned(),
                Format::Mp3 => format!(
                    "MP3 · 48 kHz 스테레오 · 1분에 약 {:.2} MB",
                    f32::from(dialog.output.mp3_kbps) * 0.0075
                ),
                Format::Ogg => "OGG Vorbis · 48 kHz 스테레오 · 품질 6 · 내장 인코더".to_owned(),
            });
            if dialog.selection {
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "선택한 박 범위를 반복·점프 없이 한 번 저장합니다.",
                ));
            }
            if dialog.stems {
                ui.weak(crate::i18n::paragraph(ui, "새 폴더에 트랙 효과를 적용한 파일을 각각 저장합니다. 음소거·솔로, 그룹·리턴·외부 검출 신호와 마스터 처리는 제외합니다."));
            } else {
                ui.weak(format!(
                    "음소거·솔로와 마스터 효과, 메인 볼륨 {}%를 적용합니다.",
                    self.audio.master_percent
                ));
            }
            let valid = !dialog.selection || dialog.range[0] < dialog.range[1];
            if !valid {
                ui.label(crate::i18n::paragraph(
                    ui,
                    "끝 박은 시작 박보다 커야 합니다.",
                ));
            }
            ui.horizontal(|ui| {
                let action = if dialog.stems {
                    "저장 폴더 선택…"
                } else {
                    "내보내기…"
                };
                save = ui.add_enabled(valid, Button::new(action)).clicked();
                close = ui.button(crate::i18n::tr("취소")).clicked();
            });
        });
        if close || dismissed {
            return;
        }
        if save {
            let ext = dialog.format.ext();
            let chooser = self.file_dialog.clone();
            let target = if dialog.stems {
                chooser.pick_folder()
            } else {
                chooser
                    .add_filter(ext.to_uppercase(), &[ext])
                    .set_file_name(format!(
                        "{}.{}",
                        crate::audio_export::file_label(&self.p.title),
                        ext
                    ))
                    .save_file()
            };
            if let Some(path) = target {
                // 저장 대화상자가 확인한 경로만 사용한다. 확장자 교체로 다른 파일을 덮어쓰지 않는다.
                if !dialog.stems
                    && !path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
                {
                    self.status =
                        Status::Error(format!("파일 이름 끝에 .{ext} 확장자를 붙여 주세요"));
                    self.export_dialog = Some(dialog);
                    return;
                }
                let job = Export {
                    format: dialog.format,
                    output: match dialog.format {
                        Format::Wav => dialog.output,
                        Format::Flac => dialog.flac,
                        Format::Mp3 | Format::Ogg => Output {
                            mp3_kbps: dialog.output.mp3_kbps,
                            ..Default::default()
                        },
                    },
                    range: dialog.selection.then_some(dialog.range),
                    volume: self.audio.master_percent,
                    stems: dialog.stems,
                };
                let project = self.p.clone();
                self.read_file(
                    format!("오디오 내보내는 중 · {}", ext.to_uppercase()),
                    move || job.write(project, &path),
                    |app, result| {
                        app.status = match result {
                            Ok(path) => {
                                Status::Message(format!("오디오 저장됨 · {}", path.display()))
                            }
                            Err(error) => Status::Error(format!("내보내기 실패 · {error:#}")),
                        }
                    },
                );
                return;
            }
        }
        self.export_dialog = Some(dialog);
    }
}
