use eframe::egui::{FontData, FontDefinitions};

pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallbacks: [(&str, &[u8]); 3] = [
        ("korean", include_bytes!("../assets/korean.otf")),
        (
            "Unifont",
            include_bytes!("../assets/fonts/unifont-18.0.01.otf"),
        ),
        (
            "Unifont Upper",
            include_bytes!("../assets/fonts/unifont_upper-18.0.01.otf"),
        ),
    ];
    for (name, bytes) in fallbacks {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(bytes).into());
        for family in fonts.families.values_mut() {
            family.push(name.into());
        }
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, FontFamily, FontId};

    #[test]
    fn both_text_styles_resolve_bmp_and_supplementary_glyphs() {
        let defs = definitions();
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            let chain = &defs.families[&family];
            assert_eq!(
                &chain[chain.len() - 3..],
                ["korean", "Unifont", "Unifont Upper"]
            );
        }
        let ctx = Context::default();
        ctx.set_fonts(defs);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for family in [FontFamily::Proportional, FontFamily::Monospace] {
                let id = FontId::new(18.0, family);
                ui.fonts_mut(|fonts| assert!(fonts.has_glyphs(&id, "한♯⏮ꙮ𝄞")));
            }
        });
        output.textures_delta.clear();
    }
}
