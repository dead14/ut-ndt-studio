// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod branding;
mod catalog;
mod instrument_xt;
mod model;
mod paut;
mod physics;
mod ui;
mod viewer3d;

#[cfg(target_os = "android")]
mod rfd {
    use std::path::PathBuf;
    pub struct FileDialog;
    impl FileDialog {
        pub fn new() -> Self { Self }
        pub fn add_filter(self, _name: &str, _extensions: &[&str]) -> Self { self }
        pub fn set_file_name(self, _name: &str) -> Self { self }
        pub fn save_file(self) -> Option<PathBuf> { None }
        pub fn pick_file(self) -> Option<PathBuf> { None }
    }
}

use branding::{build_app_icon, APP_NAME, WINDOW_TITLE};
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use ui::UtApp;

fn parse_cli_args() -> (Option<PathBuf>, Option<u8>, bool) {
    let mut shot: Option<PathBuf> = None;
    let mut lab: Option<u8> = None;
    let mut light = false;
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
        } else if arg == "--light" {
            light = true;
        }
    }
    (shot, lab, light)
}

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    let (screenshot_path, initial_lab, light_theme) = parse_cli_args();
    let is_screenshot = screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1420.0, 860.0])
        .with_min_inner_size([1160.0, 700.0])
        .with_icon(Arc::new(build_app_icon()))
        .with_title(WINDOW_TITLE);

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
        APP_NAME,
        options,
        Box::new(move |_cc| {
            let mut app = UtApp::new(screenshot_path);
            if let Some(stage) = initial_lab {
                app.state.setup_training_stage(stage);
                app.strip_dirty = true;
            }
            if light_theme {
                app.state.theme = model::ThemeMode::Light;
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(android_app: android_activity::AndroidApp) {
    let options = eframe::NativeOptions {
        android_app: Some(android_app),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    if let Err(error) = eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_pixels_per_point(1.0);
            Ok(Box::new(UtApp::new(None)))
        }),
    ) {
        eprintln!("UTX Android startup failed: {error}");
    }
}
