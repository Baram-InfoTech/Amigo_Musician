use crate::{
    app::{Status, Studio},
    artwork,
    command_ui::CommandScope,
    lyrics_ui::LyricsEditor,
    project::Project,
    ui_theme::Palette,
};
use amm_runtime::SongTime;
use eframe::egui::{self, FontId, TextEdit, Ui};

#[derive(Default)]
pub struct Editor {
    cover: Option<egui::TextureHandle>,
    cover_loaded: bool,
    lyrics: LyricsEditor,
    captions: Option<amm_runtime::lyrics::Lyrics>,
    clock: Option<(f64, u32, SongTime)>,
}

fn song_clock<'a>(
    cache: &'a mut Option<(f64, u32, SongTime)>,
    project: &Project,
    rate: u32,
) -> &'a SongTime {
    if cache
        .as_ref()
        .is_none_or(|(bpm, hz, _)| (*bpm, *hz) != (project.bpm, rate))
    {
        *cache = Some((project.bpm, rate, SongTime::new(project, rate)));
    }
    &cache.as_ref().unwrap().2
}

fn field(ui: &mut Ui, name: &str, value: &mut String, lines: usize) -> bool {
    let label = ui.strong(crate::i18n::tr(name));
    let edit = if lines == 1 {
        TextEdit::singleline(value)
    } else {
        TextEdit::multiline(value).desired_rows(lines)
    };
    ui.add(edit.desired_width(f32::INFINITY))
        .labelled_by(label.id)
        .changed()
}

impl Studio {
    pub fn song_timing_changed(&mut self) {
        self.rhythm.idle_tempo_at = None;
        self.song_editor.clock = None;
    }

    pub fn lyrics_panel(&mut self, ui: &mut Ui) {
        let editor = &mut self.song_editor;
        let captions = editor
            .captions
            .get_or_insert_with(|| amm_runtime::lyrics::Lyrics::parse(&self.p.song_info.lyrics));
        if captions.line(0).is_none() {
            ui.weak(crate::i18n::tr("등록된 가사가 없습니다."));
            return;
        }
        let clock = song_clock(&mut editor.clock, &self.p, self.audio.rate);
        let frame = captions.frame_with_end(clock.seconds(self.tr.beat), || {
            clock.seconds(self.p.playback_end())
        });
        let next = captions.line(frame.map_or(0, |f| f.index + 1));
        // 위 줄은 현재 구절, 아래 줄은 다음 구절이다. 번역·여러 줄 가사에는 본문을 우선한다.
        ui.vertical_centered(|ui| {
            if let Some(f) = frame {
                ui.add(
                    egui::Label::new(crate::lyric_text::layout(ui, f))
                        .wrap()
                        .halign(egui::Align::Center),
                );
            } else {
                ui.label("");
            }
            if !frame.is_some_and(|f| f.text().contains('\n'))
                && let Some(text) = next.filter(|s| !s.is_empty())
            {
                ui.add(egui::Label::new(egui::RichText::new(text).weak()).truncate())
                    .on_hover_text(text);
            }
        });
    }

    pub fn can_save_song_info(&mut self) -> bool {
        if let Some(error) = self.song_editor.lyrics.error() {
            self.status = Status::Error(error);
            return false;
        }
        true
    }

    fn cover_editor(&mut self, ui: &mut Ui, side: f32) {
        if !self.song_editor.cover_loaded {
            self.song_editor.cover = artwork::texture(ui.ctx(), &self.p.song_info.cover_png);
            self.song_editor.cover_loaded = true;
        }
        artwork::cover(ui, self.song_editor.cover.as_ref(), side);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(crate::i18n::tr("표지 선택…"))
                .on_hover_text(crate::i18n::tr("PNG 또는 JPEG"))
                .clicked()
                && let Some(path) = self
                    .file_dialog
                    .clone()
                    .add_filter(crate::i18n::tr("표지 이미지"), &["png", "jpg", "jpeg"])
                    .pick_file()
            {
                self.read_file(
                    "표지 이미지를 읽는 중".into(),
                    move || artwork::import(&path),
                    |s, result| match result {
                        Ok(cover) => {
                            s.p.song_info.cover_png = cover;
                            s.song_editor.cover_loaded = false;
                            s.history.mark("표지 변경", None);
                            s.dirty = true;
                        }
                        Err(e) => s.status = Status::Error(e.to_string()),
                    },
                );
            }
            if !self.p.song_info.cover_png.is_empty()
                && ui.button(crate::i18n::tr("제거")).clicked()
            {
                self.p.song_info.cover_png.clear();
                self.song_editor.cover_loaded = false;
                self.history.mark("표지 변경", None);
                self.dirty = true;
            }
        });
    }

    fn credits(&mut self, ui: &mut Ui) {
        let label = ui.strong(crate::i18n::tr("곡 이름"));
        if ui
            .add(
                TextEdit::singleline(&mut self.p.title)
                    .font(FontId::proportional(24.))
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id)
            .changed()
        {
            self.history.mark("곡 정보 편집", None);
            self.dirty = true;
        }
        ui.add_space(5.);
        if field(ui, "작곡가", &mut self.p.song_info.composer, 1) {
            self.history.mark("곡 정보 편집", None);
            self.dirty = true;
        }
        if field(ui, "곡 설명", &mut self.p.song_info.description, 3) {
            self.history.mark("곡 정보 편집", None);
            self.dirty = true;
        }
    }

    pub fn song_info_panel(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let side = (width * 0.25).clamp(104., 188.);
        let palette = Palette::of(ui);
        egui::Frame::new()
            .fill(palette.surface)
            .inner_margin(12)
            .show(ui, |ui| {
                if width >= 440. {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(side, 0.),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(side);
                                self.cover_editor(ui, side);
                            },
                        );
                        ui.add_space(10.);
                        ui.vertical(|ui| self.credits(ui));
                    });
                } else {
                    self.cover_editor(ui, side);
                    self.credits(ui);
                }
                ui.add_space(12.);
                ui.heading(crate::i18n::tr("시작 곡 제어"));
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "0박에서 위에서 아래 순서로 실행합니다.",
                ));
                self.command_table(ui, CommandScope::Startup);
                ui.add_space(12.);
                ui.separator();
                let append = ui
                    .horizontal_wrapped(|ui| {
                        ui.heading(crate::i18n::tr("가사"));
                        let append = ui.button(crate::i18n::tr("＋ 가사 행")).clicked();
                        if ui.button(crate::i18n::tr("LRC 가져오기…")).clicked()
                            && let Some(path) = self
                                .file_dialog
                                .clone()
                                .add_filter("LRC · Enhanced LRC 가사", &["lrc", "alrc"])
                                .pick_file()
                        {
                            self.read_file(
                                "가사를 읽는 중".into(),
                                move || std::fs::read_to_string(path),
                                |s, result| match result {
                                    Ok(text) => {
                                        let clock = song_clock(
                                            &mut s.song_editor.clock,
                                            &s.p,
                                            s.audio.rate,
                                        );
                                        s.song_editor.lyrics.import(
                                            &text,
                                            &mut s.p.song_info.lyrics,
                                            clock,
                                        );
                                        s.song_editor.captions = None;
                                        s.history.mark("가사 편집", None);
                                        s.dirty = true;
                                    }
                                    Err(error) => s.status = Status::Error(error.to_string()),
                                },
                            );
                        }
                        append
                    })
                    .inner;
                let clock = song_clock(&mut self.song_editor.clock, &self.p, self.audio.rate);
                if self
                    .song_editor
                    .lyrics
                    .table(ui, &mut self.p.song_info.lyrics, append, clock)
                {
                    self.song_editor.captions = None;
                    self.history.mark("가사 편집", None);
                    self.dirty = true;
                }
            });
    }
}
