#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod launcher;
mod model;
mod parser;
mod storage;
mod theme;

use app::FfmApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([860.0, 600.0])
            .with_title("FFM · FastFlag Manager (Rust)"),
        ..Default::default()
    };

    eframe::run_native(
        "FFM · FastFlag Manager (Rust)",
        options,
        Box::new(|cc| Ok(Box::new(FfmApp::new(cc)))),
    )
}
