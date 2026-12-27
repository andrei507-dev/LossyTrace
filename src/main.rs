#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod analysis;
mod app;
mod help;
mod lang;
mod picture;
mod plot;
mod report;
mod scan;

use std::path::PathBuf;

/// Значок окон.
pub fn icon() -> std::sync::Arc<eframe::egui::IconData> {
    static I: std::sync::OnceLock<std::sync::Arc<eframe::egui::IconData>> = std::sync::OnceLock::new();
    I.get_or_init(|| eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default().into()).clone()
}

const SIZE: [f32; 2] = [1240.0, 800.0];
const MIN_SIZE: [f32; 2] = [760.0, 480.0];

/// Если программу закрыли свёрнутой, eframe запоминает размер 0×0 и место за экраном.
/// Тогда открываемся в обычном размере там, где решит Windows.
fn fix_restored(mut v: eframe::egui::ViewportBuilder) -> eframe::egui::ViewportBuilder {
    if v.inner_size.is_some_and(|s| s.x < MIN_SIZE[0] || s.y < MIN_SIZE[1]) {
        v.position = None;
        v = v.with_inner_size(SIZE);
    }
    v
}

fn main() -> eframe::Result {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    // Без окна: Spectroscope.exe --csv отчёт.csv папка [ещё папки]
    if args.len() >= 3 && args[0].as_os_str() == "--csv" {
        std::process::exit(report::batch(&args[1], args[2..].to_vec()));
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Spectroscope")
            .with_inner_size(SIZE)
            .with_min_inner_size(MIN_SIZE)
            .with_icon(icon())
            .with_drag_and_drop(true),
        window_builder: Some(Box::new(fix_restored)),
        ..Default::default()
    };
    eframe::run_native("Spectroscope", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, args)))))
}
