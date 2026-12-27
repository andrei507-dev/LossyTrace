#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod analysis;
mod app;
mod lang;
mod plot;
mod report;
mod scan;

use std::path::PathBuf;

fn main() -> eframe::Result {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    // Без окна: Spectroscope.exe --csv отчёт.csv папка [ещё папки]
    if args.len() >= 3 && args[0].as_os_str() == "--csv" {
        std::process::exit(report::batch(&args[1], args[2..].to_vec()));
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Spectroscope")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([760.0, 480.0])
            .with_icon(icon)
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native("Spectroscope", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, args)))))
}
