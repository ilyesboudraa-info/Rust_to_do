#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod focus_api;
mod group;
mod icons;
mod import;
mod library;
mod model;
mod sound;
mod theme;
mod tools;
mod views;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Rust-To-Do")
            .with_app_id("Rust-To-Do")
            .with_inner_size([1040.0, 624.0])
            .with_min_inner_size([920.0, 580.0])
            .with_icon(app::make_icon()),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Rust-To-Do",
        options,
        Box::new(|cc| Ok(Box::new(app::FocusTodoApp::new(cc)))),
    )
}
