#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod clipboard;
mod diagnostics;
mod i18n;
mod icons;
mod library;
mod model;
mod native;
mod pixel;
mod render;
mod storage;
mod ui;
mod window_mode;

fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--notify-ready") {
        native::notify_ready(&std::env::current_exe().unwrap_or_default());
        return Ok(());
    }
    let Some(_instance) = native::Instance::acquire() else {
        return Ok(());
    };
    let store = match storage::Store::new() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return Ok(());
        }
    };
    let (mut config, warning) = store.load();
    config.enabled = config.start_enabled;
    let icon = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .expect("embedded logo")
        .into_rgba8();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("SwiftCrosshair")
            .with_inner_size([1160., 780.])
            .with_min_inner_size([760., 460.])
            .with_drag_and_drop(true)
            .with_icon(eframe::egui::IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            }),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "SwiftCrosshair",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, store, config, warning)))),
    )
}
