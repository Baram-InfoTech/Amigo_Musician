//! 편집기와 플레이어가 같은 비율과 색으로 표지를 그린다.
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Ui, vec2};
use image::{ImageFormat, ImageReader};
use std::io::Cursor;

#[allow(dead_code)] // 이미지를 가져오는 쪽은 뮤지션이다.
pub fn import(path: &std::path::Path) -> Result<String> {
    ensure!(
        path.metadata()?.len() <= 32 * 1024 * 1024,
        "32 MiB 이하의 이미지를 선택하세요"
    );
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    ensure!(
        matches!(reader.format(), Some(ImageFormat::Png | ImageFormat::Jpeg)),
        "PNG 또는 JPEG 이미지를 선택하세요"
    );
    let decoder = reader.into_decoder()?;
    use image::ImageDecoder;
    let (w, h) = decoder.dimensions();
    ensure!(
        u64::from(w) * u64::from(h) <= 32_000_000,
        "이미지 해상도가 너무 큽니다"
    );
    let image = image::DynamicImage::from_decoder(decoder)?;
    let image = if w.max(h) > 512 {
        image.thumbnail(512, 512)
    } else {
        image
    };
    let mut png = Cursor::new(Vec::new());
    image.to_rgba8().write_to(&mut png, ImageFormat::Png)?;
    Ok(STANDARD.encode(png.into_inner()))
}

pub fn texture(ctx: &egui::Context, encoded: &str) -> Option<TextureHandle> {
    if encoded.is_empty() || encoded.len() > 2 * 1024 * 1024 {
        return None;
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    let decoder = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png)
        .into_decoder()
        .ok()?;
    use image::ImageDecoder;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w.max(h) > 512 {
        return None;
    }
    let rgba = image::DynamicImage::from_decoder(decoder)
        .ok()?
        .into_rgba8();
    Some(ctx.load_texture(
        "song-cover",
        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
        TextureOptions::LINEAR,
    ))
}

pub fn cover(ui: &mut Ui, texture: Option<&TextureHandle>, side: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
    let painter = ui.painter_at(r);
    let palette = crate::ui_theme::Palette::of(ui);
    painter.rect_filled(r, 8, palette.background);
    if let Some(t) = texture {
        let size = t.size_vec2();
        let area = egui::Rect::from_center_size(r.center(), size * (side / size.max_elem()));
        painter.image(
            t.id(),
            area,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            egui::Color32::WHITE,
        );
    } else {
        let center = r.center();
        painter.circle_filled(center, side * 0.39, palette.surface);
        for i in 0..7 {
            painter.circle_stroke(center, side * (0.17 + 0.031 * i as f32), (1., palette.line));
        }
        painter.circle_filled(center, side * 0.125, palette.accent);
        painter.circle_filled(center, side * 0.022, palette.background);
    }
    painter.rect_stroke(r, 8, (1., palette.line), egui::StrokeKind::Inside);
}
