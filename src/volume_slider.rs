use eframe::egui::{self, Response, Slider, Ui};

/// The end points are symmetric about unity gain, including in right-to-left layouts.
pub fn show(ui: &mut Ui, percent: &mut u8) -> Response {
    let mut response =
        ui.add(Slider::new(percent, 0..=amm_runtime::project::MAX_VOLUME).show_value(false));
    let center = response.rect.center();
    let bottom = response.rect.bottom();
    ui.painter().vline(
        center.x,
        bottom - 4.0..=bottom,
        (1.5, ui.visuals().text_color()),
    );
    // egui's slider senses drags, so it doesn't emit Response::double_clicked.
    if ui.is_enabled()
        && response.contains_pointer()
        && ui.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
        })
    {
        *percent = 100;
        response.mark_changed();
    }
    response.on_hover_text(format!(
        "{} {percent}% · {}",
        crate::i18n::tr("음량"),
        crate::i18n::tr("더블클릭하면 100%")
    ))
}
