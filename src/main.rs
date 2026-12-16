#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod devices;
mod monitor;
mod preferences;
mod services;
#[cfg(windows)]
mod task_launch;
mod ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 760.0])
            .with_min_inner_size([760.0, 590.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "TuskManager",
        options,
        Box::new(|creation| Ok(Box::new(ui::App::new(&creation.egui_ctx)?))),
    )
}
