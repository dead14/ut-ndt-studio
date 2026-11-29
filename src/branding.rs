// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

use eframe::egui::IconData;

pub const APP_NAME: &str = "UTX";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_AUTHOR: &str = "@dead14";
pub const APP_REPO_SHORT: &str = "github.com/dead14/ut-ndt-studio";
pub const APP_REPO_URL: &str = "https://github.com/dead14/ut-ndt-studio";

pub const WINDOW_TITLE: &str =
    "UTX — 3D Ultrasonic NDT & EPOCH XT Workstation (by @dead14 • Free Non-Commercial)";

pub const VIEWPORT_WATERMARK: &str = "UTX • © 2026 @dead14 • github.com/dead14/ut-ndt-studio";
pub const FOOTER_ATTRIBUTION: &str = "UTX • 100% Free Non-Commercial • © 2026 @dead14";
pub const SESSION_GENERATOR_TAG: &str = "UTX/2.1 by @dead14";

pub fn authorship_fingerprint_ok() -> bool {
    APP_AUTHOR == "@dead14"
        && APP_REPO_SHORT == "github.com/dead14/ut-ndt-studio"
        && VIEWPORT_WATERMARK.contains("@dead14")
}

const UTX_ICON_PNG: &[u8] = include_bytes!("../assets/utx_icon_64.png");

/// Loads the official 64x64 UTX Ultrasonic Wave-Sphere RGBA window icon.
pub fn build_app_icon() -> IconData {
    if let Ok(img) = image::load_from_memory(UTX_ICON_PNG) {
        let rgba_img = img.into_rgba8();
        let (width, height) = rgba_img.dimensions();
        return IconData {
            rgba: rgba_img.into_raw(),
            width,
            height,
        };
    }
    IconData {
        rgba: vec![0; 32 * 32 * 4],
        width: 32,
        height: 32,
    }
}

/// Stamps a crisp permanent UTX attribution bar onto exported RGBA screenshots.
pub fn stamp_screenshot_attribution(rgba: &mut [u8], width: usize, height: usize) {
    if width < 240 || height < 40 || rgba.len() < width * height * 4 {
        return;
    }
    let text = "UTX BY @DEAD14  |  100% FREE NON-COMMERCIAL  |  GITHUB.COM/DEAD14/UT-NDT-STUDIO";
    let glyph_w = 6usize;
    let glyph_h = 7usize;
    let pad_x = 8usize;
    let pad_y = 4usize;
    let box_w = (text.len() * glyph_w + pad_x * 2).min(width.saturating_sub(12));
    let box_h = glyph_h + pad_y * 2;
    let x0 = width.saturating_sub(box_w + 8);
    let y0 = height.saturating_sub(box_h + 4);

    for y in y0..(y0 + box_h).min(height) {
        for x in x0..(x0 + box_w).min(width) {
            let idx = (y * width + x) * 4;
            let (br, bg, bb, alpha) = if y == y0 {
                (38u32, 128u32, 235u32, 210u32)
            } else {
                (12u32, 15u32, 20u32, 205u32)
            };
            let inv = 255 - alpha;
            rgba[idx] = ((rgba[idx] as u32 * inv + br * alpha) / 255) as u8;
            rgba[idx + 1] = ((rgba[idx + 1] as u32 * inv + bg * alpha) / 255) as u8;
            rgba[idx + 2] = ((rgba[idx + 2] as u32 * inv + bb * alpha) / 255) as u8;
            rgba[idx + 3] = 255;
        }
    }

    let mut cx = x0 + pad_x;
    let cy = y0 + pad_y;
    for ch in text.chars() {
        if cx + glyph_w >= x0 + box_w {
            break;
        }
        let rows = glyph_5x7(ch);
        let (fr, fg, fb) = if ch == '|' {
            (72u8, 156u8, 245u8)
        } else {
            (218u8, 226u8, 238u8)
        };
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5usize {
                if (bits >> (4 - rx)) & 1 == 1 {
                    let px = cx + rx;
                    let py = cy + ry;
                    if px < width && py < height {
                        let idx = (py * width + px) * 4;
                        rgba[idx] = fr;
                        rgba[idx + 1] = fg;
                        rgba[idx + 2] = fb;
                        rgba[idx + 3] = 255;
                    }
                }
            }
        }
        cx += glyph_w;
    }
}

fn glyph_5x7(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        '0' => [
            0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '%' => [
            0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011,
        ],
        '@' => [
            0b01110, 0b10001, 0b10111, 0b10101, 0b10111, 0b10000, 0b01110,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
        '/' => [
            0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
        ],
        '|' => [
            0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        _ => [0; 7],
    }
}
