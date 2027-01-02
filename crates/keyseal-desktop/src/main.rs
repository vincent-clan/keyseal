#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod file_assoc;
mod i18n;
mod modals;
mod theme;
mod tray;
mod update;
mod widgets;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args
        .iter()
        .any(|arg| arg.to_string_lossy() == "--unregister-file-icon")
    {
        let vault = args
            .iter()
            .find(|arg| arg.to_string_lossy() != "--unregister-file-icon")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(keyseal_core::storage::default_vault_path);
        file_assoc::unregister(&vault);
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Keyseal")
        .with_inner_size([1220.0, 780.0])
        .with_min_inner_size([1040.0, 660.0])
        .with_icon(Arc::new(theme::app_icon()));
    if cfg!(target_os = "macos") {
        // Keep the native NSWindow (rounded corners + traffic lights at the
        // top-left) with a transparent, full-size content area.
        viewport = viewport
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false);
    } else {
        viewport = viewport.with_decorations(false);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Keyseal",
        options,
        Box::new(|cc| Ok(Box::new(app::KeysealApp::new(cc)))),
    )
}
