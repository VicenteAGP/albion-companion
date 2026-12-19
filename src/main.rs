#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod app;
mod arbitrage;
mod crafting;
mod data;
mod job;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([760.0, 480.0])
            .with_title("Albion Companion")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("icono PNG válido"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Albion Companion",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
