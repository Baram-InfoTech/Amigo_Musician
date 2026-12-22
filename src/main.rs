#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use amm_runtime::bank;
use amm_runtime::{project, transport};
mod about;
mod acceleration;
#[cfg(feature = "ace-flash")]
mod ace_worker;
mod analysis;
mod app;
mod arrange;
mod artwork;
mod audio;
mod audio_export;
mod audio_gpu;
mod bank_ui;
mod browser;
mod busy;
mod command_ui;
mod composition;
mod compute;
mod console_graph;
mod console_ui;
mod credits;
mod device_output;
mod dialogs;
mod display_cache;
mod edit_history;
mod ensemble_ui;
mod file_load;
mod file_types;
mod fonts;
mod formula_input;
mod freeze;
mod gpu_device;
mod i18n;
mod import;
mod input;
mod instrument_surface;
mod layout;
mod library;
mod live;
mod live_pad;
mod lyric_text;
mod lyrics_ui;
mod mix_ui;
mod mode_icons;
#[path = "audio_export/mp3/tables.rs"]
mod mp3_tables;
mod note_pitch;
mod note_script;
mod note_tools;
mod output;
mod pairing;
mod panels;
mod patch_ui;
mod pattern_grid;
mod piano;
mod plugin;
mod presets;
mod reconnect;
mod region_ui;
mod rhythm;
mod sample_import;
mod score;
mod sfz;
mod sheet;
mod single_instance;
mod song_editor;
mod soundfont;
mod spatial_editor;
mod stretch;
mod synth_ui;
mod timeline;
mod tracker_mix;
mod tracker_ui;
mod ui_components;
mod ui_theme;
mod vocal;
mod volume_slider;
mod wave_tools;
#[cfg(target_os = "linux")]
#[path = "player/wayland_drop.rs"]
mod wayland_drop;
fn main() -> eframe::Result {
    i18n::init("musician");
    #[cfg(feature = "ace-flash")]
    if std::env::args_os().nth(1).as_deref() == Some("--ace-worker".as_ref()) {
        if let Err(error) = ace_worker::run() {
            eprintln!("{error:#}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if plugin::worker_requested() {
        return Ok(());
    }
    let Some(mut primary) = single_instance::start("musician", Some("--listen"))? else {
        return Ok(());
    };
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/amigo-musician.png"))
        .expect("bundled app icon");
    let app_id = if cfg!(target_os = "linux") {
        single_instance::linux_desktop_id("amigo-musician", "")
    } else {
        "studio.amigo.Musician".into()
    };
    let opts = eframe::NativeOptions {
        #[cfg(target_os = "windows")]
        event_loop_builder: Some(Box::new(app::shortcuts::install)),
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_app_id(app_id)
            .with_inner_size([1180., 790.])
            .with_min_inner_size([650., 480.]),
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    let event_loop =
        winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event().build()?;
    #[cfg(target_os = "linux")]
    let file_drop = wayland_drop::Receiver::new(event_loop.owned_display_handle());
    let create: eframe::AppCreator = Box::new(move |cc| {
        acceleration::init(cc);
        let args = std::mem::take(&mut primary.initial);
        let inbox = primary.attach(cc.egui_ctx.clone())?;
        let mut studio = app::Studio::new(cc);
        #[cfg(target_os = "linux")]
        {
            studio.wayland_drop = file_drop;
        }
        studio.attach_launcher(inbox, args);
        Ok(Box::new(studio))
    });
    #[cfg(target_os = "linux")]
    {
        let app = eframe::create_native(i18n::tr("아미고 뮤지션"), opts, create, &event_loop);
        event_loop.run_app(&mut browser::linux::Handler(app))?;
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    eframe::run_native(i18n::tr("아미고 뮤지션"), opts, create)
}
