#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Saga Launcher — an instance-based mod launcher for Vintage Story.

mod app;
mod config;
mod dotnet;
#[cfg(all(test, local_tests))]
#[path = "tests/ui_shots.rs"]
mod ui_shots;
mod game;
mod instance;
mod jobs;
mod launch;
mod log;
mod moddb;
mod net;
mod paths;
mod shortcut;
mod theme;
mod thumbs;
mod util;
mod views;
mod widgets;
mod window;

fn main() -> eframe::Result {
    log::init();
    // For checking the crash handler: SAGA_TEST_CRASH=1 crashes right after start.
    if std::env::var_os("SAGA_TEST_CRASH").is_some() {
        panic!("Test crash requested with SAGA_TEST_CRASH");
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title("Saga Launcher")
        .with_app_id("saga-launcher")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([960.0, 620.0])
        .with_decorations(false)
        .with_icon(std::sync::Arc::new(theme::app_icon()));
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        centered: true,
        ..Default::default()
    };
    eframe::run_native("Saga Launcher", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
