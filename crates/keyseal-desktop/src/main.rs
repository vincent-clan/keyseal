#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod modals;
mod theme;
mod widgets;

use std::sync::Arc;

use eframe::egui;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Keyseal")
            .with_inner_size([1220.0, 780.0])
            .with_min_inner_size([1040.0, 660.0])
            .with_icon(Arc::new(theme::app_icon())),
        ..Default::default()
    };

    eframe::run_native(
        "Keyseal",
        options,
        Box::new(|cc| Ok(Box::new(app::KeysealApp::new(cc)))),
    )
}
