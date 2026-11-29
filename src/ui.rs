// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

use crate::branding::{
    authorship_fingerprint_ok, stamp_screenshot_attribution, APP_AUTHOR, APP_NAME, APP_REPO_SHORT,
    APP_REPO_URL, APP_VERSION, FOOTER_ATTRIBUTION, SESSION_GENERATOR_TAG, VIEWPORT_WATERMARK,
};
use crate::instrument_xt::{draw_digital_xt_pro, record_dac_point_from_gate1};
use crate::model::*;
use crate::paut::{
    compute_paut_frame, draw_omniscan_workspace, draw_paut_controls, run_pod_experiment, PautFrame,
};
use crate::physics::*;
use crate::viewer3d::draw_3d_viewport;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use std::time::Duration;

// Adobe Spectrum / Substance 3D Dark Carbon Palette
const STUDIO_CANVAS: Color32 = Color32::from_rgb(19, 21, 25);
const STUDIO_PANEL: Color32 = Color32::from_rgb(28, 31, 37);
const STUDIO_CARD: Color32 = Color32::from_rgb(36, 40, 48);
const STUDIO_HEADER: Color32 = Color32::from_rgb(23, 25, 30);
const STUDIO_BORDER: Color32 = Color32::from_rgb(51, 56, 68);
const STUDIO_ACCENT: Color32 = Color32::from_rgb(38, 128, 235);
const STUDIO_TEXT: Color32 = Color32::from_rgb(232, 236, 242);
const STUDIO_MUTED: Color32 = Color32::from_rgb(148, 156, 170);

const STEEL_2D: Color32 = Color32::from_rgb(122, 132, 144);
const WELD_2D: Color32 = Color32::from_rgb(162, 170, 182);
const UTX_LOGO_PNG: &[u8] = include_bytes!("../assets/utx_logo_white.png");

pub struct UtApp {
    pub state: SimState,
    pub logo_tex: Option<egui::TextureHandle>,
    pub peak_trace: Vec<f32>,
    pub frozen_frame: Option<SimFrame>,
    pub cached_strip: Vec<StripRow>,
    pub cached_tofd: Vec<TofdColumn>,
    pub cached_paut: PautFrame,
    pub strip_dirty: bool,
    pub defect_drag_start: Option<[f32; 2]>,
    pub screenshot_target: Option<std::path::PathBuf>,
    pub screenshot_frames: u32,
    pub screenshot_requested: bool,
    pub manual_screenshot_path: Option<std::path::PathBuf>,
}

impl UtApp {
    pub fn new(screenshot_target: Option<std::path::PathBuf>) -> Self {
        let state = SimState::default();
        let cached_strip = compute_strip_scan(&state, 160);
        let cached_tofd = compute_tofd_scan(&state, 120, 96);
        let cached_paut = compute_paut_frame(&state);
        Self {
            state,
            logo_tex: None,
            peak_trace: vec![0.0; ASCAN_SAMPLES],
            frozen_frame: None,
            cached_strip,
            cached_tofd,
            cached_paut,
            strip_dirty: false,
            defect_drag_start: None,
            screenshot_target,
            screenshot_frames: 0,
            screenshot_requested: false,
            manual_screenshot_path: None,
        }
    }

    fn ensure_logo_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if self.logo_tex.is_none() {
            if let Ok(img) = image::load_from_memory(UTX_LOGO_PNG) {
                let rgba = img.into_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.logo_tex = Some(ctx.load_texture(
                    "utx_brand_logo",
                    color_img,
                    egui::TextureOptions::LINEAR,
                ));
            }
        }
        self.logo_tex.as_ref().map(|t| t.id())
    }

    fn mark_dirty(&mut self) {
        self.strip_dirty = true;
    }

    fn apply_studio_theme(ctx: &egui::Context, theme: ThemeMode) {
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(6.0, 5.0);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
        style.spacing.slider_width = 108.0;
        style.spacing.scroll = egui::style::ScrollStyle::floating();

        let mut visuals = if theme == ThemeMode::Light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        visuals.override_text_color = Some(if theme == ThemeMode::Light {
            Color32::from_rgb(37, 48, 64)
        } else {
            Color32::from_rgb(224, 231, 240)
        });
        visuals.panel_fill = if theme == ThemeMode::Light {
            Color32::from_rgb(242, 245, 249)
        } else {
            STUDIO_PANEL
        };
        visuals.window_fill = visuals.panel_fill;
        visuals.extreme_bg_color = if theme == ThemeMode::Light {
            Color32::from_rgb(255, 255, 255)
        } else {
            Color32::from_rgb(14, 16, 20)
        };
        visuals.faint_bg_color = if theme == ThemeMode::Light {
            Color32::from_rgb(226, 232, 240)
        } else {
            STUDIO_CARD
        };
        visuals.selection.bg_fill = STUDIO_ACCENT;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, STUDIO_BORDER);
        visuals.widgets.inactive.bg_fill = if theme == ThemeMode::Light {
            Color32::from_rgb(226, 232, 240)
        } else {
            Color32::from_rgb(44, 48, 58)
        };
        visuals.widgets.inactive.weak_bg_fill = if theme == ThemeMode::Light {
            Color32::from_rgb(235, 239, 244)
        } else {
            Color32::from_rgb(38, 42, 50)
        };
        visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
        visuals.widgets.hovered.bg_fill = if theme == ThemeMode::Light {
            Color32::from_rgb(211, 224, 242)
        } else {
            Color32::from_rgb(58, 64, 78)
        };
        visuals.widgets.hovered.corner_radius = CornerRadius::same(5);
        visuals.widgets.active.bg_fill = STUDIO_ACCENT;
        visuals.widgets.active.corner_radius = CornerRadius::same(5);
        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.window_stroke = Stroke::new(1.0_f32, STUDIO_BORDER);
        style.visuals = visuals;
        ctx.set_style(style);
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        let shift = ctx.input(|i| i.modifiers.shift);
        let mut moved = false;

        if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            self.state.show_ut_set = !self.state.show_ut_set;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F3)) {
            self.state.damp_cap = !self.state.damp_cap;
            self.mark_dirty();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.state.freeze_ascan = !self.state.freeze_ascan;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F9) || i.key_pressed(egui::Key::F10)) {
            self.manual_screenshot_path = Some(std::path::PathBuf::from("ut_screenshot.png"));
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }

        let step_x = 1.2_f32;
        let step_y = 2.0_f32;
        let (xmin, xmax) = match self.state.cal_block {
            CalBlock::V1 => (-144.0, 144.0),
            CalBlock::V2 => (-23.0, 48.0),
            CalBlock::StepWedge => (-95.0, 95.0),
            CalBlock::CorrosionBlock => (-105.0, 105.0),
            _ => (-124.0, 124.0),
        };
        if ctx.input(|i| i.key_down(egui::Key::ArrowLeft)) {
            if shift {
                self.state.rx_x_mm = (self.state.rx_x_mm - step_x).clamp(-124.0, 124.0);
            } else if self.state.mode == SimMode::Tky {
                self.state.tky_probe_t = (self.state.tky_probe_t - 0.01).clamp(0.05, 0.95);
            } else {
                self.state.tx_x_mm = (self.state.tx_x_mm - step_x).clamp(xmin, xmax);
            }
            moved = true;
        }
        if ctx.input(|i| i.key_down(egui::Key::ArrowRight)) {
            if shift {
                self.state.rx_x_mm = (self.state.rx_x_mm + step_x).clamp(-124.0, 124.0);
            } else if self.state.mode == SimMode::Tky {
                self.state.tky_probe_t = (self.state.tky_probe_t + 0.01).clamp(0.05, 0.95);
            } else {
                self.state.tx_x_mm = (self.state.tx_x_mm + step_x).clamp(xmin, xmax);
            }
            moved = true;
        }
        if ctx.input(|i| i.key_down(egui::Key::ArrowUp)) {
            let circ = self.state.pipe_circumference_mm();
            self.state.scan_pos_mm = (self.state.scan_pos_mm - step_y).rem_euclid(circ);
            moved = true;
        }
        if ctx.input(|i| i.key_down(egui::Key::ArrowDown)) {
            let circ = self.state.pipe_circumference_mm();
            self.state.scan_pos_mm = (self.state.scan_pos_mm + step_y).rem_euclid(circ);
            moved = true;
        }

        if moved && !matches!(self.state.mode, SimMode::Manual | SimMode::Corrosion) {
            self.mark_dirty();
        }
    }
}

impl eframe::App for UtApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        Self::apply_studio_theme(ctx, self.state.theme);

        // Screenshot handler (`--screenshot` & F9/F10)
        let received_shot = ctx.input(|i| {
            i.raw.events.iter().rev().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(img) = received_shot {
            if let Some(target) = self.screenshot_target.take() {
                if let Some(parent) = target.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let _ = image::save_buffer(
                    &target,
                    img.as_raw(),
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            } else if let Some(target) = self.manual_screenshot_path.take() {
                let mut raw = img.as_raw().to_vec();
                stamp_screenshot_attribution(&mut raw, img.width(), img.height());
                let res = image::save_buffer(
                    &target,
                    &raw,
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                );
                self.state.status_notice = match res {
                    Ok(_) => format!("Saved screenshot to {}", target.display()),
                    Err(e) => format!("Screenshot failed: {e}"),
                };
            }
        }

        if self.screenshot_target.is_some() {
            self.screenshot_frames += 1;
            self.state.live_time_s += 1.0 / 60.0;
            ctx.request_repaint();
            if self.screenshot_frames >= 90 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            } else if self.screenshot_frames >= 180 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        } else if self.state.powered_on && !self.state.freeze_ascan {
            // CONTINUOUS 60 FPS LIVE A-SCAN OSCILLATION & PRF GRASS FLICKER!
            let dt = ctx.input(|i| i.stable_dt as f64).clamp(0.004, 0.05);
            self.state.live_time_s += dt;
            if self.state.mode == SimMode::Paut
                && self.state.paut.acquisition_running
                && !self.state.paut.data_complete
            {
                self.state.paut.scan_cursor_mm += self.state.advanced.scan_speed_mm_s * dt as f32;
                if self.state.paut.scan_cursor_mm >= self.state.paut.scan_end_mm {
                    self.state.paut.scan_cursor_mm = self.state.paut.scan_end_mm;
                    self.state.paut.data_complete = true;
                    self.state.paut.acquisition_running = false;
                    self.state.status_notice =
                        "Encoded PAUT acquisition complete — C-scan map ready".into();
                }
                self.strip_dirty = true;
            }
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        self.handle_keyboard(ctx);

        if self.strip_dirty {
            if self.state.mode == SimMode::Strip {
                self.cached_strip = compute_strip_scan(&self.state, 150);
            } else if self.state.mode == SimMode::Tofd {
                self.cached_tofd = compute_tofd_scan(&self.state, 115, 96);
            } else if self.state.mode == SimMode::Paut {
                self.cached_paut = compute_paut_frame(&self.state);
            }
            self.strip_dirty = false;
        }

        if self.peak_trace.len() != ASCAN_SAMPLES {
            self.peak_trace.resize(ASCAN_SAMPLES, 0.0);
        }

        let sim_frame = if self.state.freeze_ascan {
            self.frozen_frame
                .clone()
                .unwrap_or_else(|| simulate_at(&self.state, self.state.scan_pos_mm, true))
        } else {
            let f = simulate_at(&self.state, self.state.scan_pos_mm, true);
            if self.state.peak_memory {
                for (p, &v) in self.peak_trace.iter_mut().zip(f.waveform.iter()) {
                    *p = p.max(v.abs());
                }
            }
            self.frozen_frame = Some(f.clone());
            f
        };

        // Record live Corrosion / Thickness B-Scan points automatically when scanning with 0°/Dual probe!
        if (self.state.show_bscan_strip || self.state.mode == SimMode::Corrosion)
            && self.state.is_compression_probe()
            && !self.state.freeze_ascan
        {
            let meas_t = sim_frame
                .echo_to_echo_mm
                .unwrap_or(sim_frame.amp_gate_path_mm);
            if sim_frame.amp_gate_peak_pct > 2.0 && meas_t > 0.5 && meas_t < 120.0 {
                if let Some(existing) = self
                    .state
                    .bscan_trace
                    .iter_mut()
                    .find(|b| (b.x_mm - self.state.tx_x_mm).abs() < 1.2)
                {
                    existing.thickness_mm = meas_t;
                    existing.amp_pct = sim_frame.amp_gate_peak_pct;
                } else {
                    self.state.bscan_trace.push(BscanSample {
                        x_mm: self.state.tx_x_mm,
                        thickness_mm: meas_t,
                        amp_pct: sim_frame.amp_gate_peak_pct,
                    });
                    self.state.bscan_trace.sort_by(|a, b| {
                        a.x_mm
                            .partial_cmp(&b.x_mm)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                }
            }
        }

        if self.state.mode == SimMode::Rast {
            let ang = self.state.effective_angle_deg();
            for e in &sim_frame.echoes {
                if e.amp_pct >= 12.0 && e.sound_path_mm > 4.0 && e.sound_path_mm <= 150.0 {
                    let already = self.state.rast_marks.iter().rev().take(24).any(|m| {
                        (m.range_mm - e.sound_path_mm).abs() < 1.2
                            && (m.angle_deg - ang).abs() < 0.8
                    });
                    if !already {
                        self.state.rast_marks.push(RastMark {
                            range_mm: e.sound_path_mm,
                            angle_deg: ang,
                            amp_pct: e.amp_pct,
                        });
                        if self.state.rast_marks.len() > 900 {
                            self.state.rast_marks.remove(0);
                        }
                    }
                }
            }
        }

        // === 1. SLEEK ADOBE STUDIO TOP BAR ===
        let light = self.state.theme == ThemeMode::Light;
        let chrome = if light {
            Color32::from_rgb(250, 251, 253)
        } else {
            STUDIO_HEADER
        };
        let panel_fill = if light {
            Color32::from_rgb(242, 245, 249)
        } else {
            STUDIO_PANEL
        };
        let canvas_fill = if light {
            Color32::from_rgb(226, 232, 240)
        } else {
            STUDIO_CANVAS
        };
        let border = if light {
            Color32::from_rgb(185, 195, 208)
        } else {
            STUDIO_BORDER
        };
        egui::TopBottomPanel::top("studio_top_bar")
            .exact_height(42.0)
            .frame(
                egui::Frame::new()
                    .fill(chrome)
                    .stroke(Stroke::new(1.0_f32, border))
                    .inner_margin(egui::Margin::symmetric(10, 5)),
            )
            .show(ctx, |ui| {
                self.draw_application_header(ui, ctx);
            });

        // === 2. CLEAN STATUS & TELEMETRY FOOTER ===
        egui::TopBottomPanel::bottom("studio_footer")
            .exact_height(26.0)
            .frame(
                egui::Frame::new()
                    .fill(chrome)
                    .stroke(Stroke::new(1.0_f32, border))
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show(ctx, |ui| {
                self.draw_status_footer(ui, &sim_frame);
            });

        // === 3. LEFT VECTOR ICON RAIL ===
        egui::SidePanel::left("studio_icon_rail")
            .exact_width(76.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(chrome)
                    .stroke(Stroke::new(1.0_f32, border))
                    .inner_margin(egui::Margin::symmetric(5, 8)),
            )
            .show(ctx, |ui| {
                self.draw_left_icon_rail(ui);
            });

        // === 4. COLLAPSIBLE LEFT ENGINEERING INSPECTOR DRAWER ===
        if self.state.left_drawer != LeftDrawerTab::None {
            let drawer_width = if self.state.left_drawer == LeftDrawerTab::Instructor {
                334.0
            } else {
                302.0
            };
            egui::SidePanel::left("studio_left_drawer")
                .exact_width(drawer_width)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(panel_fill)
                        .stroke(Stroke::new(1.0_f32, border))
                        .inner_margin(egui::Margin::same(9)),
                )
                .show(ctx, |ui| {
                    self.draw_left_inspector_drawer(ui, &sim_frame);
                });
        }

        // === 5. RIGHT INSTRUMENT / PAUT CONFIGURATION DOCK ===
        if self.state.mode == SimMode::Paut {
            egui::SidePanel::right("studio_right_paut_dock")
                .exact_width(326.0)
                .resizable(true)
                .frame(
                    egui::Frame::new()
                        .fill(panel_fill)
                        .stroke(Stroke::new(1.0_f32, border))
                        .inner_margin(egui::Margin::same(10)),
                )
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if draw_paut_controls(ui, &mut self.state) {
                            self.strip_dirty = true;
                        }
                    });
                });
        } else if self.state.show_ut_set {
            egui::SidePanel::right("studio_right_xt_dock")
                .exact_width(396.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(panel_fill)
                        .stroke(Stroke::new(1.0_f32, border))
                        .inner_margin(egui::Margin::same(7)),
                )
                .show(ctx, |ui| {
                    self.draw_right_xt_dock(ui, &sim_frame);
                });
        }

        // === 6. CENTER 3D + 2D ENGINEERING VIEWPORT ===
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(canvas_fill)
                    .inner_margin(egui::Margin::same(4)),
            )
            .show(ctx, |ui| {
                if self.state.mode == SimMode::Paut {
                    if draw_omniscan_workspace(ui, &mut self.state, &self.cached_paut) {
                        self.strip_dirty = true;
                    }
                } else if self.state.mode == SimMode::Tky {
                    self.draw_tky_workspace(ui);
                } else {
                    self.draw_calibration_banner(ui);
                    self.draw_center_viewport(ui, &sim_frame);
                }
            });

        if self.state.show_size_tool {
            self.draw_sizing_window(ctx, &sim_frame);
        }
        if self.state.show_help {
            self.draw_help_window(ctx);
        }
        if self.state.show_about {
            self.draw_about_window(ctx);
        }
    }
}

impl UtApp {
    fn draw_application_header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let logo_id = self.ensure_logo_texture(ctx);
        ui.horizontal(|ui| {
            let (brand_rect, brand_resp) =
                ui.allocate_exact_size(Vec2::new(76.0, 30.0), Sense::click());
            let p = ui.painter();
            let tile = Rect::from_min_size(brand_rect.min, Vec2::splat(30.0));
            p.rect_filled(tile, CornerRadius::same(7), Color32::from_rgb(11, 22, 38));
            if let Some(texture) = logo_id {
                p.image(
                    texture,
                    tile.shrink(4.0),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            p.text(
                Pos2::new(tile.right() + 7.0, brand_rect.center().y),
                Align2::LEFT_CENTER,
                "UTX",
                FontId::proportional(16.0),
                ui.visuals().text_color(),
            );
            if brand_resp
                .on_hover_text("Project, files, help and About UTX")
                .clicked()
            {
                self.state.left_drawer = LeftDrawerTab::Project;
            }

            ui.spacing_mut().item_spacing.x = 2.0;
            ui.menu_button("File", |ui| {
                if ui.button("Project panel").clicked() {
                    self.state.left_drawer = LeftDrawerTab::Project;
                    ui.close_menu();
                }
                if ui.button("Save session…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("UTX Session", &["utx", "utsim", "json"])
                        .set_file_name("session.utx")
                        .save_file()
                    {
                        self.state._generator = SESSION_GENERATOR_TAG.to_string();
                        match serde_json::to_string_pretty(&self.state)
                            .map_err(|error| error.to_string())
                            .and_then(|json| {
                                std::fs::write(&path, json).map_err(|error| error.to_string())
                            }) {
                            Ok(()) => {
                                self.state.status_notice = format!("Saved {}", path.display())
                            }
                            Err(error) => self.state.status_notice = error,
                        }
                    }
                    ui.close_menu();
                }
                if ui.button("Open session…").clicked() {
                    self.state.left_drawer = LeftDrawerTab::Project;
                    self.state.status_notice =
                        "Open the Project panel to load UTX, JSON, or legacy UTman sessions."
                            .into();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Capture screenshot (F10)").clicked() {
                    self.manual_screenshot_path =
                        Some(std::path::PathBuf::from("utx_screenshot.png"));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                        egui::UserData::default(),
                    ));
                    ui.close_menu();
                }
                if ui.button("Exit").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if ui.button("Reset calibration").clicked() {
                    self.state.auto_cal = AutoCalState::default();
                    self.state.dac_enabled = false;
                    self.state.dac_points.clear();
                    self.state.status_notice =
                        "Calibration profile reset. Recalibrate before evaluating indications."
                            .into();
                    self.mark_dirty();
                    ui.close_menu();
                }
                if ui.button("Clear scan memory").clicked() {
                    self.state.bscan_trace.clear();
                    self.state.rast_marks.clear();
                    self.peak_trace.fill(0.0);
                    self.state.status_notice = "Scan and peak memory cleared.".into();
                    ui.close_menu();
                }
                if ui.button("Restore default workspace").clicked() {
                    let theme = self.state.theme;
                    self.state = SimState::default();
                    self.state.theme = theme;
                    self.frozen_frame = None;
                    self.peak_trace.fill(0.0);
                    self.mark_dirty();
                    ui.close_menu();
                }
            });
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.state.show_ut_set, "Instrument dock");
                ui.checkbox(&mut self.state.show_beam, "Sound beam");
                ui.checkbox(&mut self.state.show_3d_wireframe, "Wireframe");
                ui.separator();
                ui.selectable_value(
                    &mut self.state.viewport_layout,
                    ViewportLayout::Split3d2d,
                    "3D + 2D split",
                );
                ui.selectable_value(
                    &mut self.state.viewport_layout,
                    ViewportLayout::Full3d,
                    "3D only",
                );
                ui.selectable_value(
                    &mut self.state.viewport_layout,
                    ViewportLayout::Full2d,
                    "2D only",
                );
                ui.separator();
                ui.selectable_value(&mut self.state.theme, ThemeMode::Dark, "Dark theme");
                ui.selectable_value(&mut self.state.theme, ThemeMode::Light, "Light theme");
            });
            ui.menu_button("Workspace", |ui| {
                if ui.button("Conventional UT").clicked() {
                    self.state.mode = SimMode::Manual;
                    self.state.cal_block = CalBlock::None;
                    self.mark_dirty();
                    ui.close_menu();
                }
                if ui.button("Calibration bench").clicked() {
                    self.state.begin_manual_calibration();
                    self.state.left_drawer = LeftDrawerTab::TrainingGuide;
                    self.mark_dirty();
                    ui.close_menu();
                }
                if ui.button("PAUT / OmniScan").clicked() {
                    self.state.setup_training_stage(7);
                    self.mark_dirty();
                    ui.close_menu();
                }
                if ui.button("TOFD").clicked() {
                    self.state.mode = SimMode::Tofd;
                    self.state.cal_block = CalBlock::None;
                    self.mark_dirty();
                    ui.close_menu();
                }
                if ui.button("Encoded AUT").clicked() {
                    self.state.mode = SimMode::Strip;
                    self.state.cal_block = CalBlock::None;
                    self.mark_dirty();
                    ui.close_menu();
                }
                if ui.button("Instructor challenge").clicked() {
                    self.state.setup_training_stage(8);
                    self.mark_dirty();
                    ui.close_menu();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("UTX guide & physics").clicked() {
                    self.state.show_help = true;
                    ui.close_menu();
                }
                if ui.button("License & attribution").clicked() {
                    self.state.show_about = true;
                    ui.close_menu();
                }
                if ui.button("About UTX").clicked() {
                    self.state.show_about = true;
                    ui.close_menu();
                }
            });

            ui.separator();
            let workspace = if self.state.mode == SimMode::Paut {
                "PAUT / OmniScan Workspace"
            } else if self.state.mode == SimMode::Tofd {
                "TOFD Inspection"
            } else if self.state.mode == SimMode::Strip {
                "Encoded AUT"
            } else if self.state.mode == SimMode::Corrosion {
                "Thickness & Corrosion"
            } else if self.state.cal_block != CalBlock::None {
                "Calibration Bench"
            } else if self.state.challenge.active {
                "Blind Defect Challenge"
            } else if self.state.left_drawer == LeftDrawerTab::Instructor {
                "Instructor Defect Builder"
            } else {
                "Conventional UT Inspection"
            };
            ui.label(egui::RichText::new(workspace).strong().size(12.0));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let theme_label = if self.state.theme == ThemeMode::Light {
                    "Light"
                } else {
                    "Dark"
                };
                if ui.button(theme_label).clicked() {
                    self.state.theme = if self.state.theme == ThemeMode::Light {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                }
                if self.state.mode != SimMode::Paut {
                    ui.checkbox(&mut self.state.show_ut_set, "Instrument");
                }
                if ui
                    .button(format!("Couplant · {}", self.state.couplant.short_label()))
                    .clicked()
                {
                    self.state.couplant = match self.state.couplant {
                        CouplantType::Ultragel => CouplantType::Glycerin,
                        CouplantType::Glycerin => CouplantType::NoneAir,
                        _ => CouplantType::Ultragel,
                    };
                    self.mark_dirty();
                }
                if self.state.mode == SimMode::Manual && self.state.cal_block == CalBlock::None {
                    if self.state.calibration_is_valid() {
                        ui.colored_label(Color32::from_rgb(64, 205, 118), "● CAL VALID");
                    } else {
                        if ui
                            .add(
                                egui::Button::new("Auto Cal").fill(Color32::from_rgb(194, 112, 22)),
                            )
                            .clicked()
                        {
                            self.state.auto_calibrate_probe();
                            self.mark_dirty();
                        }
                        ui.colored_label(Color32::from_rgb(244, 154, 54), "● CAL REQUIRED");
                    }
                }
            });
        });
    }

    #[allow(dead_code)]
    fn draw_top_studio_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let logo_id = self.ensure_logo_texture(ctx);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

            // Official UTX Ultrasonic Wave-Sphere Brand Emblem + Wordmark (clickable -> About UTX)
            let (brand_rect, brand_resp) =
                ui.allocate_exact_size(Vec2::new(72.0, 28.0), Sense::click());
            let bp = ui.painter();
            let tile = Rect::from_min_size(brand_rect.min, Vec2::new(28.0, 28.0));
            bp.rect_filled(tile, CornerRadius::same(6), Color32::from_rgb(15, 22, 34));
            bp.rect_stroke(
                tile,
                CornerRadius::same(6),
                Stroke::new(
                    1.3_f32,
                    if brand_resp.hovered() {
                        Color32::from_rgb(110, 195, 255)
                    } else {
                        STUDIO_ACCENT
                    },
                ),
                StrokeKind::Inside,
            );
            if let Some(tid) = logo_id {
                bp.image(
                    tid,
                    tile.shrink(3.5),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            bp.text(
                Pos2::new(tile.right() + 6.0, brand_rect.center().y),
                Align2::LEFT_CENTER,
                "UTX",
                FontId::proportional(15.0),
                ui.visuals().text_color(),
            );
            if brand_resp.on_hover_text("About UTX").clicked() {
                self.state.show_about = true;
            }

            ui.menu_button("File", |ui| {
                if ui.button("Save Session (.utx)...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("UTX Session", &["utx", "utsim", "json"])
                        .set_file_name("session.utx")
                        .save_file()
                    {
                        self.state._generator = SESSION_GENERATOR_TAG.to_string();
                        if let Ok(s) = serde_json::to_string_pretty(&self.state) {
                            let _ = std::fs::write(&path, s);
                            self.state.status_notice = format!("Saved {}", path.display());
                        }
                    }
                    ui.close_menu();
                }
                if ui.button("Load Session / .UTman...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("UT Files", &["utx", "utsim", "json", "UTman", "utman"])
                        .pick_file()
                    {
                        let ext = path
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_lowercase();
                        let res = if ext == "utman" {
                            self.state.import_legacy_utman(&path)
                        } else {
                            std::fs::read_to_string(&path)
                                .map_err(|e| e.to_string())
                                .and_then(|s| {
                                    serde_json::from_str::<SimState>(&s).map_err(|e| e.to_string())
                                })
                                .map(|st| self.state = st)
                        };
                        if let Err(e) = res {
                            self.state.status_notice = e;
                        }
                        self.mark_dirty();
                    }
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Save Screenshot (F10)...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PNG Image", &["png"])
                        .set_file_name("utx_screenshot.png")
                        .save_file()
                    {
                        self.manual_screenshot_path = Some(path);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                            egui::UserData::default(),
                        ));
                    }
                    ui.close_menu();
                }
                if ui.button("Exit").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.menu_button("Guided Labs", |ui| {
                for (st, title) in [
                    (1, "Lab 1: 0° Straight-Beam Calibration (Step Wedge)"),
                    (2, "Lab 2: IIW Type 1 / V1 — Index, Angle & Shear Range"),
                    (3, "Lab 3: V2 (SS 304) — Snell's Law & Miniature Probe Cal"),
                    (4, "Lab 4: ASME Sec V — Build DAC & TCG Curve"),
                    (5, "Lab 5: UT Thickness, Corrosion Pitting & Echo-to-Echo"),
                    (6, "Lab 6: 3D Pipe Weld Inspection vs DAC"),
                    (7, "Lab 7: OmniScan X3 PAUT — A/B/C/S & TFM"),
                ] {
                    if ui.button(title).clicked() {
                        self.state.setup_training_stage(st);
                        self.mark_dirty();
                        ui.close_menu();
                    }
                }
            });

            ui.menu_button("Help", |ui| {
                if ui.button("EPOCH XT Guide & Physics Formulas").clicked() {
                    self.state.show_help = true;
                    ui.close_menu();
                }
                if ui.button("About UTX").clicked() {
                    self.state.show_about = true;
                    ui.close_menu();
                }
            });

            ui.separator();

            // Modern Segmented Workspace Switcher
            egui::Frame::new()
                .fill(Color32::from_rgb(15, 17, 21))
                .stroke(Stroke::new(1.0_f32, STUDIO_BORDER))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                    let is_cal = self.state.cal_block != CalBlock::None
                        && self.state.cal_block != CalBlock::CorrosionBlock;
                    let is_weld = self.state.cal_block == CalBlock::None
                        && self.state.mode == SimMode::Manual;
                    let is_corr = self.state.mode == SimMode::Corrosion
                        || self.state.cal_block == CalBlock::CorrosionBlock;

                    if Self::seg_pill(ui, "Calibration", is_cal) {
                        self.state.mode = SimMode::Manual;
                        if self.state.cal_block == CalBlock::None
                            || self.state.cal_block == CalBlock::CorrosionBlock
                        {
                            self.state.cal_block = CalBlock::V1;
                            self.state.tx_x_mm = 50.0;
                            self.state.range_mm = 250.0;
                        }
                        self.mark_dirty();
                    }
                    if Self::seg_pill(ui, "3D Weld UT", is_weld) {
                        self.state.mode = SimMode::Manual;
                        self.state.cal_block = CalBlock::None;
                        if self.state.specimen_3d == Specimen3D::PipeSeamless {
                            self.state.specimen_3d = Specimen3D::PipeWeld;
                        }
                        self.mark_dirty();
                    }
                    if Self::seg_pill(ui, "Thickness & Corrosion", is_corr) {
                        self.state.setup_training_stage(5);
                        self.state.left_drawer = LeftDrawerTab::DefectAndCorrosion;
                        self.mark_dirty();
                    }
                    if Self::seg_pill(ui, "TOFD", self.state.mode == SimMode::Tofd) {
                        self.state.mode = SimMode::Tofd;
                        self.state.cal_block = CalBlock::None;
                        let half = self.state.tofd_optimal_pcs_mm() * 0.5;
                        self.state.tx_x_mm = -half;
                        self.state.rx_x_mm = half;
                        self.state.viewport_layout = ViewportLayout::Full2d;
                        self.mark_dirty();
                    }
                    if Self::seg_pill(ui, "AUT Strip", self.state.mode == SimMode::Strip) {
                        self.state.mode = SimMode::Strip;
                        self.state.cal_block = CalBlock::None;
                        self.state.viewport_layout = ViewportLayout::Full2d;
                        self.mark_dirty();
                    }
                    if Self::seg_pill(ui, "PAUT X3", self.state.mode == SimMode::Paut) {
                        self.state.setup_training_stage(7);
                        self.mark_dirty();
                    }
                });

            // Right-aligned live Couplant Pill + Viewport Switcher
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let theme_text = if self.state.theme == ThemeMode::Light {
                    "☀ Light"
                } else {
                    "◐ Dark"
                };
                if ui.button(theme_text).clicked() {
                    self.state.theme = if self.state.theme == ThemeMode::Light {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                }
                if self.state.mode != SimMode::Paut {
                    ui.checkbox(&mut self.state.show_ut_set, "EPOCH XT");
                } else {
                    ui.label(egui::RichText::new("OmniScan X3 • PAUT").strong());
                }

                egui::Frame::new()
                    .fill(Color32::from_rgb(15, 17, 21))
                    .stroke(Stroke::new(1.0_f32, STUDIO_BORDER))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(2))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        for (vl, short) in [
                            (ViewportLayout::Full2d, "2D"),
                            (ViewportLayout::Full3d, "3D"),
                            (ViewportLayout::Split3d2d, "3D+2D"),
                        ] {
                            if Self::seg_pill(ui, short, self.state.viewport_layout == vl) {
                                self.state.viewport_layout = vl;
                            }
                        }
                    });

                // Interactive Couplant Status Pill!
                let is_dry = self.state.couplant == CouplantType::NoneAir;
                let coup_bg = if is_dry {
                    Color32::from_rgb(138, 26, 32)
                } else {
                    Color32::from_rgb(22, 68, 84)
                };
                let coup_btn = egui::Button::new(
                    egui::RichText::new(format!("Couplant: {}", self.state.couplant.short_label()))
                        .size(10.5)
                        .color(Color32::WHITE)
                        .strong(),
                )
                .fill(coup_bg)
                .corner_radius(CornerRadius::same(12));
                if ui
                    .add(coup_btn)
                    .on_hover_text("Click to toggle Couplant (Ultragel / Glycerin / Dry Air Gap)")
                    .clicked()
                {
                    self.state.couplant = match self.state.couplant {
                        CouplantType::Ultragel => CouplantType::NoneAir,
                        CouplantType::NoneAir => CouplantType::Glycerin,
                        _ => CouplantType::Ultragel,
                    };
                    self.mark_dirty();
                }
            });
        });
    }

    fn seg_pill(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
        let btn = egui::Button::new(
            egui::RichText::new(label)
                .size(11.0)
                .color(if active { Color32::WHITE } else { STUDIO_MUTED })
                .strong(),
        )
        .fill(if active {
            STUDIO_ACCENT
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(4));
        ui.add(btn).clicked()
    }

    fn draw_calibration_banner(&mut self, ui: &mut egui::Ui) {
        if !matches!(self.state.mode, SimMode::Manual | SimMode::Corrosion)
            || self.state.cal_block != CalBlock::None
            || self.state.calibration_is_valid()
        {
            return;
        }
        let light = self.state.theme == ThemeMode::Light;
        egui::Frame::new()
            .fill(if light {
                Color32::from_rgb(255, 242, 218)
            } else {
                Color32::from_rgb(67, 43, 20)
            })
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(228, 145, 44)))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("⚠ Calibration required")
                            .strong()
                            .color(Color32::from_rgb(238, 153, 46)),
                    );
                    ui.label(self.state.calibration_requirement());
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Manual Calibration").clicked() {
                        self.state.begin_manual_calibration();
                        self.state.left_drawer = LeftDrawerTab::TrainingGuide;
                        self.mark_dirty();
                    }
                    if ui.button("Auto Cal Probe").clicked() {
                        self.state.auto_calibrate_probe();
                        self.mark_dirty();
                    }
                    if ui.button("Auto Cal + DAC").clicked() {
                        self.state.auto_calibrate_all();
                        self.mark_dirty();
                    }
                });
            });
        ui.add_space(4.0);
    }

    fn draw_left_icon_rail(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = Vec2::new(0.0, 5.0);
        ui.vertical_centered(|ui| {
            if Self::module_rail_tile(
                ui,
                "UT",
                "Inspect",
                self.state.mode == SimMode::Manual && self.state.cal_block == CalBlock::None,
            ) {
                self.state.mode = SimMode::Manual;
                self.state.cal_block = CalBlock::None;
                self.mark_dirty();
            }
            if Self::module_rail_tile(
                ui,
                "CAL",
                "Calibrate",
                self.state.cal_block != CalBlock::None,
            ) {
                self.state.begin_manual_calibration();
                self.state.left_drawer = LeftDrawerTab::TrainingGuide;
                self.mark_dirty();
            }
            if Self::module_rail_tile(ui, "PA", "PAUT", self.state.mode == SimMode::Paut) {
                self.state.setup_training_stage(7);
                self.mark_dirty();
            }
            if Self::module_rail_tile(ui, "AUT", "Encoded AUT", self.state.mode == SimMode::Strip) {
                self.state.mode = SimMode::Strip;
                self.state.cal_block = CalBlock::None;
                self.state.viewport_layout = ViewportLayout::Full2d;
                self.mark_dirty();
            }
            if Self::module_rail_tile(ui, "TFD", "TOFD", self.state.mode == SimMode::Tofd) {
                self.state.mode = SimMode::Tofd;
                self.state.cal_block = CalBlock::None;
                let half = self.state.tofd_optimal_pcs_mm() * 0.5;
                self.state.tx_x_mm = -half;
                self.state.rx_x_mm = half;
                self.state.viewport_layout = ViewportLayout::Full2d;
                self.mark_dirty();
            }
            if Self::module_rail_tile(
                ui,
                "COR",
                "Corrosion",
                self.state.mode == SimMode::Corrosion,
            ) {
                self.state.setup_training_stage(5);
                self.state.left_drawer = LeftDrawerTab::DefectAndCorrosion;
                self.mark_dirty();
            }
            if Self::module_rail_tile(
                ui,
                "EDU",
                "Instructor",
                self.state.left_drawer == LeftDrawerTab::Instructor,
            ) {
                if !self.state.challenge.active {
                    self.state.challenge.role = TrainingRole::Instructor;
                }
                self.state.mode = SimMode::Manual;
                self.state.cal_block = CalBlock::None;
                self.state.left_drawer = LeftDrawerTab::Instructor;
            }

            ui.add_space(3.0);
            ui.separator();
            ui.add_space(2.0);

            for (tab, title, icon) in [
                (LeftDrawerTab::ProbeAndWedge, "Probes", 1),
                (LeftDrawerTab::SpecimenAndMaterial, "Material", 2),
                (LeftDrawerTab::TrainingGuide, "Labs", 4),
                (LeftDrawerTab::AdvancedPhysics, "Physics", 10),
            ] {
                let active = self.state.left_drawer == tab;
                if Self::vector_rail_tile(ui, title, active, icon) {
                    self.state.left_drawer = if active { LeftDrawerTab::None } else { tab };
                }
            }
            if !(self.state.challenge.active && self.state.challenge.role == TrainingRole::Student)
            {
                let active = self.state.left_drawer == LeftDrawerTab::DefectAndCorrosion;
                if Self::vector_rail_tile(ui, "Defects", active, 3) {
                    self.state.left_drawer = if active {
                        LeftDrawerTab::None
                    } else {
                        LeftDrawerTab::DefectAndCorrosion
                    };
                }
            }
            ui.add_space(2.0);
            ui.separator();
            if Self::vector_rail_tile(ui, "Beam", self.state.show_beam, 5) {
                self.state.show_beam = !self.state.show_beam;
            }
            if Self::vector_rail_tile(ui, "Flip", self.state.probe_dir_right, 6) {
                self.state.probe_dir_right = !self.state.probe_dir_right;
                self.mark_dirty();
            }
            if !(self.state.challenge.active && self.state.challenge.role == TrainingRole::Student)
                && Self::vector_rail_tile(ui, "Blind", self.state.hide_defects, 8)
            {
                self.state.hide_defects = !self.state.hide_defects;
            }
            if Self::vector_rail_tile(ui, "6dB", self.state.show_size_tool, 9) {
                self.state.show_size_tool = !self.state.show_size_tool;
            }
        });
    }

    fn module_rail_tile(ui: &mut egui::Ui, code: &str, label: &str, active: bool) -> bool {
        let fill = if active {
            Color32::from_rgb(32, 104, 196)
        } else if ui.visuals().dark_mode {
            Color32::from_rgb(29, 33, 41)
        } else {
            Color32::from_rgb(232, 237, 244)
        };
        let response = ui.add_sized(
            [62.0, 40.0],
            egui::Button::new(
                egui::RichText::new(code)
                    .size(11.0)
                    .strong()
                    .color(if active {
                        Color32::WHITE
                    } else {
                        ui.visuals().text_color()
                    }),
            )
            .fill(fill)
            .corner_radius(CornerRadius::same(7)),
        );
        response.on_hover_text(label).clicked()
    }

    fn vector_rail_tile(ui: &mut egui::Ui, label: &str, active: bool, icon_kind: u8) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 42.0), Sense::click());
        let p = ui.painter();
        let bg = if active {
            Color32::from_rgb(30, 74, 138)
        } else if resp.hovered() {
            Color32::from_rgb(40, 45, 56)
        } else {
            Color32::from_rgb(28, 31, 38)
        };
        p.rect(
            rect,
            CornerRadius::same(7),
            bg,
            Stroke::new(
                if active { 1.4_f32 } else { 1.0_f32 },
                if active { STUDIO_ACCENT } else { STUDIO_BORDER },
            ),
            StrokeKind::Inside,
        );
        if active {
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(rect.left(), rect.top() + 8.0),
                    Vec2::new(3.0, rect.height() - 16.0),
                ),
                CornerRadius::same(2),
                Color32::from_rgb(95, 190, 255),
            );
        }

        let ic = Pos2::new(rect.center().x, rect.top() + 14.5);
        let fg = if active {
            Color32::WHITE
        } else {
            Color32::from_rgb(175, 190, 212)
        };
        let st = Stroke::new(1.5_f32, fg);

        // Crisp custom vector icons!
        match icon_kind {
            1 => {
                // Probe + angled wedge icon
                p.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(ic.x - 8.0, ic.y + 5.0),
                        Pos2::new(ic.x - 8.0, ic.y - 3.0),
                        Pos2::new(ic.x + 8.0, ic.y + 1.0),
                        Pos2::new(ic.x + 8.0, ic.y + 5.0),
                    ],
                    Color32::TRANSPARENT,
                    st,
                ));
                p.line_segment(
                    [
                        Pos2::new(ic.x - 2.0, ic.y - 2.0),
                        Pos2::new(ic.x + 3.0, ic.y - 7.0),
                    ],
                    st,
                );
            }
            2 => {
                // 3D Pipe / Material cube icon
                p.circle_stroke(ic, 6.5, st);
                p.circle_stroke(ic, 3.2, Stroke::new(1.1_f32, fg));
            }
            3 => {
                // Defect / Corrosion jagged wave icon
                p.line_segment(
                    [
                        Pos2::new(ic.x - 7.0, ic.y + 3.0),
                        Pos2::new(ic.x - 2.0, ic.y - 4.0),
                    ],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x - 2.0, ic.y - 4.0),
                        Pos2::new(ic.x + 2.0, ic.y + 2.0),
                    ],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x + 2.0, ic.y + 2.0),
                        Pos2::new(ic.x + 7.0, ic.y - 5.0),
                    ],
                    st,
                );
            }
            4 => {
                // Checklist / Lab icon
                p.rect_stroke(
                    Rect::from_center_size(ic, Vec2::new(12.0, 12.0)),
                    CornerRadius::same(2),
                    st,
                    StrokeKind::Inside,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x - 3.5, ic.y),
                        Pos2::new(ic.x - 1.0, ic.y + 3.0),
                    ],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x - 1.0, ic.y + 3.0),
                        Pos2::new(ic.x + 4.0, ic.y - 3.0),
                    ],
                    st,
                );
            }
            5 => {
                // Ultrasonic beam fan icon
                p.line_segment(
                    [
                        Pos2::new(ic.x - 6.0, ic.y - 5.0),
                        Pos2::new(ic.x + 6.0, ic.y + 5.0),
                    ],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x - 6.0, ic.y - 5.0),
                        Pos2::new(ic.x + 1.0, ic.y + 6.0),
                    ],
                    Stroke::new(1.0_f32, fg),
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x - 6.0, ic.y - 5.0),
                        Pos2::new(ic.x + 7.0, ic.y),
                    ],
                    Stroke::new(1.0_f32, fg),
                );
            }
            6 => {
                // Left/Right flip arrows
                p.line_segment(
                    [Pos2::new(ic.x - 7.0, ic.y), Pos2::new(ic.x + 7.0, ic.y)],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x + 3.0, ic.y - 3.5),
                        Pos2::new(ic.x + 7.0, ic.y),
                    ],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x + 3.0, ic.y + 3.5),
                        Pos2::new(ic.x + 7.0, ic.y),
                    ],
                    st,
                );
            }
            7 => {
                // B-scan profile bars
                for k in -2..=2 {
                    let x = ic.x + k as f32 * 3.2;
                    let h = 3.0 + ((k * k) as f32) * 1.1;
                    p.line_segment([Pos2::new(x, ic.y + 5.0), Pos2::new(x, ic.y + 5.0 - h)], st);
                }
            }
            8 => {
                // Eye / Blind Exam icon
                p.circle_stroke(ic, 5.5, st);
                if !active {
                    p.circle_filled(ic, 2.0, fg);
                } else {
                    p.line_segment(
                        [
                            Pos2::new(ic.x - 6.0, ic.y - 5.0),
                            Pos2::new(ic.x + 6.0, ic.y + 5.0),
                        ],
                        st,
                    );
                }
            }
            _ => {
                p.line_segment(
                    [
                        Pos2::new(ic.x - 6.0, ic.y + 3.0),
                        Pos2::new(ic.x + 6.0, ic.y + 3.0),
                    ],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x - 6.0, ic.y),
                        Pos2::new(ic.x - 6.0, ic.y + 6.0),
                    ],
                    st,
                );
                p.line_segment(
                    [
                        Pos2::new(ic.x + 6.0, ic.y),
                        Pos2::new(ic.x + 6.0, ic.y + 6.0),
                    ],
                    st,
                );
            }
        }

        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 7.5),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(8.8),
            if active { Color32::WHITE } else { STUDIO_MUTED },
        );
        resp.clicked()
    }

    fn section_card<R>(
        ui: &mut egui::Ui,
        title: &str,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        let light = !ui.visuals().dark_mode;
        egui::Frame::new()
            .fill(if light { Color32::WHITE } else { STUDIO_CARD })
            .stroke(Stroke::new(
                1.0_f32,
                if light {
                    Color32::from_rgb(199, 208, 220)
                } else {
                    STUDIO_BORDER
                },
            ))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(title)
                        .color(if light {
                            Color32::from_rgb(24, 105, 184)
                        } else {
                            Color32::from_rgb(135, 198, 255)
                        })
                        .size(10.5)
                        .strong(),
                );
                ui.add_space(3.0);
                add_contents(ui)
            })
            .inner
    }

    fn draw_left_inspector_drawer(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        let mut dirty = false;
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
            match self.state.left_drawer {
                LeftDrawerTab::Project => {
                    Self::section_card(ui, "PROJECT & WORKSPACE", |ui| {
                        ui.label("Session files, capture, documentation and application settings.");
                        if ui.button("Save UTX session…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("UTX Session", &["utx", "utsim", "json"])
                                .set_file_name("session.utx")
                                .save_file()
                            {
                                self.state._generator = SESSION_GENERATOR_TAG.to_string();
                                match serde_json::to_string_pretty(&self.state)
                                    .map_err(|e| e.to_string())
                                    .and_then(|json| {
                                        std::fs::write(&path, json).map_err(|e| e.to_string())
                                    }) {
                                    Ok(()) => {
                                        self.state.status_notice =
                                            format!("Saved {}", path.display())
                                    }
                                    Err(error) => self.state.status_notice = error,
                                }
                            }
                        }
                        if ui.button("Open UTX / UTman session…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter(
                                    "UT Files",
                                    &["utx", "utsim", "json", "UTman", "utman"],
                                )
                                .pick_file()
                            {
                                let extension = path
                                    .extension()
                                    .and_then(|value| value.to_str())
                                    .unwrap_or_default()
                                    .to_lowercase();
                                let result = if extension == "utman" {
                                    self.state.import_legacy_utman(&path)
                                } else {
                                    std::fs::read_to_string(&path)
                                        .map_err(|e| e.to_string())
                                        .and_then(|json| {
                                            serde_json::from_str::<SimState>(&json)
                                                .map_err(|e| e.to_string())
                                        })
                                        .map(|state| self.state = state)
                                };
                                if let Err(error) = result {
                                    self.state.status_notice = error;
                                }
                                dirty = true;
                            }
                        }
                        if ui.button("Save screenshot…").clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("PNG Image", &["png"])
                                .set_file_name("utx_screenshot.png")
                                .save_file()
                            {
                                self.manual_screenshot_path = Some(path);
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(
                                    egui::UserData::default(),
                                ));
                            }
                        }
                    });
                    ui.add_space(6.0);
                    Self::section_card(ui, "HELP", |ui| {
                        if ui.button("EPOCH XT guide & physics formulas").clicked() {
                            self.state.show_help = true;
                        }
                        if ui.button("About UTX").clicked() {
                            self.state.show_about = true;
                        }
                        ui.separator();
                        ui.label("Workspace navigation is on the left rail. Click the UTX logo to return here.");
                    });
                }
                LeftDrawerTab::ProbeAndWedge => {
                    Self::section_card(ui, "OLYMPUS TRANSDUCER CATALOG", |ui| {
                        egui::ComboBox::from_id_salt("probe_catalog_combo")
                            .selected_text(self.state.probe_id.label())
                            .width(248.0)
                            .show_ui(ui, |ui| {
                                for pr in ProbeCatalogId::all_presets() {
                                    if ui
                                        .selectable_label(self.state.probe_id == pr, pr.label())
                                        .clicked()
                                    {
                                        self.state.apply_probe_preset(pr);
                                        dirty = true;
                                    }
                                }
                            });

                        ui.add_space(4.0);
                        // Quick angle/contact buttons
                        ui.horizontal_wrapped(|ui| {
                            for (pr, tag) in [
                                (ProbeCatalogId::OlympusA109S, "0° Contact"),
                                (ProbeCatalogId::OlympusD790Dual, "0° Dual TR"),
                                (ProbeCatalogId::OlympusV202Delay, "10MHz Delay"),
                                (ProbeCatalogId::OlympusA540S_45, "45° Shear"),
                                (ProbeCatalogId::OlympusA540S_60, "60° Shear"),
                                (ProbeCatalogId::OlympusA540S_70, "70° Shear"),
                            ] {
                                if ui
                                    .selectable_label(self.state.probe_id == pr, tag)
                                    .clicked()
                                {
                                    self.state.apply_probe_preset(pr);
                                    dirty = true;
                                }
                            }
                        });
                    });

                    ui.add_space(6.0);

                    Self::section_card(ui, "CRYSTAL & REMOVABLE WEDGE (SEPATU)", |ui| {
                        ui.label(egui::RichText::new("Shoe / Wedge Attachment:").size(10.0).color(STUDIO_MUTED));
                        egui::ComboBox::from_id_salt("wedge_shoe_combo")
                            .selected_text(self.state.wedge_shoe.label())
                            .width(248.0)
                            .show_ui(ui, |ui| {
                                for sh in WedgeShoe::all() {
                                    if ui
                                        .selectable_label(self.state.wedge_shoe == sh, sh.label())
                                        .clicked()
                                    {
                                        self.state.wedge_shoe = sh;
                                        self.state.probe_id = ProbeCatalogId::CustomProbe;
                                        self.state.probe_mode = if sh.is_dual_tr() {
                                            ProbeMode::DualElement
                                        } else {
                                            ProbeMode::PulseEcho
                                        };
                                        self.state.inst_angle_deg = sh.nominal_steel_deg();
                                        dirty = true;
                                    }
                                }
                            });

                        if ui
                            .add(
                                egui::Slider::new(&mut self.state.crystal_dia_mm, 5.0..=28.0)
                                    .text("Crystal Ø (mm)"),
                            )
                            .changed()
                        {
                            self.state.probe_id = ProbeCatalogId::CustomProbe;
                            dirty = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.state.frequency_mhz, 0.5..=15.0)
                                    .step_by(0.25)
                                    .text("Freq (MHz)"),
                            )
                            .changed()
                        {
                            self.state.probe_id = ProbeCatalogId::CustomProbe;
                            dirty = true;
                        }
                        if ui
                            .add(
                                egui::Slider::new(&mut self.state.probe_bandwidth_pct, 35.0..=85.0)
                                    .text("Bandwidth (%)"),
                            )
                            .changed()
                        {
                            dirty = true;
                        }

                        ui.separator();
                        let mat = self.state.active_material();
                        let (snell_deg, is_sh) = self.state.wedge_shoe.snell_refraction_in(mat);
                        ui.label(
                            egui::RichText::new(format!(
                                "Snell's Law in {}: {:.1}° ({})",
                                mat.short_label(),
                                snell_deg,
                                if is_sh { "Shear Wave" } else { "Longitudinal" }
                            ))
                            .size(10.2)
                            .color(Color32::from_rgb(95, 238, 145))
                            .strong(),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "Near Field N = {:.1} mm  |  Spread ±{:.1}°\nTrue Wedge Delay = {:.2} µs",
                                self.state.near_field_mm(),
                                self.state.beam_half_angle_deg(),
                                self.state.true_wedge_delay_us()
                            ))
                            .size(9.8)
                            .color(STUDIO_MUTED),
                        );
                    });

                    ui.add_space(6.0);

                    Self::section_card(ui, "COUPLANT & SURFACE CONTACT", |ui| {
                        for cp in CouplantType::all() {
                            let is_sel = self.state.couplant == cp;
                            let txt = if cp == CouplantType::NoneAir {
                                egui::RichText::new(cp.label())
                                    .size(10.2)
                                    .color(Color32::from_rgb(255, 110, 110))
                            } else {
                                egui::RichText::new(cp.label()).size(10.2)
                            };
                            if ui.radio(is_sel, txt).clicked() {
                                self.state.couplant = cp;
                                dirty = true;
                            }
                        }
                        dirty |= ui
                            .add(
                                egui::Slider::new(&mut self.state.contact_pressure, 0.15..=1.0)
                                    .text("Hand Pressure"),
                            )
                            .changed();
                        dirty |= ui
                            .add(
                                egui::Slider::new(&mut self.state.surface_roughness_ra_um, 0.8..=25.0)
                                    .text("Roughness Ra (µm)"),
                            )
                            .changed();
                    });
                }

                LeftDrawerTab::SpecimenAndMaterial => {
                    Self::section_card(ui, "CALIBRATION BLOCKS (ISO / ASME)", |ui| {
                        for blk in [
                            CalBlock::None,
                            CalBlock::V1,
                            CalBlock::V2,
                            CalBlock::Asme,
                            CalBlock::StepWedge,
                            CalBlock::CorrosionBlock,
                        ] {
                            if ui
                                .selectable_label(self.state.cal_block == blk, blk.label())
                                .clicked()
                            {
                                self.state.cal_block = blk;
                                match blk {
                                    CalBlock::V1 => {
                                        self.state.tx_x_mm = 50.0;
                                        self.state.range_mm = 250.0;
                                        self.state.auto_cal.ref1_mm = 100.0;
                                        self.state.auto_cal.ref2_mm = 200.0;
                                    }
                                    CalBlock::V2 => {
                                        self.state.tx_x_mm = 0.0;
                                        self.state.range_mm = 150.0;
                                        self.state.auto_cal.ref1_mm =
                                            if self.state.probe_dir_right { 50.0 } else { 25.0 };
                                        self.state.auto_cal.ref2_mm =
                                            if self.state.probe_dir_right { 125.0 } else { 100.0 };
                                    }
                                    CalBlock::Asme => {
                                        self.state.tx_x_mm = -28.0;
                                        self.state.range_mm = 100.0;
                                    }
                                    CalBlock::StepWedge => {
                                        self.state.apply_probe_preset(ProbeCatalogId::OlympusA109S);
                                        self.state.tx_x_mm = -80.0;
                                        self.state.range_mm = 50.0;
                                    }
                                    CalBlock::CorrosionBlock => {
                                        self.state.apply_probe_preset(ProbeCatalogId::OlympusD790Dual);
                                        self.state.tx_x_mm = -75.0;
                                        self.state.range_mm = 50.0;
                                        self.state.show_bscan_strip = true;
                                    }
                                    CalBlock::None => {}
                                }
                                dirty = true;
                            }
                        }

                        if self.state.cal_block == CalBlock::V1 {
                            ui.separator();
                            dirty |= ui
                                .checkbox(&mut self.state.v1_flat_25mm, "Lay Flat (25 mm Thickness)")
                                .changed();
                            dirty |= ui
                                .checkbox(
                                    &mut self.state.v1_perspex_insert,
                                    "Insert Ø50mm Perspex Plug (ISO 2400)",
                                )
                                .changed();
                            dirty |= ui
                                .checkbox(
                                    &mut self.state.v1_flipped_bottom,
                                    "Flip Block (Bottom 70°–80° SDH Scale)",
                                )
                                .changed();
                        } else if self.state.cal_block == CalBlock::V2 {
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label("V2 Alloy:");
                                dirty |= ui
                                    .selectable_value(
                                        &mut self.state.v2_material,
                                        SpecMaterial::Stainless304,
                                        "SS 304",
                                    )
                                    .changed();
                                dirty |= ui
                                    .selectable_value(
                                        &mut self.state.v2_material,
                                        SpecMaterial::CarbonSteel1018,
                                        "CS 1018",
                                    )
                                    .changed();
                            });
                            dirty |= ui
                                .checkbox(&mut self.state.v2_hole_5mm, "Ø5.0 mm Hole (off = Ø1.5 mm)")
                                .changed();
                        }
                    });

                    ui.add_space(6.0);

                    Self::section_card(ui, "ALLOY MATERIAL & ACOUSTIC SPECS", |ui| {
                        egui::ComboBox::from_id_salt("material_combo")
                            .selected_text(self.state.material.label())
                            .width(248.0)
                            .show_ui(ui, |ui| {
                                for m in SpecMaterial::all() {
                                    if ui
                                        .selectable_label(self.state.material == m, m.label())
                                        .clicked()
                                    {
                                        self.state.material = m;
                                        dirty = true;
                                    }
                                }
                            });
                        let m = self.state.active_material();
                        ui.label(
                            egui::RichText::new(format!(
                                "V_Long: {:.0} m/s   •   V_Shear: {:.0} m/s\nImpedance Z: {:.1} MRayl   •   α: {:.3} dB/mm",
                                m.v_long_ms(),
                                m.v_shear_ms(),
                                m.z_long_mrayl(),
                                m.atten_db_per_mm_4mhz()
                            ))
                            .size(9.8)
                            .color(STUDIO_MUTED),
                        );
                    });

                    ui.add_space(6.0);

                    Self::section_card(ui, "3D SPECIMEN & ASME B36.10M SCHEDULE", |ui| {
                        egui::ComboBox::from_id_salt("spec3d_combo")
                            .selected_text(self.state.specimen_3d.label())
                            .width(248.0)
                            .show_ui(ui, |ui| {
                                for sp in Specimen3D::all() {
                                    if ui
                                        .selectable_label(self.state.specimen_3d == sp, sp.label())
                                        .clicked()
                                    {
                                        self.state.specimen_3d = sp;
                                        self.state.cal_block = CalBlock::None;
                                        dirty = true;
                                    }
                                }
                            });

                        egui::ComboBox::from_id_salt("pipe_nps_combo")
                            .selected_text(self.state.pipe_nps.label())
                            .width(248.0)
                            .show_ui(ui, |ui| {
                                for nps in PipeNps::all() {
                                    if ui
                                        .selectable_label(self.state.pipe_nps == nps, nps.label())
                                        .clicked()
                                    {
                                        self.state.pipe_nps = nps;
                                        self.state.apply_pipe_schedule();
                                        dirty = true;
                                    }
                                }
                            });

                        egui::ComboBox::from_id_salt("pipe_sched_combo")
                            .selected_text(self.state.pipe_schedule.label())
                            .width(248.0)
                            .show_ui(ui, |ui| {
                                for sch in PipeSchedule::all() {
                                    if ui
                                        .selectable_label(
                                            self.state.pipe_schedule == sch,
                                            sch.label(),
                                        )
                                        .clicked()
                                    {
                                        self.state.pipe_schedule = sch;
                                        self.state.apply_pipe_schedule();
                                        dirty = true;
                                    }
                                }
                            });

                        if ui
                            .add(
                                egui::Slider::new(&mut self.state.wall_thickness_mm, 3.0..=60.0)
                                    .text("Wall WT (mm)"),
                            )
                            .changed()
                        {
                            self.state.pipe_schedule = PipeSchedule::Custom;
                            self.state.inst_thickness_mm = self.state.wall_thickness_mm;
                            dirty = true;
                        }
                        dirty |= ui
                            .add(
                                egui::Slider::new(&mut self.state.coating_thickness_mm, 0.0..=2.5)
                                    .step_by(0.1)
                                    .text("Paint Coat (mm)"),
                            )
                            .on_hover_text("Adds external epoxy paint layer — use Echo-to-Echo (E-to-E) on EPOCH XT to subtract coating error!")
                            .changed();

                        ui.separator();
                        egui::ComboBox::from_id_salt("weld_prep_combo")
                            .selected_text(self.state.weld_prep.label())
                            .width(248.0)
                            .show_ui(ui, |ui| {
                                for wp in [
                                    WeldPrep::SingleV,
                                    WeldPrep::DoubleV,
                                    WeldPrep::JBevel,
                                    WeldPrep::NarrowGap,
                                    WeldPrep::Compound,
                                ] {
                                    if ui
                                        .selectable_label(self.state.weld_prep == wp, wp.label())
                                        .clicked()
                                    {
                                        self.state.weld_prep = wp;
                                        dirty = true;
                                    }
                                }
                            });
                        dirty |= ui.checkbox(&mut self.state.flush_cap, "Grind Weld Cap Flush").changed();
                        dirty |= ui.checkbox(&mut self.state.flush_root, "Flush Weld Root").changed();
                        dirty |= ui.checkbox(&mut self.state.root_corrosion, "Root Erosion / Scour").changed();
                    });
                }

                LeftDrawerTab::Instructor => {
                    let student_mode = self.state.challenge.role == TrainingRole::Student
                        && self.state.challenge.active;
                    if student_mode {
                        Self::section_card(ui, "BLIND DEFECT CHALLENGE", |ui| {
                            ui.colored_label(
                                Color32::from_rgb(238, 164, 52),
                                "Defect geometry is hidden",
                            );
                            ui.label(format!(
                                "Pipe: {} / {} · OD {:.1} mm · WT {:.2} mm",
                                self.state.pipe_nps.label(),
                                self.state.pipe_schedule.label(),
                                self.state.pipe_od_mm(),
                                self.state.wall_thickness_mm
                            ));
                            ui.label(format!(
                                "Probe position: axial {:.1} mm · circumference {:.1} mm",
                                self.state.tx_x_mm, self.state.scan_pos_mm
                            ));
                            ui.label(if self.state.calibration_is_valid() {
                                "Calibration: valid"
                            } else {
                                "Calibration: required before diagnosis"
                            });
                            ui.separator();
                            egui::ComboBox::from_label("Your diagnosis")
                                .selected_text(
                                    self.state
                                        .challenge
                                        .guess
                                        .map(DefectKind::label)
                                        .unwrap_or("Select defect type"),
                                )
                                .show_ui(ui, |ui| {
                                    for kind in DefectKind::all() {
                                        ui.selectable_value(
                                            &mut self.state.challenge.guess,
                                            Some(kind),
                                            kind.label(),
                                        );
                                    }
                                });
                            if ui
                                .add_enabled(
                                    self.state.challenge.guess.is_some()
                                        && self.state.calibration_is_valid(),
                                    egui::Button::new("Submit diagnosis"),
                                )
                                .clicked()
                            {
                                self.state.submit_defect_guess();
                            }
                            if self.state.challenge.submitted {
                                let (message, color) = if self.state.challenge.correct {
                                    ("Correct — indication classified", Color32::from_rgb(65, 210, 120))
                                } else {
                                    ("Not correct — scan again from the opposite direction", Color32::from_rgb(241, 105, 78))
                                };
                                ui.colored_label(color, egui::RichText::new(message).strong());
                            }
                            ui.label(format!(
                                "Score: {} / {}",
                                self.state.challenge.score, self.state.challenge.attempts
                            ));
                        });
                    } else {
                        Self::section_card(ui, "INSTRUCTOR · PIPE & DEFECT BUILDER", |ui| {
                            ui.label("Configure the pipe, plant a hidden defect, then hand the workstation to the student.");
                            let old_nps = self.state.pipe_nps;
                            egui::ComboBox::from_label("Pipeline size")
                                .selected_text(self.state.pipe_nps.label())
                                .show_ui(ui, |ui| {
                                    for nps in PipeNps::all() {
                                        ui.selectable_value(
                                            &mut self.state.pipe_nps,
                                            nps,
                                            nps.label(),
                                        );
                                    }
                                });
                            let old_schedule = self.state.pipe_schedule;
                            egui::ComboBox::from_label("Schedule")
                                .selected_text(self.state.pipe_schedule.label())
                                .show_ui(ui, |ui| {
                                    for schedule in PipeSchedule::all() {
                                        ui.selectable_value(
                                            &mut self.state.pipe_schedule,
                                            schedule,
                                            schedule.label(),
                                        );
                                    }
                                });
                            if old_nps != self.state.pipe_nps
                                || old_schedule != self.state.pipe_schedule
                            {
                                self.state.apply_pipe_schedule();
                                dirty = true;
                            }
                            ui.label(format!(
                                "OD {:.1} mm · circumference {:.1} mm · WT {:.2} mm",
                                self.state.pipe_od_mm(),
                                self.state.pipe_circumference_mm(),
                                self.state.wall_thickness_mm
                            ));
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Target slot");
                                for slot in 0..self.state.defects.len() {
                                    ui.selectable_value(
                                        &mut self.state.challenge.target_slot,
                                        slot,
                                        format!("#{}", slot + 1),
                                    );
                                }
                            });
                            egui::ComboBox::from_label("Defect type")
                                .selected_text(self.state.challenge.draft_kind.label())
                                .show_ui(ui, |ui| {
                                    for kind in DefectKind::all() {
                                        ui.selectable_value(
                                            &mut self.state.challenge.draft_kind,
                                            kind,
                                            kind.label(),
                                        );
                                    }
                                });
                            dirty |= ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.state.challenge.draft_axial_mm,
                                        -120.0..=120.0,
                                    )
                                    .text("Axial position mm"),
                                )
                                .changed();
                            let max_depth = (self.state.wall_thickness_mm - 0.3).max(1.0);
                            dirty |= ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.state.challenge.draft_depth_mm,
                                        0.5..=max_depth,
                                    )
                                    .text("Depth from OD mm"),
                                )
                                .changed();
                            let circumference = self.state.pipe_circumference_mm();
                            dirty |= ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.state.challenge.draft_circ_mm,
                                        0.0..=circumference,
                                    )
                                    .text("Circumference position mm"),
                                )
                                .changed();
                            dirty |= ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.state.challenge.draft_length_mm,
                                        2.0..=circumference.min(300.0),
                                    )
                                    .text("Circumferential extent mm"),
                                )
                                .changed();
                            dirty |= ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.state.challenge.draft_size_mm,
                                        0.5..=self.state.wall_thickness_mm.max(2.0),
                                    )
                                    .text("Defect size mm"),
                                )
                                .changed();
                            dirty |= ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.state.challenge.draft_reflectivity,
                                        0.1..=1.3,
                                    )
                                    .text("Reflectivity"),
                                )
                                .changed();
                            ui.horizontal(|ui| {
                                if ui.button("Plant / update defect").clicked() {
                                    self.state.plant_instructor_defect();
                                    self.state.challenge.role = TrainingRole::Instructor;
                                    dirty = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new("Start blind challenge")
                                            .fill(Color32::from_rgb(34, 112, 203)),
                                    )
                                    .clicked()
                                {
                                    self.state.start_blind_challenge();
                                    dirty = true;
                                }
                            });
                        });
                    }
                    if self.state.challenge.active
                        && self.state.challenge.role == TrainingRole::Student
                        && ui.button("Instructor: end challenge and reveal").clicked()
                    {
                        self.state.challenge.active = false;
                        self.state.challenge.role = TrainingRole::Instructor;
                        self.state.hide_defects = false;
                        dirty = true;
                    }
                }

                LeftDrawerTab::DefectAndCorrosion => {
                    Self::section_card(ui, "ARTIFICIAL DEFECT & CORROSION LAB", |ui| {
                        ui.label(
                            egui::RichText::new("Inject training flaw into active slot:")
                                .size(9.8)
                                .color(STUDIO_MUTED),
                        );
                        ui.horizontal(|ui| {
                            ui.label("Target Slot:");
                            for s in 0..4 {
                                let act = self.state.selected_defect_slot == s;
                                if ui.selectable_label(act, format!("#{}", s + 1)).clicked() {
                                    self.state.selected_defect_slot = s;
                                }
                            }
                        });

                        let slot = self.state.selected_defect_slot;
                        ui.horizontal_wrapped(|ui| {
                            for (kind, short) in [
                                (DefectKind::PlanarLof, "+ Sidewall LOF"),
                                (DefectKind::RootCrack, "+ Root Crack"),
                                (DefectKind::RootIncompletePen, "+ Incomp. Pen"),
                                (DefectKind::VolumetricPorosity, "+ Porosity"),
                                (DefectKind::SlagInclusion, "+ Slag"),
                                (DefectKind::SideDrilledHole, "+ SDH Hole"),
                                (DefectKind::FlatBottomHole, "+ FBH Pit"),
                                (DefectKind::CorrosionPitting, "+ ID Pitting"),
                                (DefectKind::GeneralWallLoss, "+ Wall Thinning"),
                                (DefectKind::Lamination, "+ Lamination"),
                            ] {
                                if ui.small_button(short).clicked() {
                                    self.state.cal_block = CalBlock::None;
                                    self.state.add_artificial_defect_preset(slot, kind);
                                    dirty = true;
                                }
                            }
                        });

                        ui.separator();
                        let mut d_ch = false;
                        if let Some(def) = self.state.defects.get_mut(slot) {
                            d_ch |= ui
                                .checkbox(
                                    &mut def.enabled,
                                    format!("Slot #{}: {}", slot + 1, def.kind.label()),
                                )
                                .changed();
                            d_ch |= ui
                                .add(
                                    egui::Slider::new(&mut def.size_mm, 1.0..=14.0)
                                        .text("Size / Depth (mm)"),
                                )
                                .changed();
                            d_ch |= ui
                                .add(
                                    egui::Slider::new(&mut def.reflectivity, 0.25..=1.3)
                                        .text("Reflectivity"),
                                )
                                .changed();
                            if !def.segments.is_empty() {
                                let mut cx = def.segments[0].0[0];
                                let mut cy = def.segments[0].0[1];
                                if ui
                                    .add(egui::Slider::new(&mut cx, -95.0..=95.0).text("Axial X (mm)"))
                                    .changed()
                                {
                                    let dx = cx - def.segments[0].0[0];
                                    for seg in &mut def.segments {
                                        seg.0[0] += dx;
                                        seg.1[0] += dx;
                                    }
                                    d_ch = true;
                                }
                                if ui
                                    .add(
                                        egui::Slider::new(
                                            &mut cy,
                                            1.0..=(self.state.wall_thickness_mm - 0.5).max(3.0),
                                        )
                                        .text("Depth Y (mm)"),
                                    )
                                    .changed()
                                {
                                    let dy = cy - def.segments[0].0[1];
                                    for seg in &mut def.segments {
                                        seg.0[1] += dy;
                                        seg.1[1] += dy;
                                    }
                                    d_ch = true;
                                }
                            }
                        }
                        dirty |= d_ch;

                        ui.separator();
                        ui.horizontal(|ui| {
                            if ui.button("Random Visible").clicked() {
                                self.state.cal_block = CalBlock::None;
                                self.state.randomize_defects(false);
                                dirty = true;
                            }
                            if ui.button("Blind Exam").clicked() {
                                self.state.cal_block = CalBlock::None;
                                self.state.randomize_defects(true);
                                dirty = true;
                            }
                        });
                        ui.checkbox(&mut self.state.defect_edit_mode, "Draw Custom Flaw on 2D View");
                    });

                    ui.add_space(6.0);

                    Self::section_card(ui, "UT THICKNESS & CORROSION B-SCAN", |ui| {
                        ui.checkbox(&mut self.state.show_bscan_strip, "Show Live Thickness B-Scan");
                        if ui.button("Open Corrosion & Pitting Step Block").clicked() {
                            self.state.setup_training_stage(5);
                            dirty = true;
                        }
                        if ui.button("Clear B-Scan Profile").clicked() {
                            self.state.bscan_trace.clear();
                        }
                        if let Some(ee) = sim_frame.echo_to_echo_mm {
                            ui.label(
                                egui::RichText::new(format!(
                                    "True Steel Wall (E-to-E): {:.2} mm",
                                    ee
                                ))
                                .color(Color32::from_rgb(80, 245, 130))
                                .strong(),
                            );
                        }
                    });
                }

                LeftDrawerTab::TrainingGuide => {
                    Self::section_card(ui, "HANDS-ON EPOCH XT TRAINING LABS", |ui| {
                        for (num, title, done, desc) in [
                            (
                                1,
                                "0° Step Wedge Calibration",
                                self.state.auto_cal.zero_probe_calibrated,
                                "Gate 5mm BWE -> CAL ZERO (F2), slide to 25mm -> CAL VEL (F4).",
                            ),
                            (
                                2,
                                "IIW Type 1 (V1) Angle & Range",
                                self.state.auto_cal.shear_range_calibrated,
                                "Peak R100 at 200mm index -> CAL 100/200mm -> check Ø50mm angle scale.",
                            ),
                            (
                                3,
                                "V2 (SS 304) Snell's Law Check",
                                self.state.cal_block == CalBlock::V2
                                    && self.state.auto_cal.shear_range_calibrated,
                                "Calibrate R50 (50 & 125mm) on SS304 V2 block (V_S = 3100 m/s).",
                            ),
                            (
                                4,
                                "ASME Sec V DAC & TCG Curve",
                                self.state.dac_enabled && self.state.dac_points.len() >= 3,
                                "Capture 1/4T, 1/2T, 3/4T SDHs at fixed Reference Gain -> test TCG!",
                            ),
                            (
                                5,
                                "D790 Corrosion & Echo-to-Echo",
                                self.state.bscan_trace.len() >= 6,
                                "Scan erosion bowl, FBH pits & epoxy coating using Dual TR & E-to-E.",
                            ),
                            (
                                6,
                                "3D Pipe Weld Flaw Sentencing",
                                self.state.cal_block == CalBlock::None && self.state.dac_enabled,
                                "Scan ASME pipe weld in 3D/2D & evaluate flaw dB against DAC!",
                            ),
                            (
                                7,
                                "PAUT Encoded A/B/C/S Scan",
                                self.state.mode == SimMode::Paut
                                    && self.state.paut.data_complete,
                                "Configure sectorial focal laws, acquire an encoded C-scan, then analyze synchronized views.",
                            ),
                            (
                                8,
                                "Instructor Blind Defect Challenge",
                                self.state.challenge.attempts > 0,
                                "Plant a defect anywhere on a selected pipeline, hide it, scan, and classify the indication.",
                            ),
                        ] {
                            egui::Frame::new()
                                .fill(if self.state.theme == ThemeMode::Light {
                                    Color32::from_rgb(246, 248, 251)
                                } else {
                                    Color32::from_rgb(28, 32, 39)
                                })
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    if done {
                                        Color32::from_rgb(44, 182, 92)
                                    } else {
                                        STUDIO_BORDER
                                    },
                                ))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    let badge = if done { "✓" } else { "•" };
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} Lab {}: {}",
                                            badge, num, title
                                        ))
                                        .size(10.5)
                                        .strong()
                                        .color(if done {
                                            Color32::from_rgb(90, 240, 130)
                                        } else if self.state.theme == ThemeMode::Light {
                                            Color32::from_rgb(27, 34, 45)
                                        } else {
                                            STUDIO_TEXT
                                        }),
                                    );
                                    ui.label(
                                        egui::RichText::new(desc).size(9.5).color(STUDIO_MUTED),
                                    );
                                    if ui.small_button(format!("Start Lab {}", num)).clicked() {
                                        self.state.setup_training_stage(num);
                                        dirty = true;
                                    }
                                });
                            ui.add_space(4.0);
                        }
                    });
                }
                LeftDrawerTab::AdvancedPhysics => {
                    Self::section_card(ui, "PROBE MOTION & COUPLING", |ui| {
                        egui::ComboBox::from_label("Inspection arrangement")
                            .selected_text(match self.state.probe_mode {
                                ProbeMode::PulseEcho => "Pulse-echo",
                                ProbeMode::DualElement => "Dual-element TR",
                                ProbeMode::ThroughTransmission => "Through-transmission",
                                ProbeMode::TandemPitchCatch => "Tandem pitch-catch",
                            })
                            .show_ui(ui, |ui| {
                                for (mode, label) in [
                                    (ProbeMode::PulseEcho, "Pulse-echo"),
                                    (ProbeMode::DualElement, "Dual-element TR"),
                                    (ProbeMode::ThroughTransmission, "Through-transmission"),
                                    (ProbeMode::TandemPitchCatch, "Tandem pitch-catch"),
                                ] {
                                    dirty |= ui
                                        .selectable_value(&mut self.state.probe_mode, mode, label)
                                        .changed();
                                }
                            });
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.probe_skew_deg, -90.0..=90.0).text("Skew °")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.probe_tilt_deg, -8.0..=8.0).text("Tilt °")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.probe_lift_mm, 0.0..=2.0).text("Lift-off mm")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.couplant_uniformity, 0.05..=1.0).text("Couplant uniformity")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.couplant_bubbles, 0.0..=0.8).text("Air bubbles")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.scan_speed_mm_s, 1.0..=300.0).text("Scan speed mm/s")).changed();
                        let pulse_spacing = self.state.advanced.scan_speed_mm_s / self.state.prf_hz.max(1) as f32;
                        ui.label(format!("Pulse spacing: {:.2} mm @ {} Hz PRF", pulse_spacing, self.state.prf_hz));
                    });
                    ui.add_space(6.0);
                    Self::section_card(ui, "ADVANCED WAVE PROPAGATION", |ui| {
                        dirty |= ui.checkbox(&mut self.state.advanced.beam_volume_3d, "3D beam volume & edge rays").changed();
                        dirty |= ui.checkbox(&mut self.state.advanced.mode_conversion, "L ↔ T mode conversion echoes").changed();
                        dirty |= ui.checkbox(&mut self.state.advanced.crack_tip_diffraction, "Upper/lower crack-tip diffraction").changed();
                        dirty |= ui.checkbox(&mut self.state.advanced.surface_wave, "Creeping / surface wave").changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.anisotropy_pct, 0.0..=35.0).text("Weld anisotropy %")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.temperature_c, -20.0..=250.0).text("Temperature °C")).changed();
                        ui.label(format!("True velocity now: {:.0} m/s", self.state.true_material_vel_ms()));
                    });
                    ui.add_space(6.0);
                    Self::section_card(ui, "LAYERED & IMMERSION UT", |ui| {
                        dirty |= ui.checkbox(&mut self.state.advanced.immersion_enabled, "Immersion water path").changed();
                        if self.state.advanced.immersion_enabled {
                            self.state.couplant = CouplantType::Water;
                            dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.water_path_mm, 2.0..=150.0).text("Water path mm")).changed();
                        }
                        dirty |= ui.checkbox(&mut self.state.advanced.cladding_enabled, "Cladding / bonded layer").changed();
                        if self.state.advanced.cladding_enabled {
                            dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.cladding_thickness_mm, 0.2..=12.0).text("Cladding mm")).changed();
                        }
                    });
                    ui.add_space(6.0);
                    Self::section_card(ui, "DEGRADATION & DETECTABILITY", |ui| {
                        dirty |= ui.checkbox(&mut self.state.advanced.irregular_flaws, "Irregular / branched flaws").changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.corrosion_years, 0.0..=30.0).text("Service years")).changed();
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.corrosion_rate_mm_year, 0.0..=0.8).text("Corrosion mm/year")).changed();
                        ui.label(format!("Predicted wall loss: {:.2} mm",
                            self.state.advanced.corrosion_years * self.state.advanced.corrosion_rate_mm_year));
                        dirty |= ui.add(egui::Slider::new(&mut self.state.advanced.pod_trials, 10..=1000).text("POD trials")).changed();
                        if ui.button("Run Probability-of-Detection Experiment").clicked() {
                            run_pod_experiment(&mut self.state);
                            dirty = true;
                        }
                        ui.label(egui::RichText::new(format!("Detection probability: {:.1}%", self.state.advanced.pod_detection_pct)).strong());
                    });
                }
                LeftDrawerTab::None => {}
            }
        });

        if dirty {
            self.mark_dirty();
        }
    }

    fn draw_right_xt_dock(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if draw_digital_xt_pro(ui, &mut self.state, sim_frame, &mut self.peak_trace) {
                self.mark_dirty();
            }

            ui.add_space(6.0);
            Self::section_card(ui, "CALIBRATION STATUS", |ui| {
                let valid = self.state.calibration_is_valid();
                ui.colored_label(
                    if valid {
                        Color32::from_rgb(65, 210, 120)
                    } else {
                        Color32::from_rgb(238, 154, 50)
                    },
                    egui::RichText::new(if valid {
                        if self.state.auto_cal.automatic {
                            "VALID · AUTO CAL"
                        } else {
                            "VALID · MANUAL CAL"
                        }
                    } else {
                        "CALIBRATION REQUIRED"
                    })
                    .strong(),
                );
                ui.label(self.state.calibration_requirement());
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Auto Probe").clicked() {
                        self.state.auto_calibrate_probe();
                        self.mark_dirty();
                    }
                    if ui.button("Auto DAC").clicked() {
                        self.state.auto_build_dac();
                        self.mark_dirty();
                    }
                    if ui.button("Auto All").clicked() {
                        self.state.auto_calibrate_all();
                        self.mark_dirty();
                    }
                    if ui.button("Manual").clicked() {
                        self.state.begin_manual_calibration();
                        self.state.left_drawer = LeftDrawerTab::TrainingGuide;
                        self.mark_dirty();
                    }
                });
                if self.state.auto_cal.dac_calibrated {
                    ui.label(format!(
                        "DAC: {} reference points",
                        self.state.dac_points.len()
                    ));
                }
            });

            ui.add_space(6.0);
            Self::section_card(ui, "PRECISION PROBE SCANNER", |ui| {
                let mut ch = false;
                let (xmin, xmax) = match self.state.cal_block {
                    CalBlock::V1 => (-144.0, 144.0),
                    CalBlock::V2 => (-23.0, 48.0),
                    CalBlock::StepWedge => (-95.0, 95.0),
                    CalBlock::CorrosionBlock => (-105.0, 105.0),
                    _ => (-118.0, 118.0),
                };
                ch |= ui
                    .add(
                        egui::Slider::new(&mut self.state.tx_x_mm, xmin..=xmax)
                            .text("Axial X (mm)"),
                    )
                    .changed();
                if self.state.cal_block == CalBlock::None {
                    let circ = self.state.pipe_circumference_mm();
                    ch |= ui
                        .add(
                            egui::Slider::new(&mut self.state.scan_pos_mm, 0.0..=circ)
                                .text("Circ Y (mm)"),
                        )
                        .changed();
                }
                if ch {
                    if self.state.cal_block == CalBlock::None
                        && !self.state.flush_cap
                        && self.state.specimen_3d.has_weld()
                        && !self.state.is_compression_probe()
                    {
                        self.state.probe_dir_right = self.state.tx_x_mm <= 0.0;
                    }
                    self.mark_dirty();
                }

                ui.horizontal(|ui| {
                    if ui
                        .button(if self.state.probe_dir_right {
                            "Aim: Right ->"
                        } else {
                            "Aim: <- Left"
                        })
                        .clicked()
                    {
                        self.state.probe_dir_right = !self.state.probe_dir_right;
                        if self.state.cal_block == CalBlock::V2 {
                            self.state.auto_cal.ref1_mm = if self.state.probe_dir_right {
                                50.0
                            } else {
                                25.0
                            };
                            self.state.auto_cal.ref2_mm = if self.state.probe_dir_right {
                                125.0
                            } else {
                                100.0
                            };
                        }
                        self.mark_dirty();
                    }
                    if ui.button("+ DAC Pt").clicked() {
                        record_dac_point_from_gate1(&mut self.state, sim_frame);
                    }
                    ui.label(
                        egui::RichText::new(self.state.wedge_shoe.short_badge())
                            .size(10.0)
                            .color(STUDIO_MUTED),
                    );
                });
            });
        });
    }

    fn draw_center_viewport(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        let avail = ui.available_rect_before_wrap();
        match self.state.viewport_layout {
            ViewportLayout::Full3d => {
                if draw_3d_viewport(ui, &mut self.state, sim_frame, avail) {
                    self.mark_dirty();
                }
            }
            ViewportLayout::Full2d => {
                self.draw_2d_engineering_workspace(ui, avail, sim_frame, true);
                ui.painter().text(
                    Pos2::new(avail.right() - 12.0, avail.bottom() - 8.0),
                    Align2::RIGHT_BOTTOM,
                    VIEWPORT_WATERMARK,
                    FontId::proportional(9.2),
                    Color32::from_rgba_unmultiplied(150, 168, 192, 185),
                );
            }
            ViewportLayout::Split3d2d => {
                let split_y = avail.top() + avail.height() * 0.54;
                let top_3d = Rect::from_min_max(avail.min, Pos2::new(avail.right(), split_y - 2.0));
                let bot_2d = Rect::from_min_max(Pos2::new(avail.left(), split_y + 2.0), avail.max);

                if draw_3d_viewport(ui, &mut self.state, sim_frame, top_3d) {
                    self.mark_dirty();
                }
                ui.painter().line_segment(
                    [
                        Pos2::new(avail.left(), split_y),
                        Pos2::new(avail.right(), split_y),
                    ],
                    Stroke::new(1.5_f32, STUDIO_BORDER),
                );
                self.draw_2d_engineering_workspace(ui, bot_2d, sim_frame, false);
                ui.painter().text(
                    Pos2::new(bot_2d.right() - 12.0, bot_2d.bottom() - 6.0),
                    Align2::RIGHT_BOTTOM,
                    VIEWPORT_WATERMARK,
                    FontId::proportional(9.0),
                    Color32::from_rgba_unmultiplied(150, 168, 192, 175),
                );
            }
        }
    }

    fn draw_status_footer(&mut self, ui: &mut egui::Ui, frame: &SimFrame) {
        ui.horizontal(|ui| {
            let pill = |ui: &mut egui::Ui, text: &str, col: Color32| {
                egui::Frame::new()
                    .fill(STUDIO_CARD)
                    .stroke(Stroke::new(0.8_f32, STUDIO_BORDER))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(text).size(10.0).color(col));
                    });
            };
            pill(
                ui,
                &format!(
                    "{} Ø{:.1}mm {:.2}MHz",
                    self.state.wedge_shoe.short_badge(),
                    self.state.crystal_dia_mm,
                    self.state.frequency_mhz
                ),
                STUDIO_TEXT,
            );
            pill(
                ui,
                &format!("Gain {:.1} dB", self.state.gain_db),
                Color32::from_rgb(250, 222, 65),
            );
            pill(
                ui,
                &format!(
                    "G1: {:.1}% | SP {} {}",
                    frame.amp_gate_peak_pct,
                    self.state.format_len(frame.amp_gate_path_mm),
                    self.state.unit_str()
                ),
                Color32::from_rgb(80, 245, 110),
            );
            if let Some(ee) = frame.echo_to_echo_mm {
                pill(
                    ui,
                    &format!(
                        "E-to-E: {} {}",
                        self.state.format_len(ee),
                        self.state.unit_str()
                    ),
                    Color32::from_rgb(95, 230, 255),
                );
            }
            if let Some(db) = frame.gate1_db_vs_dac {
                pill(
                    ui,
                    &format!("DAC {:+.1} dB", db),
                    if db >= 0.0 {
                        Color32::from_rgb(255, 105, 105)
                    } else {
                        Color32::from_rgb(95, 225, 255)
                    },
                );
            }
            ui.label(
                egui::RichText::new(&self.state.status_notice)
                    .size(10.0)
                    .color(Color32::from_rgb(142, 196, 250)),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ok = authorship_fingerprint_ok();
                let label_text = if ok {
                    FOOTER_ATTRIBUTION
                } else {
                    "PERINGATAN: Atribusi resmi @dead14 telah dimodifikasi tanpa izin!"
                };
                let resp = ui.add(
                    egui::Label::new(egui::RichText::new(label_text).size(9.8).color(if ok {
                        Color32::from_rgb(160, 178, 202)
                    } else {
                        Color32::from_rgb(255, 95, 95)
                    }))
                    .sense(Sense::click()),
                );
                if resp
                    .on_hover_text("Klik untuk membuka Lisensi Resmi & Info Pembuat (@dead14)")
                    .clicked()
                {
                    self.state.show_about = true;
                }
            });
        });
    }

    fn draw_2d_engineering_workspace(
        &mut self,
        ui: &mut egui::Ui,
        avail: Rect,
        sim_frame: &SimFrame,
        show_plan_view: bool,
    ) {
        let response = ui.interact(avail, ui.id().with("workspace_2d"), Sense::click_and_drag());
        let p = ui.painter_at(avail);
        p.rect_filled(avail, CornerRadius::ZERO, Color32::from_rgb(21, 24, 29));

        if self.state.cal_block != CalBlock::None {
            let cx = avail.center().x;
            let (cal_scale, cal_x_offset_mm) = match self.state.cal_block {
                CalBlock::V1 => (
                    ((avail.width() - 60.0) / 300.0)
                        .min((avail.height() - 74.0) / 105.0)
                        .max(1.05),
                    0.0_f32,
                ),
                CalBlock::V2 => (
                    ((avail.width() - 120.0) / 85.0)
                        .min((avail.height() - 74.0) / 48.0)
                        .clamp(2.0, 4.5),
                    -12.5_f32,
                ),
                _ => (
                    ((avail.width() - 70.0) / 235.0)
                        .min((avail.height() - 74.0) / 52.0)
                        .clamp(1.5, 3.2),
                    0.0_f32,
                ),
            };
            if let Some(pos) = response.interact_pointer_pos() {
                if response.dragged() || response.clicked() {
                    if ui.input(|i| i.pointer.secondary_clicked()) {
                        self.state.probe_dir_right = !self.state.probe_dir_right;
                    } else {
                        let new_x = (pos.x - cx) / cal_scale - cal_x_offset_mm;
                        self.state.tx_x_mm = match self.state.cal_block {
                            CalBlock::V1 => new_x.clamp(-144.0, 144.0),
                            CalBlock::V2 => new_x.clamp(-23.0, 48.0),
                            CalBlock::StepWedge => new_x.clamp(-95.0, 95.0),
                            CalBlock::CorrosionBlock => new_x.clamp(-105.0, 105.0),
                            _ => new_x.clamp(-115.0, 115.0),
                        };
                    }
                    self.mark_dirty();
                }
            }
            self.draw_calibration_block_view(&p, avail, sim_frame, cx, cal_scale, cal_x_offset_mm);
            if self.state.show_bscan_strip
                && matches!(
                    self.state.cal_block,
                    CalBlock::CorrosionBlock | CalBlock::StepWedge
                )
            {
                self.draw_bscan_overlay(&p, avail);
            }
            return;
        }

        // === 2D SPECIMEN CROSS-SECTION ===
        let margin_x = 20.0_f32;
        let plate_left = avail.left() + margin_x;
        let plate_right = avail.right() - margin_x;
        let plate_w = (plate_right - plate_left).max(160.0);
        let center_x = 0.5 * (plate_left + plate_right);
        let px_per_mm_x = (plate_w * 0.5) / RULER_HALF_SPAN_MM;

        let x_mm_to_px = |x_mm: f32| -> f32 { center_x + x_mm * px_per_mm_x };
        let px_to_x_mm = |px: f32| -> f32 { ((px - center_x) / px_per_mm_x).clamp(-126.0, 126.0) };

        let plan_rect = if show_plan_view {
            Rect::from_min_max(
                Pos2::new(plate_left, avail.top() + 8.0),
                Pos2::new(plate_right, avail.top() + avail.height() * 0.44),
            )
        } else {
            Rect::from_min_size(avail.min, Vec2::ZERO)
        };
        let ruler_y = if show_plan_view {
            plan_rect.bottom() + 22.0
        } else {
            avail.top() + 24.0
        };
        let cs_top = ruler_y + 44.0;
        let wt = self.state.wall_thickness_mm.max(3.0);
        let bscan_reserve = if self.state.show_bscan_strip {
            68.0
        } else {
            14.0
        };
        let max_cs_h = (avail.bottom() - cs_top - bscan_reserve).max(42.0);
        let cs_h = (wt * (px_per_mm_x * 1.55).clamp(2.2, 5.5)).clamp(42.0, max_cs_h);
        let cs_rect = Rect::from_min_max(
            Pos2::new(plate_left, cs_top),
            Pos2::new(plate_right, cs_top + cs_h),
        );

        if let Some(pos) = response.interact_pointer_pos() {
            if self.state.defect_edit_mode && cs_rect.expand(10.0).contains(pos) {
                let d_x = px_to_x_mm(pos.x);
                let d_y = ((pos.y - cs_rect.top()) / (cs_h / wt)).clamp(0.5, wt - 0.5);
                if response.drag_started() {
                    self.defect_drag_start = Some([d_x, d_y]);
                } else if response.drag_stopped() {
                    if let Some(start) = self.defect_drag_start.take() {
                        let slot = self.state.selected_defect_slot.min(7);
                        let def = &mut self.state.defects[slot];
                        def.enabled = true;
                        def.segments = vec![(start, [d_x, d_y])];
                        def.kind = DefectKind::PlanarLof;
                        self.mark_dirty();
                    }
                }
            } else if response.dragged() || response.clicked() {
                if ui.input(|i| i.pointer.secondary_clicked()) {
                    self.state.probe_dir_right = !self.state.probe_dir_right;
                } else {
                    let shift = ui.input(|i| i.modifiers.shift);
                    let new_x = px_to_x_mm(pos.x);
                    if shift
                        && (self.state.mode == SimMode::Tofd
                            || self.state.probe_mode != ProbeMode::PulseEcho)
                    {
                        self.state.rx_x_mm = new_x;
                    } else {
                        self.state.tx_x_mm = new_x;
                        if !self.state.flush_cap
                            && self.state.specimen_3d.has_weld()
                            && !self.state.is_compression_probe()
                        {
                            self.state.probe_dir_right = new_x <= 0.0;
                        }
                    }
                    if show_plan_view && plan_rect.contains(pos) {
                        let frac_y =
                            ((pos.y - plan_rect.top()) / plan_rect.height()).clamp(0.0, 1.0);
                        self.state.scan_pos_mm = frac_y * self.state.pipe_circumference_mm();
                    }
                }
                self.mark_dirty();
            }
        }

        let circ = self.state.pipe_circumference_mm();
        let has_weld = self.state.specimen_3d.has_weld();

        if show_plan_view {
            p.rect(
                plan_rect,
                CornerRadius::same(3),
                STEEL_2D,
                Stroke::new(1.1_f32, Color32::from_rgb(190, 198, 210)),
                StrokeKind::Inside,
            );
            if has_weld {
                let cap_half_mm = 6.5 + wt * 0.14;
                let weld_plan = Rect::from_min_max(
                    Pos2::new(x_mm_to_px(-cap_half_mm), plan_rect.top()),
                    Pos2::new(x_mm_to_px(cap_half_mm), plan_rect.bottom()),
                );
                p.rect_filled(weld_plan, CornerRadius::ZERO, WELD_2D);
            }
            if !self.state.hide_defects {
                for def in &self.state.defects {
                    if !def.enabled || def.segments.is_empty() {
                        continue;
                    }
                    let y0 = plan_rect.top()
                        + (def.circ_start_mm / circ).clamp(0.0, 1.0) * plan_rect.height();
                    let y1 = plan_rect.top()
                        + ((def.circ_start_mm + def.circ_length_mm) / circ).clamp(0.0, 1.0)
                            * plan_rect.height();
                    let c = def.center_xy();
                    let drect = Rect::from_min_max(
                        Pos2::new(x_mm_to_px(c[0] - 3.0), y0),
                        Pos2::new(x_mm_to_px(c[0] + 3.0), y1.max(y0 + 5.0)),
                    );
                    p.rect_filled(drect, CornerRadius::same(2), def.kind.color_2d());
                }
            }
        }

        p.text(
            Pos2::new(plate_left, avail.top() + 10.0),
            Align2::LEFT_CENTER,
            format!(
                "2D ENGINEERING CROSS-SECTION  •  {}  •  {} {} (WT {:.2} mm, {})",
                self.state.specimen_3d.label(),
                self.state.pipe_nps.short_label(),
                self.state.pipe_schedule.label(),
                wt,
                self.state.material.short_label()
            ),
            FontId::proportional(10.5),
            Color32::from_rgb(138, 204, 255),
        );

        for mm in (-120_i32..=120).step_by(5) {
            let x = x_mm_to_px(mm as f32);
            let len = if mm % 20 == 0 { 8.5 } else { 4.5 };
            p.line_segment(
                [Pos2::new(x, ruler_y), Pos2::new(x, ruler_y + len)],
                Stroke::new(0.9_f32, Color32::from_rgb(145, 155, 170)),
            );
            if mm % 20 == 0 {
                p.text(
                    Pos2::new(x, ruler_y + 15.0),
                    Align2::CENTER_CENTER,
                    format!("{}", mm.abs()),
                    FontId::proportional(9.0),
                    STUDIO_MUTED,
                );
            }
        }

        // Specimen cross-section body + optional epoxy coating strip
        p.rect(
            cs_rect,
            CornerRadius::ZERO,
            self.state.material.base_color_3d(),
            Stroke::new(1.2_f32, Color32::from_rgb(205, 214, 226)),
            StrokeKind::Inside,
        );
        if self.state.coating_thickness_mm > 0.05 {
            let coat_h = (self.state.coating_thickness_mm * (cs_h / wt)).clamp(2.5, 9.0);
            let cr = Rect::from_min_max(
                Pos2::new(cs_rect.left(), cs_rect.top() - coat_h),
                Pos2::new(cs_rect.right(), cs_rect.top()),
            );
            p.rect_filled(cr, CornerRadius::ZERO, Color32::from_rgb(46, 150, 108));
        }

        if has_weld {
            self.draw_weld_bevel(&p, cs_rect, x_mm_to_px, cs_h);
        }

        // Sound rays
        if self.state.show_beam && self.state.couplant != CouplantType::NoneAir {
            let to_cs = |pt: [f32; 2]| -> Pos2 {
                Pos2::new(x_mm_to_px(pt[0]), cs_rect.top() + (pt[1] / wt) * cs_h)
            };
            for r in &sim_frame.rays {
                let st = if r.is_center {
                    Stroke::new(1.9_f32, Color32::from_rgb(60, 255, 115))
                } else {
                    Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(105, 225, 255, 145))
                };
                p.line_segment([to_cs(r.p0), to_cs(r.p1)], st);
            }
        }

        // Defects & Corrosion in 2D
        if !self.state.hide_defects {
            for def in &self.state.defects {
                if !def.enabled || def.segments.is_empty() {
                    continue;
                }
                let at_slice = def.covers_circ(self.state.scan_pos_mm, circ);
                let col = if at_slice {
                    def.kind.color_2d()
                } else {
                    Color32::from_rgba_unmultiplied(150, 80, 80, 130)
                };
                match def.kind {
                    DefectKind::SideDrilledHole => {
                        let c = def.center_xy();
                        let cp = Pos2::new(x_mm_to_px(c[0]), cs_rect.top() + (c[1] / wt) * cs_h);
                        let r_px = (def.size_mm * 0.5 * px_per_mm_x).max(3.5);
                        p.circle_filled(cp, r_px, Color32::from_rgb(20, 24, 30));
                        p.circle_stroke(cp, r_px, Stroke::new(1.5_f32, col));
                    }
                    DefectKind::FlatBottomHole => {
                        let c = def.center_xy();
                        let top_px = cs_rect.top() + (c[1] / wt) * cs_h;
                        let hw = (def.size_mm * 0.5 * px_per_mm_x).max(3.0);
                        let r = Rect::from_min_max(
                            Pos2::new(x_mm_to_px(c[0]) - hw, top_px),
                            Pos2::new(x_mm_to_px(c[0]) + hw, cs_rect.bottom()),
                        );
                        p.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(21, 24, 29));
                        p.rect_stroke(
                            r,
                            CornerRadius::ZERO,
                            Stroke::new(1.4_f32, col),
                            StrokeKind::Inside,
                        );
                    }
                    DefectKind::GeneralWallLoss => {
                        let (a, b) = def.segments[0];
                        let mut bowl = Vec::new();
                        for k in 0..=16 {
                            let t = k as f32 / 16.0;
                            let x = a[0] + t * (b[0] - a[0]);
                            let u = (t - 0.5) * 2.0;
                            let rem_y = (wt - def.size_mm * (1.0 - u * u)).max(1.5);
                            bowl.push(Pos2::new(
                                x_mm_to_px(x),
                                cs_rect.top() + (rem_y / wt) * cs_h,
                            ));
                        }
                        bowl.push(Pos2::new(x_mm_to_px(b[0]), cs_rect.bottom() + 1.0));
                        bowl.push(Pos2::new(x_mm_to_px(a[0]), cs_rect.bottom() + 1.0));
                        p.add(egui::Shape::convex_polygon(
                            bowl,
                            Color32::from_rgb(21, 24, 29),
                            Stroke::new(1.4_f32, col),
                        ));
                    }
                    _ => {
                        for &(a, b) in &def.segments {
                            let pa =
                                Pos2::new(x_mm_to_px(a[0]), cs_rect.top() + (a[1] / wt) * cs_h);
                            let pb =
                                Pos2::new(x_mm_to_px(b[0]), cs_rect.top() + (b[1] / wt) * cs_h);
                            p.line_segment([pa, pb], Stroke::new(3.0_f32, col));
                        }
                    }
                }
            }
        }

        let probe_surf_y = if self.state.coating_thickness_mm > 0.05 {
            cs_rect.top() - (self.state.coating_thickness_mm * (cs_h / wt)).clamp(2.5, 9.0)
        } else {
            cs_rect.top()
        };
        self.draw_probe_2d(
            &p,
            x_mm_to_px(self.state.tx_x_mm),
            probe_surf_y,
            px_per_mm_x,
            self.state.probe_dir_right,
        );
        if self.state.mode == SimMode::Tofd
            || matches!(
                self.state.probe_mode,
                ProbeMode::ThroughTransmission | ProbeMode::TandemPitchCatch
            )
        {
            self.draw_probe_2d(
                &p,
                x_mm_to_px(self.state.rx_x_mm),
                probe_surf_y,
                px_per_mm_x,
                !self.state.probe_dir_right,
            );
        }

        if self.state.show_bscan_strip {
            self.draw_bscan_overlay(&p, avail);
        }
        match self.state.mode {
            SimMode::Strip => self.draw_strip_overlay(ui, avail),
            SimMode::Tofd => self.draw_tofd_overlay(ui, avail),
            _ => {}
        }
    }

    fn draw_bscan_overlay(&self, p: &egui::Painter, avail: Rect) {
        let h = 56.0_f32;
        let br = Rect::from_min_max(
            Pos2::new(avail.left() + 18.0, avail.bottom() - h - 6.0),
            Pos2::new(avail.right() - 18.0, avail.bottom() - 6.0),
        );
        p.rect(
            br,
            CornerRadius::same(5),
            Color32::from_rgba_unmultiplied(12, 15, 20, 235),
            Stroke::new(1.0_f32, STUDIO_BORDER),
            StrokeKind::Inside,
        );
        p.text(
            Pos2::new(br.left() + 8.0, br.top() + 9.0),
            Align2::LEFT_CENTER,
            "LIVE CORROSION / THICKNESS B-SCAN PROFILE (0 – 25 mm)",
            FontId::proportional(9.2),
            Color32::from_rgb(95, 225, 255),
        );
        let plot = Rect::from_min_max(
            Pos2::new(br.left() + 8.0, br.top() + 17.0),
            Pos2::new(br.right() - 8.0, br.bottom() - 4.0),
        );
        let mut pts = Vec::new();
        for s in &self.state.bscan_trace {
            let fx = ((s.x_mm + 115.0) / 230.0).clamp(0.0, 1.0);
            let fy = (s.thickness_mm / 25.0).clamp(0.0, 1.0);
            let pt = Pos2::new(
                plot.left() + fx * plot.width(),
                plot.top() + fy * plot.height(),
            );
            p.circle_filled(pt, 2.0, Color32::from_rgb(75, 250, 130));
            pts.push(pt);
        }
        if pts.len() >= 2 {
            p.add(egui::Shape::line(
                pts,
                Stroke::new(1.4_f32, Color32::from_rgb(55, 225, 120)),
            ));
        }
    }

    fn draw_weld_bevel(
        &self,
        p: &egui::Painter,
        cs_rect: Rect,
        x_mm_to_px: impl Fn(f32) -> f32,
        _cs_h: f32,
    ) {
        let wt = self.state.wall_thickness_mm;
        let top_w = 4.5 + wt * 0.24;
        let root_w = 2.0_f32;
        let mis = self.state.misalignment_mm;
        let poly = vec![
            Pos2::new(x_mm_to_px(-top_w), cs_rect.top()),
            Pos2::new(x_mm_to_px(top_w), cs_rect.top()),
            Pos2::new(x_mm_to_px(root_w + mis), cs_rect.bottom()),
            Pos2::new(x_mm_to_px(-root_w + mis), cs_rect.bottom()),
        ];
        p.add(egui::Shape::convex_polygon(
            poly,
            WELD_2D,
            Stroke::new(1.0_f32, Color32::from_rgb(40, 44, 52)),
        ));
        if !self.state.flush_cap {
            let cap_pts = vec![
                Pos2::new(x_mm_to_px(-top_w - 2.0), cs_rect.top()),
                Pos2::new(x_mm_to_px(-top_w * 0.5), cs_rect.top() - 4.0),
                Pos2::new(x_mm_to_px(top_w * 0.5), cs_rect.top() - 4.0),
                Pos2::new(x_mm_to_px(top_w + 2.0), cs_rect.top()),
            ];
            p.add(egui::Shape::convex_polygon(
                cap_pts,
                WELD_2D,
                Stroke::new(1.0_f32, Color32::BLACK),
            ));
        }
    }

    /// Draws accurate 2D transducer housing matchingCrystal Diameter, Shoe/Wedge vs Direct Contact, and Couplant!
    fn draw_probe_2d(
        &self,
        p: &egui::Painter,
        cx: f32,
        surface_y: f32,
        px_per_mm: f32,
        dir_right: bool,
    ) {
        let half_crys = ((self.state.crystal_dia_mm * 0.5) * px_per_mm).clamp(9.0, 28.0);
        let col = self.state.wedge_shoe.color();

        if let Some(c_col) = self.state.couplant.film_color() {
            let pad_w = if self.state.wedge_shoe.is_angled() {
                half_crys + 7.0
            } else {
                half_crys
            };
            p.rect_filled(
                Rect::from_min_max(
                    Pos2::new(cx - pad_w, surface_y - 2.5),
                    Pos2::new(cx + pad_w, surface_y),
                ),
                CornerRadius::ZERO,
                c_col,
            );
        }

        if !self.state.wedge_shoe.is_angled() {
            // Cylindrical straight-beam / Dual TR / Delay-line housing (NO angled wedge!)
            let body = Rect::from_min_max(
                Pos2::new(cx - half_crys, surface_y - 24.0),
                Pos2::new(cx + half_crys, surface_y - 2.0),
            );
            p.rect(
                body,
                CornerRadius::same(2),
                Color32::from_rgb(56, 62, 74),
                Stroke::new(1.2_f32, col),
                StrokeKind::Inside,
            );
            if self.state.wedge_shoe.is_dual_tr() {
                p.line_segment(
                    [
                        Pos2::new(cx, body.top() + 3.0),
                        Pos2::new(cx, body.bottom()),
                    ],
                    Stroke::new(1.5_f32, Color32::from_rgb(45, 225, 225)),
                );
            } else if self.state.wedge_shoe.is_delay_line() {
                let dl = Rect::from_min_max(
                    Pos2::new(cx - half_crys + 1.0, surface_y - 11.0),
                    Pos2::new(cx + half_crys - 1.0, surface_y - 2.0),
                );
                p.rect_filled(dl, CornerRadius::ZERO, Color32::from_rgb(225, 188, 118));
            }
        } else {
            // Angled Rexolite / Perspex Wedge Shoe ("Sepatu") + Crystal on top!
            let hw = half_crys + 7.0;
            let h_front = 12.0_f32;
            let h_back = 25.0_f32;
            let (hl, hr) = if dir_right {
                (h_back, h_front)
            } else {
                (h_front, h_back)
            };
            let shoe_col = if matches!(
                self.state.wedge_shoe,
                WedgeShoe::Perspex45 | WedgeShoe::Perspex60 | WedgeShoe::Perspex70
            ) {
                Color32::from_rgb(180, 220, 245)
            } else {
                Color32::from_rgb(222, 184, 118)
            };
            let pts = vec![
                Pos2::new(cx - hw, surface_y - 2.0),
                Pos2::new(cx - hw, surface_y - hl),
                Pos2::new(cx + hw, surface_y - hr),
                Pos2::new(cx + hw, surface_y - 2.0),
            ];
            p.add(egui::Shape::convex_polygon(
                pts,
                shoe_col,
                Stroke::new(1.2_f32, Color32::BLACK),
            ));
            // Colored transducer cap on the sloped back
            let cap_x = if dir_right { cx - 5.0 } else { cx + 5.0 };
            p.rect(
                Rect::from_center_size(
                    Pos2::new(cap_x, surface_y - 23.0),
                    Vec2::new(half_crys * 1.3, 9.0),
                ),
                CornerRadius::same(2),
                col,
                Stroke::new(1.0_f32, Color32::BLACK),
                StrokeKind::Inside,
            );
            // White beam index line at cx
            p.line_segment(
                [
                    Pos2::new(cx, surface_y - 2.0),
                    Pos2::new(cx, surface_y - 9.0),
                ],
                Stroke::new(1.6_f32, Color32::WHITE),
            );
        }
    }

    fn draw_calibration_block_view(
        &self,
        p: &egui::Painter,
        avail: Rect,
        sim_frame: &SimFrame,
        cx: f32,
        scale: f32,
        x_offset_mm: f32,
    ) {
        let base_y = avail.top() + 52.0;
        let to_px = |x_mm: f32, y_mm: f32| -> Pos2 {
            Pos2::new(cx + (x_mm + x_offset_mm) * scale, base_y + y_mm * scale)
        };
        p.text(
            Pos2::new(avail.center().x, avail.top() + 14.0),
            Align2::CENTER_CENTER,
            format!(
                "2D CAD CALIBRATION BLOCK: {}  •  {}  (Drag Probe | Right-Click: Flip Direction)",
                self.state.cal_block.label(),
                self.state.active_material().short_label()
            ),
            FontId::proportional(11.0),
            Color32::from_rgb(138, 208, 255),
        );

        let mat_col = self.state.active_material().base_color_3d();

        match self.state.cal_block {
            CalBlock::V1 => {
                if self.state.v1_flat_25mm {
                    let r = Rect::from_min_max(to_px(-150.0, 0.0), to_px(150.0, 25.0));
                    p.rect(
                        r,
                        CornerRadius::ZERO,
                        mat_col,
                        Stroke::new(1.4_f32, Color32::WHITE),
                        StrokeKind::Inside,
                    );
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "IIW TYPE 1 FLAT — 25.0 mm THICKNESS (BWE @ 25, 50, 75, 100 mm)",
                        FontId::proportional(10.2),
                        Color32::BLACK,
                    );
                } else {
                    // EXACT IIW TYPE 1 / V1 CAD SILHOUETTE MATCHING USER PHOTO #1!
                    // Left rect [-150..+50, 0..100], 2mm slot [+50..+52, 0..85], 91mm shelf [+52..+91.46, 0..91], R100 arc to (+150, 0)!
                    p.rect_filled(
                        Rect::from_min_max(to_px(-150.0, 0.0), to_px(50.0, 100.0)),
                        CornerRadius::ZERO,
                        mat_col,
                    );
                    p.rect_filled(
                        Rect::from_min_max(to_px(50.0, 0.0), to_px(52.0, 85.0)),
                        CornerRadius::ZERO,
                        mat_col,
                    );
                    let max_a = (91.0_f32 / 100.0).asin();
                    let mut quad = vec![to_px(52.0, 0.0), to_px(52.0, 91.0)];
                    for i in 0..=24 {
                        let a = max_a * (1.0 - i as f32 / 24.0);
                        quad.push(to_px(50.0 + 100.0 * a.cos(), 100.0 * a.sin()));
                    }
                    p.add(egui::Shape::convex_polygon(quad, mat_col, Stroke::NONE));

                    // Crisp continuous perimeter outline
                    let mut outline = vec![to_px(-150.0, 0.0), to_px(150.0, 0.0)];
                    for i in 0..=24 {
                        let a = (i as f32 / 24.0) * max_a;
                        outline.push(to_px(50.0 + 100.0 * a.cos(), 100.0 * a.sin()));
                    }
                    outline.push(to_px(52.0, 91.0));
                    outline.push(to_px(52.0, 85.0));
                    outline.push(to_px(50.0, 85.0));
                    outline.push(to_px(50.0, 100.0));
                    outline.push(to_px(-150.0, 100.0));
                    outline.push(to_px(-150.0, 0.0));
                    p.add(egui::Shape::line(
                        outline,
                        Stroke::new(1.5_f32, Color32::from_rgb(228, 234, 242)),
                    ));

                    // Ø50.0 mm Hole at x_b = 38.1 -> x = -111.9, y = 35.0 (or 65.0 if flipped)
                    let hy = if self.state.v1_flipped_bottom {
                        65.0
                    } else {
                        35.0
                    };
                    let sy = if self.state.v1_flipped_bottom {
                        15.0
                    } else {
                        85.0
                    };
                    let hc = to_px(-111.9, hy);
                    let hole_fill = if self.state.v1_perspex_insert {
                        Color32::from_rgba_unmultiplied(185, 222, 246, 225)
                    } else {
                        Color32::from_rgb(21, 24, 29)
                    };
                    p.circle_filled(hc, 25.0 * scale, hole_fill);
                    p.circle_stroke(hc, 25.0 * scale, Stroke::new(1.4_f32, Color32::WHITE));
                    if self.state.v1_perspex_insert {
                        p.text(
                            hc,
                            Align2::CENTER_CENTER,
                            "Ø50\nPerspex",
                            FontId::proportional(8.5),
                            Color32::BLACK,
                        );
                    }

                    // Ø1.5 mm SDH at (-111.9, sy) directly aligned under Ø50 hole!
                    let sdh = to_px(-111.9, sy);
                    p.circle_filled(sdh, (1.2 * scale).max(2.6), Color32::from_rgb(18, 22, 26));
                    p.circle_stroke(
                        sdh,
                        (1.2 * scale).max(2.6),
                        Stroke::new(1.1_f32, Color32::from_rgb(70, 225, 255)),
                    );

                    // Engraved R100 zero index mark + 60°/65°/70°/75° top angle scale!
                    let idx0 = to_px(50.0, 0.0);
                    p.line_segment(
                        [Pos2::new(idx0.x, idx0.y), Pos2::new(idx0.x, idx0.y + 9.0)],
                        Stroke::new(2.0_f32, Color32::YELLOW),
                    );
                    p.text(
                        Pos2::new(idx0.x, idx0.y + 15.0),
                        Align2::CENTER_CENTER,
                        "0 (200mm)",
                        FontId::proportional(8.5),
                        Color32::YELLOW,
                    );

                    for &ang in &[60.0_f32, 65.0, 70.0, 75.0] {
                        let ax = -111.9 + hy * ang.to_radians().tan();
                        if ax < 46.0 {
                            let mp = to_px(ax, 0.0);
                            p.line_segment(
                                [mp, Pos2::new(mp.x, mp.y + 6.0)],
                                Stroke::new(1.1_f32, Color32::BLACK),
                            );
                            p.text(
                                Pos2::new(mp.x, mp.y + 12.0),
                                Align2::CENTER_CENTER,
                                format!("{}°", ang as i32),
                                FontId::proportional(8.0),
                                Color32::BLACK,
                            );
                        }
                    }
                    p.text(
                        to_px(-30.0, 44.0),
                        Align2::CENTER_CENTER,
                        "IIW TYPE 1 CALIBRATION BLOCK\n1018 STEEL",
                        FontId::proportional(9.2),
                        Color32::from_rgb(24, 28, 34),
                    );
                    p.text(
                        to_px(66.0, 82.0),
                        Align2::CENTER_CENTER,
                        "85 / 91",
                        FontId::proportional(8.0),
                        Color32::BLACK,
                    );
                    p.text(
                        to_px(108.0, 52.0),
                        Align2::CENTER_CENTER,
                        "R100",
                        FontId::proportional(9.5),
                        Color32::BLACK,
                    );
                }
            }

            CalBlock::V2 => {
                // EXACT ISO 7963 V2 SILHOUETTE MATCHING USER PHOTO #2 (Sloped tangent bottom + (-2.5, 20) hole)!
                let mut pts = Vec::new();
                let max_r50 = (43.0_f32 / 50.0).asin();
                for i in 0..=20 {
                    let a = (i as f32 / 20.0) * max_r50;
                    pts.push(to_px(50.0 * a.cos(), 50.0 * a.sin()));
                }
                // Tangent straight edge from (25.51, 43.0) up-left to (-12.24, 21.80)
                pts.push(to_px(-12.24, 21.80));
                let ang_tan = (21.80_f32 / 25.0).asin();
                for i in 1..=16 {
                    let a = ang_tan * (1.0 - i as f32 / 16.0);
                    pts.push(to_px(-25.0 * a.cos(), 25.0 * a.sin()));
                }
                p.add(egui::Shape::convex_polygon(
                    pts,
                    mat_col,
                    Stroke::new(1.5_f32, Color32::from_rgb(228, 234, 242)),
                ));

                // Reference Hole at (-2.5, 20.0)
                let hc = to_px(-2.5, 20.0);
                let hr = (if self.state.v2_hole_5mm { 2.5 } else { 0.85 }) * scale;
                p.circle_filled(hc, hr.max(2.6), Color32::from_rgb(21, 24, 29));
                p.circle_stroke(hc, hr.max(2.6), Stroke::new(1.2_f32, Color32::WHITE));

                let idx0 = to_px(0.0, 0.0);
                p.line_segment(
                    [idx0, Pos2::new(idx0.x, idx0.y + 8.0)],
                    Stroke::new(2.0_f32, Color32::YELLOW),
                );
                for &ang in &[35.0_f32, 40.0, 50.0, 60.0, 65.0] {
                    let ax = -2.5 + 20.0 * ang.to_radians().tan();
                    if ax < 47.0 {
                        let mp = to_px(ax, 0.0);
                        p.line_segment(
                            [mp, Pos2::new(mp.x, mp.y + 5.5)],
                            Stroke::new(1.0_f32, Color32::BLACK),
                        );
                        p.text(
                            Pos2::new(mp.x, mp.y + 11.0),
                            Align2::CENTER_CENTER,
                            format!("{}°", ang as i32),
                            FontId::proportional(7.8),
                            Color32::BLACK,
                        );
                    }
                }
                p.text(
                    to_px(18.0, 21.0),
                    Align2::CENTER_CENTER,
                    format!("V2\n{}", self.state.v2_material.short_label()),
                    FontId::proportional(9.5),
                    Color32::from_rgb(22, 26, 32),
                );
            }

            CalBlock::Asme => {
                let wt = self.state.wall_thickness_mm.clamp(10.0, 60.0);
                let y_scale = (scale * 1.45).min((avail.bottom() - base_y - 18.0) / wt);
                let blk = Rect::from_min_max(
                    Pos2::new(cx - 115.0 * scale, base_y),
                    Pos2::new(cx + 115.0 * scale, base_y + wt * y_scale),
                );
                p.rect(
                    blk,
                    CornerRadius::ZERO,
                    mat_col,
                    Stroke::new(1.4_f32, Color32::WHITE),
                    StrokeKind::Inside,
                );
                for &(hx, frac, lbl) in &[
                    (-25.0_f32, 0.25_f32, "1/4T"),
                    (0.0, 0.50, "1/2T"),
                    (25.0, 0.75, "3/4T"),
                ] {
                    let hc = Pos2::new(cx + hx * scale, base_y + wt * frac * y_scale);
                    p.circle_filled(hc, 4.2, Color32::from_rgb(21, 24, 29));
                    p.circle_stroke(
                        hc,
                        4.2,
                        Stroke::new(1.3_f32, Color32::from_rgb(60, 225, 255)),
                    );
                    p.text(
                        Pos2::new(hc.x, hc.y - 9.0),
                        Align2::CENTER_CENTER,
                        lbl,
                        FontId::proportional(8.8),
                        Color32::BLACK,
                    );
                }
                let od_n = Pos2::new(cx + 70.0 * scale, base_y);
                let id_n = Pos2::new(cx - 70.0 * scale, blk.bottom());
                p.line_segment(
                    [od_n, Pos2::new(od_n.x, od_n.y + 6.0)],
                    Stroke::new(2.2_f32, Color32::YELLOW),
                );
                p.line_segment(
                    [id_n, Pos2::new(id_n.x, id_n.y - 6.0)],
                    Stroke::new(2.2_f32, Color32::YELLOW),
                );

                if self.state.show_beam && self.state.couplant != CouplantType::NoneAir {
                    for r in &sim_frame.rays {
                        let a = Pos2::new(cx + r.p0[0] * scale, base_y + r.p0[1] * y_scale);
                        let b = Pos2::new(cx + r.p1[0] * scale, base_y + r.p1[1] * y_scale);
                        p.line_segment(
                            [a, b],
                            Stroke::new(1.6_f32, Color32::from_rgb(65, 255, 115)),
                        );
                    }
                }
                self.draw_probe_2d(
                    p,
                    cx + self.state.tx_x_mm * scale,
                    base_y,
                    scale,
                    self.state.probe_dir_right,
                );
                return;
            }

            CalBlock::StepWedge => {
                let y_scale = (scale * 1.5).min((avail.bottom() - base_y - 20.0) / 26.0);
                for s in 0..5 {
                    let x0 = cx + (-100.0 + s as f32 * 40.0) * scale;
                    let h = (s + 1) as f32 * 5.0 * y_scale;
                    let r = Rect::from_min_size(Pos2::new(x0, base_y), Vec2::new(40.0 * scale, h));
                    p.rect(
                        r,
                        CornerRadius::ZERO,
                        mat_col,
                        Stroke::new(1.3_f32, Color32::WHITE),
                        StrokeKind::Inside,
                    );
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        format!("{} mm", (s + 1) * 5),
                        FontId::proportional(9.5),
                        Color32::BLACK,
                    );
                }
                if self.state.show_beam && self.state.couplant != CouplantType::NoneAir {
                    for r in &sim_frame.rays {
                        let a = Pos2::new(cx + r.p0[0] * scale, base_y + r.p0[1] * y_scale);
                        let b = Pos2::new(cx + r.p1[0] * scale, base_y + r.p1[1] * y_scale);
                        p.line_segment(
                            [a, b],
                            Stroke::new(1.8_f32, Color32::from_rgb(65, 255, 115)),
                        );
                    }
                }
                self.draw_probe_2d(
                    p,
                    cx + self.state.tx_x_mm * scale,
                    base_y,
                    scale,
                    self.state.probe_dir_right,
                );
                return;
            }

            CalBlock::CorrosionBlock => {
                let y_scale = (scale * 1.8).min((avail.bottom() - base_y - 72.0).max(40.0) / 22.0);
                // Optional top coating
                let mut surf_y = base_y;
                if self.state.coating_thickness_mm > 0.05 {
                    let ch = (self.state.coating_thickness_mm * y_scale).clamp(3.0, 9.0);
                    p.rect_filled(
                        Rect::from_min_max(
                            Pos2::new(cx - 110.0 * scale, base_y - ch),
                            Pos2::new(cx + 110.0 * scale, base_y),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(46, 150, 108),
                    );
                    surf_y = base_y - ch;
                }
                let slices = 88;
                for i in 0..slices {
                    let x0 = -110.0 + (i as f32 / slices as f32) * 220.0;
                    let x1 = -110.0 + ((i + 1) as f32 / slices as f32) * 220.0;
                    let (bw0, _, _) = corrosion_block_profile_at(x0);
                    let (bw1, _, _) = corrosion_block_profile_at(x1);
                    let q = vec![
                        Pos2::new(cx + x0 * scale, base_y),
                        Pos2::new(cx + x1 * scale, base_y),
                        Pos2::new(cx + x1 * scale, base_y + bw1 * y_scale),
                        Pos2::new(cx + x0 * scale, base_y + bw0 * y_scale),
                    ];
                    p.add(egui::Shape::convex_polygon(q, mat_col, Stroke::NONE));
                }
                // FBH blind holes from ID
                for &(fx, fd, fdia) in &[(12.0_f32, 9.5_f32, 4.2_f32), (38.0, 11.5, 2.5)] {
                    let hw = (fdia * 0.5 * scale).max(3.0);
                    let r = Rect::from_min_max(
                        Pos2::new(cx + fx * scale - hw, base_y + fd * y_scale),
                        Pos2::new(cx + fx * scale + hw, base_y + 16.0 * y_scale + 1.0),
                    );
                    p.rect_filled(r, CornerRadius::ZERO, Color32::from_rgb(21, 24, 29));
                    p.rect_stroke(
                        r,
                        CornerRadius::ZERO,
                        Stroke::new(1.2_f32, Color32::from_rgb(65, 225, 255)),
                        StrokeKind::Inside,
                    );
                }
                p.text(
                    Pos2::new(cx - 82.0 * scale, base_y + 10.0 * y_scale),
                    Align2::CENTER_CENTER,
                    "20mm Clean",
                    FontId::proportional(8.8),
                    Color32::BLACK,
                );
                p.text(
                    Pos2::new(cx - 30.0 * scale, base_y + 7.5 * y_scale),
                    Align2::CENTER_CENTER,
                    "Erosion\n12.4mm",
                    FontId::proportional(8.5),
                    Color32::BLACK,
                );
                p.text(
                    Pos2::new(cx + 25.0 * scale, base_y + 5.5 * y_scale),
                    Align2::CENTER_CENTER,
                    "FBH Pits",
                    FontId::proportional(8.5),
                    Color32::BLACK,
                );
                p.text(
                    Pos2::new(cx + 82.0 * scale, base_y + 5.5 * y_scale),
                    Align2::CENTER_CENTER,
                    "ID Pitting",
                    FontId::proportional(8.5),
                    Color32::BLACK,
                );

                if self.state.show_beam && self.state.couplant != CouplantType::NoneAir {
                    for r in &sim_frame.rays {
                        let a = Pos2::new(cx + r.p0[0] * scale, base_y + r.p0[1] * y_scale);
                        let b = Pos2::new(cx + r.p1[0] * scale, base_y + r.p1[1] * y_scale);
                        p.line_segment(
                            [a, b],
                            Stroke::new(1.8_f32, Color32::from_rgb(65, 255, 115)),
                        );
                    }
                }
                self.draw_probe_2d(
                    p,
                    cx + self.state.tx_x_mm * scale,
                    surf_y,
                    scale,
                    self.state.probe_dir_right,
                );
                return;
            }
            CalBlock::None => {}
        }

        if self.state.show_beam && self.state.couplant != CouplantType::NoneAir {
            for r in &sim_frame.rays {
                let a = to_px(r.p0[0], r.p0[1]);
                let b = to_px(r.p1[0], r.p1[1]);
                let st = if r.is_center {
                    Stroke::new(1.8_f32, Color32::from_rgb(65, 255, 115))
                } else {
                    Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(105, 225, 255, 145))
                };
                p.line_segment([a, b], st);
            }
        }
        self.draw_probe_2d(
            p,
            to_px(self.state.tx_x_mm, 0.0).x,
            base_y,
            scale,
            self.state.probe_dir_right,
        );
    }

    fn draw_strip_overlay(&mut self, ui: &mut egui::Ui, avail: Rect) {
        let strip_rect = Rect::from_min_max(
            Pos2::new(avail.left() + 8.0, avail.top() + 8.0),
            Pos2::new(avail.left() + 255.0, avail.bottom() - 8.0),
        );
        let p = ui.painter();
        p.rect_filled(
            strip_rect,
            CornerRadius::same(6),
            Color32::from_rgb(14, 16, 20),
        );
        p.rect_stroke(
            strip_rect,
            CornerRadius::same(6),
            Stroke::new(1.2_f32, STUDIO_ACCENT),
            StrokeKind::Inside,
        );
        let cscan = Rect::from_min_max(
            Pos2::new(strip_rect.left() + 8.0, strip_rect.top() + 22.0),
            Pos2::new(strip_rect.right() - 8.0, strip_rect.bottom() - 8.0),
        );
        p.text(
            Pos2::new(strip_rect.center().x, strip_rect.top() + 11.0),
            Align2::CENTER_CENTER,
            "AUT STRIP & C-SCAN MAP",
            FontId::proportional(9.5),
            Color32::WHITE,
        );
        let n = self.cached_strip.len().max(1);
        let row_h = (cscan.height() / n as f32).max(1.0);
        for (i, row) in self.cached_strip.iter().enumerate() {
            let y = cscan.top() + (i as f32 / n as f32) * cscan.height();
            let bin_w = cscan.width() / 32.0;
            for (bi, &bv) in row.map_bins.iter().enumerate() {
                p.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(cscan.left() + bi as f32 * bin_w, y),
                        Vec2::new(bin_w + 0.5, row_h + 0.5),
                    ),
                    CornerRadius::ZERO,
                    map_amplitude_color(bv, self.state.color_map_scheme),
                );
            }
        }
    }

    fn draw_tofd_overlay(&mut self, ui: &mut egui::Ui, avail: Rect) {
        let tofd_rect = Rect::from_min_max(
            Pos2::new(avail.left() + 8.0, avail.top() + 8.0),
            Pos2::new(avail.left() + 255.0, avail.bottom() - 8.0),
        );
        let p = ui.painter();
        p.rect_filled(tofd_rect, CornerRadius::same(6), Color32::BLACK);
        p.rect_stroke(
            tofd_rect,
            CornerRadius::same(6),
            Stroke::new(1.2_f32, STUDIO_ACCENT),
            StrokeKind::Inside,
        );
        let dscan = Rect::from_min_max(
            Pos2::new(tofd_rect.left() + 6.0, tofd_rect.top() + 22.0),
            Pos2::new(tofd_rect.right() - 6.0, tofd_rect.bottom() - 6.0),
        );
        p.text(
            Pos2::new(tofd_rect.center().x, tofd_rect.top() + 11.0),
            Align2::CENTER_CENTER,
            "TOFD GREYSCALE B/D-SCAN",
            FontId::proportional(9.5),
            Color32::WHITE,
        );
        p.rect_filled(dscan, CornerRadius::ZERO, Color32::from_rgb(128, 128, 128));
        let nrows = self.cached_tofd.len().max(1);
        let row_h = (dscan.height() / nrows as f32).max(1.0);
        for (ri, col) in self.cached_tofd.iter().enumerate() {
            let y = dscan.top() + (ri as f32 / nrows as f32) * dscan.height();
            let ncols = col.rf_samples.len().max(1);
            let cw = (dscan.width() / ncols as f32).max(1.0);
            for (ci, &v) in col.rf_samples.iter().enumerate() {
                if v.abs() > 0.03 {
                    let g = (128.0 + v * 126.0).clamp(0.0, 255.0) as u8;
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(dscan.left() + ci as f32 * cw, y),
                            Vec2::new(cw + 0.6, row_h + 0.6),
                        ),
                        CornerRadius::ZERO,
                        Color32::from_rgb(g, g, g),
                    );
                }
            }
        }
    }

    fn draw_tky_workspace(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(avail, Sense::click_and_drag());
        if resp.dragged() {
            self.state.tky_probe_t =
                (self.state.tky_probe_t + resp.drag_delta().x * 0.003).clamp(0.05, 0.95);
        }
        let p = ui.painter();
        p.rect_filled(avail, CornerRadius::ZERO, STUDIO_CANVAS);
        p.text(
            Pos2::new(avail.center().x, avail.top() + 20.0),
            Align2::CENTER_CENTER,
            "T-K-Y TUBULAR BRANCH JOINT UT — Drag horizontally to scan brace wall",
            FontId::proportional(12.0),
            STUDIO_TEXT,
        );
        let c = avail.center();
        p.rect(
            Rect::from_center_size(Pos2::new(c.x, c.y + 60.0), Vec2::new(340.0, 42.0)),
            CornerRadius::ZERO,
            STEEL_2D,
            Stroke::new(1.4_f32, Color32::WHITE),
            StrokeKind::Inside,
        );
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(c.x - 45.0, c.y + 39.0),
                Pos2::new(c.x + 85.0, c.y - 95.0),
                Pos2::new(c.x + 120.0, c.y - 95.0),
                Pos2::new(c.x - 10.0, c.y + 39.0),
            ],
            STEEL_2D,
            Stroke::new(1.4_f32, Color32::WHITE),
        ));
    }

    fn draw_sizing_window(&mut self, ctx: &egui::Context, sim_frame: &SimFrame) {
        let mut open = self.state.show_size_tool;
        egui::Window::new("6 dB Drop & Flaw Evaluation")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Gate 1 Peak: {:.1}% FSH  |  Sound Path: {:.2} mm",
                    sim_frame.amp_gate_peak_pct, sim_frame.amp_gate_path_mm
                ));
                ui.label(format!(
                    "Depth d: {:.2} mm  |  Surface Projection: {:.2} mm",
                    sim_frame.amp_gate_depth_mm, sim_frame.amp_gate_surf_mm
                ));
                if let Some(db) = sim_frame.gate1_db_vs_dac {
                    ui.label(format!("Amplitude vs DAC: {:+.1} dB", db));
                }
                ui.separator();
                ui.label("6 dB Drop Length Sizing: Peak flaw echo, note probe X where amplitude drops by -6 dB (50% of peak) on left and right edges.");
            });
        self.state.show_size_tool = open;
    }

    fn draw_help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.state.show_help;
        egui::Window::new("EPOCH XT Controls & Real UT Physics Guide")
            .open(&mut open)
            .default_width(480.0)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Olympus EPOCH XT Quick Controls").strong());
                ui.label("• Click any parameter cell on the LCD (or press GAIN, RANGE, VEL, ZERO, ANGLE, GATES, PULSER, RCVR) and spin Mouse Scroll Wheel or press ▲/▼/◄/►.");
                ui.label("• 2nd F + GAIN = Lock REF GAIN  |  2nd F + VEL = Reject  |  2nd F + RANGE = Delay  |  2nd F + ZERO = Gate 1 ZOOM.");
                ui.label("• Couplant Physics: Try switching Couplant to 'Dry / No Couplant' — air impedance mismatch blocks all specimen echoes!");
                ui.label("• Snell's Law: Switch material from CS 1018 to SS 304 or Cast Iron — angle beam refraction updates automatically.");
                ui.label("• Echo-to-Echo (E-to-E): Add Paint Coating (e.g. 1.0 mm) on Corrosion Block, enable E-to-E (F4), place Gate 1 on B1 & Gate 2 on B2 to read true bare-steel thickness!");
            });
        self.state.show_help = open;
    }

    fn draw_about_window(&mut self, ctx: &egui::Context) {
        let logo_id = self.ensure_logo_texture(ctx);
        let mut open = self.state.show_about;
        egui::Window::new("About UTX")
            .open(&mut open)
            .resizable(false)
            .default_width(380.0)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(tid) = logo_id {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(76.0, 76.0), Sense::hover());
                        ui.painter().rect_filled(
                            r,
                            CornerRadius::same(16),
                            Color32::from_rgb(15, 22, 34),
                        );
                        ui.painter().rect_stroke(
                            r,
                            CornerRadius::same(16),
                            Stroke::new(1.5_f32, STUDIO_ACCENT),
                            StrokeKind::Inside,
                        );
                        ui.painter().image(
                            tid,
                            r.shrink(10.0),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.add_space(6.0);
                    ui.heading(APP_NAME);
                    ui.label(
                        egui::RichText::new(format!(
                            "3D Ultrasonic NDT & EPOCH XT Workstation (v{} Stable • by {})",
                            APP_VERSION, APP_AUTHOR
                        ))
                        .color(Color32::from_rgb(135, 200, 255))
                        .strong(),
                    );
                });
                ui.add_space(6.0);
                ui.separator();
                ui.label("Source-available, non-commercial educational Ultrasonic Testing simulator built in Rust + egui.");
                ui.label("Features real-time 6x supersampled RF synthesis, acoustic impedance & couplant modeling, Snell's law wedges, ISO 2400 (V1) / ISO 7963 (V2) / ASME T-434.2.1 blocks, ASME B36.10M pipe schedules, and Corrosion B-Scan.");
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new("License: LicenseRef-UTStudio-NC-SA")
                        .strong(),
                );
                ui.label("Source-available for permitted non-commercial use. Attribution, LICENSE, and NOTICE must be retained. Commercial licensing requires permission from the copyright holder.");
                ui.colored_label(
                    Color32::from_rgb(238, 154, 50),
                    "Educational simulator only — not a certified field inspection instrument.",
                );
                ui.add_space(4.0);
                ui.hyperlink_to(APP_REPO_SHORT, APP_REPO_URL);
            });
        self.state.show_about = open;
    }
}
