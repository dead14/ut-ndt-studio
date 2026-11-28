mod instrument_xt;
mod model;
mod physics;
mod ui;
mod viewer3d;

use eframe::egui;
use std::path::PathBuf;
use ui::UtApp;

fn parse_screenshot_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            return args.next().map(PathBuf::from);
        }
        if let Some(rest) = arg.strip_prefix("--screenshot=") {
            return Some(PathBuf::from(rest));
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    let screenshot_path = parse_screenshot_arg();
    let is_screenshot = screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([1024.0, 680.0])
        .with_title("UT Studio — 3D Ultrasonic NDT Training Workstation");

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "UT Studio",
        options,
        Box::new(move |_cc| Ok(Box::new(UtApp::new(screenshot_path)))),
    )
}
