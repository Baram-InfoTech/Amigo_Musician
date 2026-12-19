//! A selected channel is engraved once. The preview and PDF use the same SVG page.
mod notation;
mod vector;

use crate::app::{Status, Studio};
use anyhow::{Context, Result};
use eframe::egui;
use notation::{HEIGHT, Part, WIDTH};
use pdf_writer::{Filter, Finish, Pdf, Rect, Ref};
use resvg::{tiny_skia, usvg};
use std::{
    io::Write,
    path::Path,
    sync::{Arc, OnceLock},
};

fn tree(svg: &str) -> Result<usvg::Tree> {
    static OPTIONS: OnceLock<usvg::Options<'static>> = OnceLock::new();
    let options = OPTIONS.get_or_init(|| {
        let mut options = usvg::Options::default();
        for font in [
            include_bytes!("../../assets/fonts/Bravura.otf").as_slice(),
            include_bytes!("../../assets/fonts/unifont-18.0.01.otf"),
            include_bytes!("../../assets/korean.otf"),
            include_bytes!("../../assets/fonts/unifont_upper-18.0.01.otf"),
        ] {
            options.fontdb_mut().load_font_data(font.to_vec());
        }
        options
    });
    Ok(usvg::Tree::from_str(svg, options)?)
}

fn save(path: &Path, part: &Part, title: &str, channel: &str) -> Result<()> {
    let pages = i32::try_from(part.pages()).context("PDF 페이지 수가 너무 많습니다")?;
    let mut pdf = Pdf::new();
    let mut alloc = Ref::new(1);
    let catalog = alloc.bump();
    let root = alloc.bump();
    pdf.catalog(catalog).pages(root);
    let mut children = Vec::new();
    for n in amm_runtime::progress::items(0..pages) {
        let page_id = alloc.bump();
        children.push(page_id);
        let stream = alloc.bump();
        let page_tree = tree(&part.svg(n as usize, title, channel))?;
        let mut page = pdf.page(page_id);
        page.parent(root)
            .media_box(Rect::new(0., 0., WIDTH, HEIGHT))
            .contents(stream);
        page.resources().finish();
        page.finish();
        let data = vector::encode(&page_tree)?;
        pdf.stream(stream, &data).filter(Filter::FlateDecode);
    }
    pdf.pages(root).kids(children).count(pages);
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&pdf.finish())?;
    tmp.persist(path)?;
    Ok(())
}

#[derive(Default)]
pub struct Preview {
    fit_width: bool,
    channel: Option<usize>,
    part: Option<Arc<Part>>,
    rendering: Option<(usize, crate::busy::Task<egui::ColorImage>)>,
    error: Option<(usize, String)>,
    page: usize,
    texture: Option<(usize, egui::TextureHandle)>,
}

fn render_page(part: &Part, page: usize, title: &str, channel: &str) -> Result<egui::ColorImage> {
    let tree = tree(&part.svg(page, title, channel))?;
    let mut bitmap =
        tiny_skia::Pixmap::new((WIDTH * 2.).ceil() as u32, (HEIGHT * 2.).ceil() as u32)
            .context("악보 화면을 만들 수 없습니다")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(2., 2.),
        &mut bitmap.as_mut(),
    );
    Ok(egui::ColorImage::from_rgba_premultiplied(
        [bitmap.width() as usize, bitmap.height() as usize],
        bitmap.data(),
    ))
}

impl Studio {
    pub fn score_panel(&mut self, ui: &mut egui::Ui) {
        if self.p.tracks.is_empty() {
            ui.label(crate::i18n::paragraph(
                ui,
                "악보로 볼 악기 채널이 없습니다.",
            ));
            return;
        }
        let mut selected = self.track;
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("악기 채널"));
            egui::ComboBox::from_id_salt(ui.id().with("score-track"))
                .width(ui.available_width().clamp(72., 320.))
                .truncate()
                .selected_text(format!(
                    "{:02}  {}",
                    selected + 1,
                    self.p.tracks[selected].name
                ))
                .show_ui(ui, |ui| {
                    for (i, t) in self.p.tracks.iter().enumerate() {
                        ui.selectable_value(&mut selected, i, format!("{:02}  {}", i + 1, t.name));
                    }
                });
        });
        self.select_track(selected);
        let can_export = self.idle();
        let track = &self.p.tracks[selected];
        if self.sheet.channel != Some(selected) {
            self.sheet = Preview {
                fit_width: self.sheet.fit_width,
                channel: Some(selected),
                part: Some(Arc::new(Part::new(track))),
                ..Default::default()
            };
        }
        let part = self.sheet.part.as_ref().unwrap().clone();
        let mut pdf = None;
        let pages = part.pages();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.sheet.page > 0, egui::Button::new("◀"))
                .on_hover_text(crate::i18n::tr("이전 페이지"))
                .clicked()
            {
                self.sheet.page -= 1;
            }
            ui.label(format!("{} / {}", self.sheet.page + 1, pages));
            if ui
                .add_enabled(self.sheet.page + 1 < pages, egui::Button::new("▶"))
                .on_hover_text(crate::i18n::tr("다음 페이지"))
                .clicked()
            {
                self.sheet.page += 1;
            }
            ui.separator();
            if ui
                .add_enabled(can_export, egui::Button::new(crate::i18n::tr("PDF 저장…")))
                .on_hover_text(crate::i18n::tr("선택한 채널의 모든 A4 페이지 저장"))
                .clicked()
                && let Some(mut path) = self
                    .file_dialog
                    .clone()
                    .add_filter("PDF", &["pdf"])
                    .set_file_name(format!("part-{:02}.pdf", selected + 1))
                    .save_file()
            {
                if path.extension().is_none() {
                    path.set_extension("pdf");
                }
                pdf = Some(path);
            }
            ui.checkbox(&mut self.sheet.fit_width, crate::i18n::tr("폭에 맞춤"));
            if part.empty {
                ui.weak(crate::i18n::paragraph(
                    ui,
                    "이 채널에는 기록된 음표가 없습니다.",
                ));
            }
        });
        if let Some(path) = pdf {
            let (title, name) = (self.p.title.clone(), track.name.clone());
            self.read_file(
                "PDF 악보 저장 중".into(),
                move || save(&path, &part, &title, &name).map(|()| path),
                |app, result| {
                    app.status = match result {
                        Ok(path) => Status::Message(format!("악보 저장됨 · {}", path.display())),
                        Err(e) => Status::Error(format!("PDF 저장 실패 · {e:#}")),
                    }
                },
            );
            return;
        }
        let page = self.sheet.page;
        if self.sheet.texture.as_ref().is_none_or(|(n, _)| *n != page) {
            if let Some((_, message)) = self.sheet.error.as_ref().filter(|(n, _)| *n == page) {
                ui.label(message);
                return;
            }
            // 새 페이지의 첫 프레임에서도 폰트 읽기와 SVG 렌더링을 기다리지 않는다.
            if self.sheet.rendering.is_none() {
                let (title, name) = (self.p.title.clone(), track.name.clone());
                match crate::busy::Task::start("musician-sheet", move || {
                    render_page(&part, page, &title, &name)
                }) {
                    Ok(task) => self.sheet.rendering = Some((page, task)),
                    Err(e) => {
                        self.sheet.error = Some((page, e.to_string()));
                        return;
                    }
                }
            }
            let (requested, task) = self.sheet.rendering.as_ref().unwrap();
            let Some(result) = task.poll() else {
                ui.centered_and_justified(|ui| ui.add(egui::Spinner::new().size(32.)));
                return;
            };
            let current = *requested == page;
            self.sheet.rendering = None;
            if !current {
                ui.ctx().request_repaint();
                return;
            }
            match result {
                Ok(image) => {
                    self.sheet.texture = Some((
                        page,
                        ui.ctx()
                            .load_texture("A4 score", image, egui::TextureOptions::LINEAR),
                    ))
                }
                Err(e) => {
                    self.sheet.error = Some((page, format!("악보 표시 실패 · {e}")));
                    return;
                }
            }
        }
        let mut width = ui.available_width();
        if !self.sheet.fit_width {
            width = width
                .min((ui.clip_rect().bottom() - ui.cursor().top() - 2.).max(1.) * WIDTH / HEIGHT);
        }
        let texture = &self.sheet.texture.as_ref().unwrap().1;
        ui.vertical_centered(|ui| {
            ui.add(egui::Image::new((
                texture.id(),
                egui::vec2(width, width * HEIGHT / WIDTH),
            )))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Note, Project};
    #[test]
    fn paginates_selected_part_and_exports_all_pages() {
        let mut p = Project::studio();
        let t = &mut p.tracks[0];
        t.notes.clear();
        assert!(Part::new(t).empty);
        for (at, len, key) in [(0., 5., 60), (0., 5., 64), (0.25, 1., 63), (53., 1., 42)] {
            t.notes.push(Note {
                pitch_curve: None,
                articulation: None,
                at,
                len,
                key,
                strength: 0.8,
                patch: None,
            });
        }
        let part = Part::new(t);
        assert_eq!(part.pages(), 3);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("악보.pdf");
        save(&path, &part, "테스트 <A&B>", "바이올린").unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.windows(6).any(|s| s == b"/Image"));
        assert_eq!(
            bytes.windows(12).filter(|s| *s == b"/FlateDecode").count(),
            3
        );
        assert!(bytes.starts_with(b"%PDF"));
        assert!(bytes.windows(8).any(|s| s == b"/Count 3"));
    }
}
