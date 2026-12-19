#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "../about.rs"]
mod about;
#[path = "../acceleration.rs"]
mod acceleration;
#[path = "../artwork.rs"]
mod artwork;
#[path = "../audio_gpu.rs"]
mod audio_gpu;
#[path = "../busy.rs"]
mod busy;
#[path = "../credits.rs"]
mod credits;
#[path = "../device_output.rs"]
mod device_output;
#[allow(dead_code)]
#[path = "../dialogs.rs"]
mod dialogs;
#[path = "../fonts.rs"]
mod fonts;
#[allow(dead_code)]
#[path = "../formula_input/mod.rs"]
mod formula_input;
#[path = "../gpu_device.rs"]
mod gpu_device;
#[path = "../i18n.rs"]
mod i18n;
#[path = "../lyric_text.rs"]
mod lyric_text;
#[allow(dead_code)]
#[path = "../output.rs"]
mod output;
#[path = "../player/mod.rs"]
mod player;
#[path = "../reconnect.rs"]
mod reconnect;
#[path = "../single_instance.rs"]
mod single_instance;
#[path = "../spatial_editor.rs"]
mod spatial_editor;
#[allow(dead_code)]
#[path = "../ui_components.rs"]
mod ui_components;
#[allow(dead_code)]
#[path = "../ui_theme.rs"]
mod ui_theme;
#[path = "../volume_slider.rs"]
mod volume_slider;
use eframe::egui;
fn main() -> eframe::Result {
    let Some(mut primary) = single_instance::start("player", Some(player::ENQUEUE))? else {
        return Ok(());
    };
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/amigo-player.png"))
        .expect("bundled player icon");
    // Wayland looks up the icon by the installed desktop file ID.
    let app_id = if cfg!(target_os = "linux") {
        std::env::var("FLATPAK_ID")
            .map(|id| format!("{id}.Player"))
            .unwrap_or_else(|_| "amigo-player".into())
    } else {
        "studio.amigo.Player".into()
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_app_id(app_id)
            .with_inner_size([850., 530.])
            .with_min_inner_size([340., 215.]),
        ..Default::default()
    };
    i18n::init("player");
    let title = i18n::tr("아미고 플레이어");
    #[cfg(target_os = "linux")]
    let event_loop =
        winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event().build()?;
    #[cfg(target_os = "linux")]
    let file_drop = player::wayland_drop::Receiver::new(event_loop.owned_display_handle());

    let create: eframe::AppCreator = Box::new(move |cc| {
        acceleration::init(cc);
        cc.egui_ctx.set_fonts(fonts::definitions());
        let preference = single_instance::directory("player")
            .ok()
            .and_then(|dir| std::fs::read_to_string(dir.join("appearance")).ok())
            .unwrap_or_default();
        ui_theme::Appearance::read(&preference).apply(&cc.egui_ctx);
        let initial = std::mem::take(&mut primary.initial);
        let inbox = primary.attach(cc.egui_ctx.clone())?;
        let mut app = player::App::new(
            #[cfg(target_os = "linux")]
            file_drop,
        );
        app.launcher = Some(inbox);
        app.start_session(initial);
        Ok(Box::new(app))
    });
    #[cfg(target_os = "linux")]
    {
        let mut app = eframe::create_native(title, options, create, &event_loop);
        event_loop.run_app(&mut app)?;
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    eframe::run_native(title, options, create)
}
