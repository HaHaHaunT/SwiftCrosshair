#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod clipboard;
mod design;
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
mod updates;
mod window_mode;

fn main() -> eframe::Result {
    if let Some(path) = std::env::args().find_map(|s| {
        s.strip_prefix("--self-check=")
            .map(std::path::PathBuf::from)
    }) {
        let config = model::Config::default();
        let rendered = render::render(config.active());
        let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"presets":config.profiles.len(),"rendered":!rendered.rgba.is_empty(),"logo_ok":image::load_from_memory(include_bytes!("../assets/logo.png")).is_ok()});
        std::fs::write(path, serde_json::to_vec_pretty(&report).unwrap())
            .expect("write self-check report");
        return Ok(());
    }
    if std::env::args().any(|a| a == "--notify-ready") {
        native::notify_ready(&std::env::current_exe().unwrap_or_default());
        return Ok(());
    }
    let review = ui::review::Review::from_args();
    let _instance = if review.is_none() {
        match native::Instance::acquire() {
            Some(i) => Some(i),
            None => return Ok(()),
        }
    } else {
        None
    };
    let store = match if let Some(r) = &review {
        Ok(storage::Store { root: r.output() })
    } else {
        storage::Store::new()
    } {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return Ok(());
        }
    };
    let (mut config, warning) = if review.is_some() {
        (model::Config::default(), None)
    } else {
        store.load()
    };
    config.enabled = config.start_enabled;
    let icon = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .expect("embedded logo")
        .into_rgba8();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("SwiftCrosshair")
            .with_inner_size([1280., 860.])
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
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, store, config, warning, review)))),
    )
}
