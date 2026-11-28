mod catalog;
mod instrument_xt;
mod model;
mod physics;
mod ui;
mod viewer3d;

use eframe::egui;
use std::path::PathBuf;
use ui::UtApp;

fn parse_cli_args() -> (Option<PathBuf>, Option<u8>) {
    let mut shot: Option<PathBuf> = None;
    let mut lab: Option<u8> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            shot = args.next().map(PathBuf::from);
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            shot = Some(PathBuf::from(rest));
        } else if arg == "--lab" {
            lab = args.next().and_then(|s| s.parse::<u8>().ok());
        } else if let Some(rest) = arg.strip_prefix("--lab=") {
            lab = rest.parse::<u8>().ok();
        }
    }
    (shot, lab)
}

fn main() -> eframe::Result<()> {
    let (screenshot_path, initial_lab) = parse_cli_args();
    let is_screenshot = screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1420.0, 860.0])
        .with_min_inner_size([1160.0, 700.0])
        .with_title("UT Studio — Realistic 3D Ultrasonic NDT & EPOCH XT Workstation");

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
        Box::new(move |_cc| {
            let mut app = UtApp::new(screenshot_path);
            if let Some(stage) = initial_lab {
                app.state.setup_training_stage(stage);
            }
            Ok(Box::new(app))
        }),
    )
}
