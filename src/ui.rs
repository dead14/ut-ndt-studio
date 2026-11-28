use crate::instrument_xt::{draw_digital_xt_pro, record_dac_point_from_gate1};
use crate::model::*;
use crate::physics::*;
use crate::viewer3d::draw_3d_viewport;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

// Modern Adobe Creative Cloud-inspired Dark Studio Palette
const ADOBE_BG: Color32 = Color32::from_rgb(30, 30, 34);
const ADOBE_PANEL: Color32 = Color32::from_rgb(38, 39, 44);
const ADOBE_HEADER: Color32 = Color32::from_rgb(46, 48, 54);
const ADOBE_BORDER: Color32 = Color32::from_rgb(64, 67, 75);
const ADOBE_ACCENT: Color32 = Color32::from_rgb(38, 128, 235);
const ADOBE_TEXT: Color32 = Color32::from_rgb(228, 232, 238);
const ADOBE_MUTED: Color32 = Color32::from_rgb(154, 160, 170);

const STEEL_GREY: Color32 = Color32::from_rgb(120, 128, 138);
const WELD_GREY: Color32 = Color32::from_rgb(154, 162, 174);
const CRT_BLUE: Color32 = Color32::from_rgb(0, 18, 198);
const CRT_TEAL: Color32 = Color32::from_rgb(20, 78, 78);

pub struct UtApp {
    pub state: SimState,
    pub peak_trace: Vec<f32>,
    pub frozen_frame: Option<SimFrame>,
    pub cached_strip: Vec<StripRow>,
    pub cached_tofd: Vec<TofdColumn>,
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
        Self {
            state,
            peak_trace: vec![0.0; ASCAN_SAMPLES],
            frozen_frame: None,
            cached_strip,
            cached_tofd,
            strip_dirty: false,
            defect_drag_start: None,
            screenshot_target,
            screenshot_frames: 0,
            screenshot_requested: false,
            manual_screenshot_path: None,
        }
    }

    fn mark_dirty(&mut self) {
        self.strip_dirty = true;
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
        if ctx.input(|i| i.key_pressed(egui::Key::F9) || i.key_pressed(egui::Key::F10)) {
            self.manual_screenshot_path = Some(std::path::PathBuf::from("ut_screenshot.png"));
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }

        let step_x = 1.5_f32;
        let step_y = 2.0_f32;
        if ctx.input(|i| i.key_down(egui::Key::ArrowLeft)) {
            if shift {
                self.state.rx_x_mm = (self.state.rx_x_mm - step_x).clamp(-124.0, 124.0);
            } else if self.state.mode == SimMode::Tky {
                self.state.tky_probe_t = (self.state.tky_probe_t - 0.01).clamp(0.05, 0.95);
            } else {
                self.state.tx_x_mm = (self.state.tx_x_mm - step_x).clamp(-124.0, 124.0);
            }
            moved = true;
        }
        if ctx.input(|i| i.key_down(egui::Key::ArrowRight)) {
            if shift {
                self.state.rx_x_mm = (self.state.rx_x_mm + step_x).clamp(-124.0, 124.0);
            } else if self.state.mode == SimMode::Tky {
                self.state.tky_probe_t = (self.state.tky_probe_t + 0.01).clamp(0.05, 0.95);
            } else {
                self.state.tx_x_mm = (self.state.tx_x_mm + step_x).clamp(-124.0, 124.0);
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

        if moved && self.state.mode != SimMode::Manual {
            self.mark_dirty();
        }
    }

    fn apply_adobe_dark_theme(ctx: &egui::Context) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = ADOBE_PANEL;
        visuals.window_fill = ADOBE_PANEL;
        visuals.extreme_bg_color = Color32::from_rgb(22, 23, 27);
        visuals.faint_bg_color = Color32::from_rgb(34, 35, 40);
        visuals.selection.bg_fill = ADOBE_ACCENT;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(52, 54, 62);
        visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(46, 48, 55);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(3);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(66, 70, 80);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(3);
        visuals.widgets.active.bg_fill = ADOBE_ACCENT;
        visuals.widgets.active.corner_radius = CornerRadius::same(3);
        visuals.window_corner_radius = CornerRadius::same(5);
        visuals.window_stroke = Stroke::new(1.0_f32, ADOBE_BORDER);
        ctx.set_visuals(visuals);
    }
}

impl eframe::App for UtApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        Self::apply_adobe_dark_theme(ctx);

        // Screenshot capture handler (--screenshot & manual F9/F10)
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
                let res = image::save_buffer(
                    &target,
                    img.as_raw(),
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
            ctx.request_repaint();
            if self.screenshot_frames >= 110 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            } else if self.screenshot_frames >= 200 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        self.handle_keyboard(ctx);

        if self.strip_dirty {
            if self.state.mode == SimMode::Strip {
                self.cached_strip = compute_strip_scan(&self.state, 160);
            } else if self.state.mode == SimMode::Tofd {
                self.cached_tofd = compute_tofd_scan(&self.state, 120, 96);
            }
            self.strip_dirty = false;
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
            } else {
                self.peak_trace.fill(0.0);
            }
            self.frozen_frame = Some(f.clone());
            f
        };

        if self.state.mode == SimMode::Rast {
            let ang = self.state.effective_angle_deg();
            for e in &sim_frame.echoes {
                if e.amp_pct >= 12.0 && e.sound_path_mm > 4.0 && e.sound_path_mm <= 130.0 {
                    let already = self.state.rast_marks.iter().rev().take(24).any(|m| {
                        (m.range_mm - e.sound_path_mm).abs() < 1.2 && (m.angle_deg - ang).abs() < 0.8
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

        // === 1. TOP ADOBE MENU & WORKSPACE BAR ===
        egui::TopBottomPanel::top("adobe_top_bar")
            .exact_height(56.0)
            .frame(
                egui::Frame::new()
                    .fill(ADOBE_HEADER)
                    .stroke(Stroke::new(1.0_f32, ADOBE_BORDER))
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                self.draw_adobe_top_bar(ui, ctx);
            });

        // === 2. BOTTOM ADOBE TELEMETRY FOOTER ===
        egui::TopBottomPanel::bottom("adobe_footer")
            .exact_height(26.0)
            .frame(
                egui::Frame::new()
                    .fill(ADOBE_BG)
                    .stroke(Stroke::new(1.0_f32, ADOBE_BORDER))
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                self.draw_status_bar(ui, &sim_frame);
            });

        // === 3. LEFT ADOBE VERTICAL TOOL RAIL ===
        egui::SidePanel::left("adobe_left_rail")
            .exact_width(60.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(ADOBE_PANEL)
                    .stroke(Stroke::new(1.0_f32, ADOBE_BORDER))
                    .inner_margin(egui::Margin::symmetric(5, 6)),
            )
            .show(ctx, |ui| {
                self.draw_left_tool_rail(ui);
            });

        // === 4. RIGHT ADOBE DOCKED INSTRUMENT & PROPERTIES INSPECTOR ===
        if self.state.show_ut_set {
            egui::SidePanel::right("adobe_right_dock")
                .exact_width(342.0)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(ADOBE_PANEL)
                        .stroke(Stroke::new(1.0_f32, ADOBE_BORDER))
                        .inner_margin(egui::Margin::same(6)),
                )
                .show(ctx, |ui| {
                    self.draw_right_inspector_dock(ui, &sim_frame);
                });
        }

        // === 5. CENTER MULTI-VIEWPORT WORKSPACE (3D Specimen + 2D Engineering View) ===
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(ADOBE_BG).inner_margin(egui::Margin::same(4)))
            .show(ctx, |ui| {
                if self.state.mode == SimMode::Tky {
                    self.draw_tky_workspace(ui, &sim_frame);
                } else {
                    self.draw_center_viewport(ui, &sim_frame);
                }
            });

        // === 6. FLOATING TOOL DIALOGS ===
        if self.state.defect_edit_mode {
            self.draw_defect_editor_window(ctx);
        }
        if self.state.show_size_tool {
            self.draw_sizing_window(ctx, &sim_frame);
        }
        if self.state.show_acc_rej {
            self.draw_acc_rej_window(ctx, &sim_frame);
        }
        if self.state.show_about {
            self.draw_about_window(ctx);
        }
        if self.state.show_help {
            self.draw_help_window(ctx);
        }
    }
}

impl UtApp {
    fn draw_adobe_top_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Row 1: Classic Menu Bar + Adobe Workspace Tabs
        ui.horizontal(|ui| {
            // App Badge ("UT" Adobe-style square tile)
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::new(22.0, 20.0), Sense::hover());
            let bp = ui.painter();
            bp.rect_filled(badge_rect, CornerRadius::same(4), Color32::from_rgb(16, 48, 92));
            bp.rect_stroke(badge_rect, CornerRadius::same(4), Stroke::new(1.2_f32, ADOBE_ACCENT), StrokeKind::Inside);
            bp.text(badge_rect.center(), Align2::CENTER_CENTER, "Ut", FontId::proportional(11.5), Color32::from_rgb(105, 195, 255));

            ui.menu_button("File", |ui| {
                    ui.menu_button("Training Lab (Step-by-Step)", |ui| {
                        if ui.button("Step 1: 0° Straight-Beam Calibration (Step Wedge 5–25mm)").clicked() {
                            self.state.setup_training_stage(1);
                            self.mark_dirty();
                            ui.close_menu();
                        }
                        if ui.button("Step 2: V1 Block (ISO 2400) Index, Angle & Shear Cal").clicked() {
                            self.state.setup_training_stage(2);
                            self.mark_dirty();
                            ui.close_menu();
                        }
                        if ui.button("Step 3: V2 Block (ISO 7963) R50/125 & R25/100 Cal").clicked() {
                            self.state.setup_training_stage(3);
                            self.mark_dirty();
                            ui.close_menu();
                        }
                        if ui.button("Step 4: Build Real ASME DAC Curve (1/4T, 1/2T, 3/4T SDH)").clicked() {
                            self.state.setup_training_stage(4);
                            self.mark_dirty();
                            ui.close_menu();
                        }
                        if ui.button("Step 5: Inspect 3D Pipe Weld with Calibrated DAC").clicked() {
                            self.state.setup_training_stage(5);
                            self.mark_dirty();
                            ui.close_menu();
                        }
                        ui.separator();
                        for (id, lbl) in [
                            ("NormalThickness", "Normal 0° Thickness & Lamination (Seamless Pipe)"),
                            ("Elbow90Test", "3D Elbow 90° Weld Inspection"),
                            ("Elbow45Test", "3D Elbow 45° Inspection"),
                            ("TeeBranchTest", "3D Pipe TEE Branch Inspection"),
                            ("AUTroot", "AUT Root Inspection (Strip/Map)"),
                            ("TOFDSampleDefects", "TOFD Sample Defects (2/3 Rule)"),
                        ] {
                            if ui.button(lbl).clicked() {
                                self.state.load_preset(id);
                                self.mark_dirty();
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button("Save Session (.utsim)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("UT Session", &["utsim", "json"])
                            .set_file_name("session.utsim")
                            .save_file()
                        {
                            if let Ok(s) = serde_json::to_string_pretty(&self.state) {
                                let _ = std::fs::write(&path, s);
                                self.state.status_notice = format!("Saved {}", path.display());
                            }
                        }
                        ui.close_menu();
                    }
                    if ui.button("Load Session / .UTman...").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("UT Files", &["utsim", "json", "UTman", "utman"])
                            .pick_file()
                        {
                            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                            let res = if ext == "utman" {
                                self.state.import_legacy_utman(&path)
                            } else {
                                std::fs::read_to_string(&path)
                                    .map_err(|e| e.to_string())
                                    .and_then(|s| serde_json::from_str::<SimState>(&s).map_err(|e| e.to_string()))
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
                    if ui.button("Save DAC Curve...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("DAC Curve", &["dac", "json"]).set_file_name("curve.dac").save_file() {
                            if let Ok(s) = serde_json::to_string_pretty(&self.state.dac_points) {
                                let _ = std::fs::write(&path, s);
                            }
                        }
                        ui.close_menu();
                    }
                    if ui.button("Load DAC Curve...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("DAC Curve", &["dac", "json"]).pick_file() {
                            if let Ok(s) = std::fs::read_to_string(&path) {
                                if let Ok(pts) = serde_json::from_str::<Vec<DacPoint>>(&s) {
                                    self.state.dac_points = pts;
                                    self.state.dac_enabled = true;
                                }
                            }
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Save Screenshot (F10)...").clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name("ut_screenshot.png").save_file() {
                            self.manual_screenshot_path = Some(path);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                        }
                        ui.close_menu();
                    }
                    if ui.button("Exit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("Probes", |ui| {
                    for (m, lbl) in [
                        (ProbeMode::PulseEcho, "Pulse Echo"),
                        (ProbeMode::ThroughTransmission, "Through Transmission"),
                        (ProbeMode::TandemPitchCatch, "Tandem (Pitch Catch)"),
                    ] {
                        if ui.selectable_label(self.state.probe_mode == m, lbl).clicked() {
                            self.state.probe_mode = m;
                            self.mark_dirty();
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    ui.selectable_value(&mut self.state.zero_crystal, ZeroCrystal::Single, "0° Single Crystal");
                    ui.selectable_value(&mut self.state.zero_crystal, ZeroCrystal::Twin, "0° Twin Crystal");
                    ui.separator();
                    ui.selectable_value(&mut self.state.beam_spread, BeamSpread::Narrow, "Beam Spread: Narrow (±3°)");
                    ui.selectable_value(&mut self.state.beam_spread, BeamSpread::Medium, "Beam Spread: Medium (±6°)");
                    ui.selectable_value(&mut self.state.beam_spread, BeamSpread::Wide, "Beam Spread: Wide (±12°)");
                });

                ui.menu_button("Weld", |ui| {
                    for wp in [WeldPrep::SingleV, WeldPrep::DoubleV, WeldPrep::JBevel, WeldPrep::NarrowGap, WeldPrep::Compound] {
                        if ui.selectable_label(self.state.weld_prep == wp, wp.label()).clicked() {
                            self.state.weld_prep = wp;
                            self.mark_dirty();
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut self.state.flush_cap, "Flush Cap");
                    ui.checkbox(&mut self.state.flush_root, "Flush Root");
                    ui.checkbox(&mut self.state.root_corrosion, "Root Corrosion / Erosion");
                });

                ui.menu_button("Defects", |ui| {
                    if ui.button("Generate Random Defects (Visible)").clicked() {
                        self.state.randomize_defects(false);
                        self.mark_dirty();
                        ui.close_menu();
                    }
                    if ui.button("Generate Random Defects (Hidden Exam)").clicked() {
                        self.state.randomize_defects(true);
                        self.mark_dirty();
                        ui.close_menu();
                    }
                    if ui.button("Defect Editor (Circle-View)").clicked() {
                        self.state.defect_edit_mode = true;
                        ui.close_menu();
                    }
                });

                ui.menu_button("Help", |ui| {
                    if ui.button("Controls & Formulas").clicked() {
                        self.state.show_help = true;
                        ui.close_menu();
                    }
                    if ui.button("About UT Studio").clicked() {
                        self.state.show_about = true;
                        ui.close_menu();
                    }
                });

            ui.separator();

            // Adobe-style Mode Workspace Tabs right in the top header
            for (m, lbl) in [
                (SimMode::Manual, "Standard UT"),
                (SimMode::Tofd, "TOFD"),
                (SimMode::Strip, "AUT Strip"),
                (SimMode::Rast, "RAST"),
                (SimMode::Tky, "TKY Joint"),
            ] {
                let active = self.state.mode == m;
                let btn = egui::Button::new(
                    egui::RichText::new(lbl)
                        .size(11.0)
                        .color(if active { Color32::WHITE } else { ADOBE_MUTED }),
                )
                .fill(if active { ADOBE_ACCENT } else { Color32::TRANSPARENT })
                .corner_radius(CornerRadius::same(3));
                if ui.add(btn).clicked() {
                    self.state.mode = m;
                    self.state.cal_block = CalBlock::None;
                    if m == SimMode::Tofd {
                        let half = self.state.tofd_optimal_pcs_mm() * 0.5;
                        self.state.tx_x_mm = -half;
                        self.state.rx_x_mm = half;
                        self.state.viewport_layout = ViewportLayout::Full2d;
                    } else if matches!(m, SimMode::Strip | SimMode::Rast) {
                        self.state.viewport_layout = ViewportLayout::Full2d;
                    }
                    self.mark_dirty();
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // UT Instrument Picker (Digital XT Pro / Digital UT-3 / Analog UT-7)
                egui::ComboBox::from_id_salt("instrument_picker")
                    .selected_text(format!("UT Set: {}", self.state.ut_style.label()))
                    .width(155.0)
                    .show_ui(ui, |ui| {
                        for st in [UtSetStyle::DigitalXtPro, UtSetStyle::DigitalUt3, UtSetStyle::AnalogUt7] {
                            ui.selectable_value(&mut self.state.ut_style, st, st.label());
                        }
                    });
                ui.checkbox(&mut self.state.show_ut_set, "Instrument Dock");
            });
        });

        // Row 2: 3D Specimen Quick Strip + Viewport Layout Switcher + Quick Normal Test
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("3D Specimen:").color(ADOBE_MUTED).size(11.0));
            for sp in Specimen3D::all() {
                let selected = self.state.cal_block == CalBlock::None && self.state.specimen_3d == sp;
                let b = egui::Button::new(
                    egui::RichText::new(sp.label())
                        .size(10.5)
                        .color(if selected { Color32::WHITE } else { ADOBE_TEXT }),
                )
                .fill(if selected { Color32::from_rgb(32, 95, 175) } else { Color32::from_rgb(48, 50, 58) })
                .corner_radius(CornerRadius::same(3));
                if ui.add(b).clicked() {
                    self.state.specimen_3d = sp;
                    self.state.cal_block = CalBlock::None;
                    self.state.mode = SimMode::Manual;
                    if sp == Specimen3D::PipeSeamless {
                        // Seamless pipe defaults cleanly to normal thickness test or shear scan
                        self.state.status_notice = "Seamless Pipe Cylinder (No Weld) — ready for 0° thickness or shear scan".into();
                    } else {
                        self.state.status_notice = format!("Selected 3D Specimen: {}", sp.label());
                    }
                    self.mark_dirty();
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for vl in [ViewportLayout::Full2d, ViewportLayout::Full3d, ViewportLayout::Split3d2d] {
                    let act = self.state.viewport_layout == vl;
                    if ui
                        .selectable_label(act, egui::RichText::new(vl.label()).size(10.5))
                        .clicked()
                    {
                        self.state.viewport_layout = vl;
                    }
                }
                ui.label(egui::RichText::new("View:").color(ADOBE_MUTED).size(10.5));
            });
        });
    }

    fn rail_btn(ui: &mut egui::Ui, label: &str, active: bool, swatch: Option<Color32>, icon: &str) -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(48.0, 34.0), Sense::click());
        let p = ui.painter();
        let bg = if active {
            Color32::from_rgb(44, 82, 132)
        } else if resp.hovered() {
            Color32::from_rgb(58, 61, 70)
        } else {
            Color32::from_rgb(44, 46, 52)
        };
        p.rect(
            rect,
            CornerRadius::same(4),
            bg,
            Stroke::new(if active { 1.4_f32 } else { 0.8_f32 }, if active { ADOBE_ACCENT } else { ADOBE_BORDER }),
            StrokeKind::Inside,
        );
        if active {
            p.rect_filled(Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())), CornerRadius::ZERO, ADOBE_ACCENT);
        }
        let ic = Pos2::new(rect.center().x, rect.top() + 11.0);
        if let Some(c) = swatch {
            let sw = Rect::from_center_size(ic, Vec2::new(16.0, 9.0));
            p.rect_filled(sw, CornerRadius::same(2), c);
            p.rect_stroke(sw, CornerRadius::same(2), Stroke::new(0.8_f32, Color32::BLACK), StrokeKind::Inside);
        } else {
            p.text(ic, Align2::CENTER_CENTER, icon, FontId::proportional(11.0), if active { Color32::WHITE } else { Color32::from_rgb(160, 200, 245) });
        }
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 7.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.2),
            if active { Color32::WHITE } else { ADOBE_TEXT },
        );
        resp.clicked()
    }

    fn draw_left_tool_rail(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);

            ui.label(egui::RichText::new("PROBES").color(ADOBE_MUTED).size(8.5).strong());
            for pa in [ProbeAngle::Deg0, ProbeAngle::Deg45, ProbeAngle::Deg60, ProbeAngle::Deg70] {
                if Self::rail_btn(ui, pa.label(), self.state.probe_angle == pa, Some(pa.color()), "") {
                    self.state.probe_angle = pa;
                    self.state.inst_angle_deg = pa.base_deg();
                    // Note: Changing physical probe does NOT magically auto-calibrate Zero/Vel —
                    // trainee can calibrate on V1/V2/Step Wedge just like a real EPOCH XT!
                    self.state.status_notice = format!(
                        "Mounted {} probe (true wedge delay {:.2}µs) — calibrate Zero & Velocity on V1/V2/Step Wedge!",
                        pa.label(),
                        pa.true_wedge_delay_us()
                    );
                    self.mark_dirty();
                }
            }

            ui.separator();
            ui.label(egui::RichText::new("CAL BLK").color(ADOBE_MUTED).size(8.5).strong());
            for (blk, lbl, ico) in [
                (CalBlock::V1, "V1", "ISO1"),
                (CalBlock::V2, "V2", "ISO2"),
                (CalBlock::Asme, "ASME", "SDH"),
                (CalBlock::StepWedge, "STEP", "0°"),
            ] {
                if Self::rail_btn(ui, lbl, self.state.cal_block == blk, None, ico) {
                    self.state.cal_block = if self.state.cal_block == blk { CalBlock::None } else { blk };
                    self.state.mode = SimMode::Manual;
                    match self.state.cal_block {
                        CalBlock::V1 => {
                            self.state.tx_x_mm = 50.0;
                            self.state.range_mm = 250.0;
                            self.state.auto_cal.ref1_mm = 100.0;
                            self.state.auto_cal.ref2_mm = 200.0;
                        }
                        CalBlock::V2 => {
                            self.state.tx_x_mm = 0.0;
                            self.state.range_mm = 150.0;
                            self.state.auto_cal.ref1_mm = if self.state.probe_dir_right { 50.0 } else { 25.0 };
                            self.state.auto_cal.ref2_mm = if self.state.probe_dir_right { 125.0 } else { 100.0 };
                        }
                        CalBlock::Asme => {
                            self.state.tx_x_mm = -28.0;
                            self.state.range_mm = 100.0;
                        }
                        CalBlock::StepWedge => {
                            self.state.probe_angle = ProbeAngle::Deg0;
                            self.state.inst_angle_deg = 0.0;
                            self.state.tx_x_mm = -80.0;
                            self.state.range_mm = 50.0;
                            self.state.auto_cal.ref1_mm = 5.0;
                            self.state.auto_cal.ref2_mm = 25.0;
                        }
                        CalBlock::None => {}
                    }
                    self.mark_dirty();
                }
            }

            ui.separator();
            ui.label(egui::RichText::new("TOOLS").color(ADOBE_MUTED).size(8.5).strong());
            if Self::rail_btn(ui, "BEAM", self.state.show_beam, None, "V") {
                self.state.show_beam = !self.state.show_beam;
            }
            if Self::rail_btn(ui, "3D PRB", self.state.show_3d_probe, None, "3D") {
                self.state.show_3d_probe = !self.state.show_3d_probe;
            }
            if Self::rail_btn(ui, "DAMP", self.state.damp_cap, None, "F3") {
                self.state.damp_cap = !self.state.damp_cap;
                self.mark_dirty();
            }
            if Self::rail_btn(ui, "DEFECT", self.state.defect_edit_mode, None, "ED") {
                self.state.defect_edit_mode = !self.state.defect_edit_mode;
            }
            if Self::rail_btn(ui, "HIDE", self.state.hide_defects, None, "EYE") {
                self.state.hide_defects = !self.state.hide_defects;
            }
            if Self::rail_btn(ui, "PLOT", self.state.show_plot_overlay, None, "PLT") {
                self.state.show_plot_overlay = !self.state.show_plot_overlay;
            }
            if Self::rail_btn(ui, "RAD", self.state.show_radiograph, None, "X-R") {
                self.state.show_radiograph = !self.state.show_radiograph;
            }
            if Self::rail_btn(ui, "SIZE", self.state.show_size_tool, None, "6dB") {
                self.state.show_size_tool = !self.state.show_size_tool;
            }
            if Self::rail_btn(ui, "AccRej", self.state.show_acc_rej, None, "OK?") {
                self.state.show_acc_rej = !self.state.show_acc_rej;
            }
        });
    }

    fn draw_right_inspector_dock(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        // Adobe Docked Panel Tabs: [ Digital XT Pro ] [ Training Lab ] [ DAC & Props ]
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
            for (tab, lbl) in [
                (RightTab::Instrument, self.state.ut_style.label()),
                (RightTab::TrainingLab, "Training Lab"),
                (RightTab::Properties, "DAC & Props"),
            ] {
                let active = self.state.right_tab == tab;
                let btn = egui::Button::new(egui::RichText::new(lbl).size(10.5).strong())
                    .fill(if active { ADOBE_ACCENT } else { ADOBE_HEADER });
                if ui.add(btn).clicked() {
                    self.state.right_tab = tab;
                }
            }
        });
        ui.separator();

        egui::ScrollArea::vertical().show(ui, |ui| {
            match self.state.right_tab {
                RightTab::Instrument => {
                    let is_aut_crt = matches!(self.state.mode, SimMode::Strip | SimMode::Tofd);
                    if is_aut_crt {
                        self.draw_aut_tofd_detector_contents(ui, sim_frame);
                    } else {
                        match self.state.ut_style {
                            UtSetStyle::DigitalXtPro => {
                                if draw_digital_xt_pro(ui, &mut self.state, sim_frame, &self.peak_trace) {
                                    self.mark_dirty();
                                }
                            }
                            UtSetStyle::DigitalUt3 => self.draw_digital_ut3_contents(ui, sim_frame),
                            UtSetStyle::AnalogUt7 => self.draw_analog_ut7_contents(ui, sim_frame),
                        }
                    }

                    // Compact Probe Position & Quick Block Orientation Controls
                    ui.add_space(5.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgb(30, 32, 37))
                        .stroke(Stroke::new(1.0_f32, ADOBE_BORDER))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("PROBE SCANNER").color(Color32::from_rgb(130, 200, 255)).size(10.0).strong());
                            let mut ch = false;
                            let (xmin, xmax) = match self.state.cal_block {
                                CalBlock::V1 => (-144.0, 144.0),
                                CalBlock::V2 => (-24.0, 48.0),
                                _ => (-115.0, 115.0),
                            };
                            ch |= ui.add(egui::Slider::new(&mut self.state.tx_x_mm, xmin..=xmax).text("Probe X (mm)")).changed();
                            if self.state.cal_block == CalBlock::None {
                                let circ = self.state.pipe_circumference_mm();
                                ch |= ui.add(egui::Slider::new(&mut self.state.scan_pos_mm, 0.0..=circ).text("Circ Pos (mm)")).changed();
                            }
                            if ch {
                                if self.state.cal_block == CalBlock::None && !self.state.flush_cap && self.state.specimen_3d.has_weld() {
                                    self.state.probe_dir_right = self.state.tx_x_mm <= 0.0;
                                }
                                self.mark_dirty();
                            }
                            ui.horizontal(|ui| {
                                if ui.button(if self.state.probe_dir_right { "Dir: Right ->" } else { "Dir: <- Left" }).clicked() {
                                    self.state.probe_dir_right = !self.state.probe_dir_right;
                                    if self.state.cal_block == CalBlock::V2 {
                                        self.state.auto_cal.ref1_mm = if self.state.probe_dir_right { 50.0 } else { 25.0 };
                                        self.state.auto_cal.ref2_mm = if self.state.probe_dir_right { 125.0 } else { 100.0 };
                                    }
                                    self.mark_dirty();
                                }
                                if self.state.cal_block == CalBlock::V1 {
                                    if ui.checkbox(&mut self.state.v1_flat_25mm, "25mm Flat").changed() {
                                        self.mark_dirty();
                                    }
                                }
                                if self.state.cal_block == CalBlock::Asme {
                                    if ui.button("+ Record DAC Pt").clicked() {
                                        record_dac_point_from_gate1(&mut self.state, sim_frame);
                                    }
                                }
                            });
                        });
                }
                RightTab::TrainingLab => {
                    self.draw_training_lab_panel(ui, sim_frame);
                }
                RightTab::Properties => {
                    self.draw_properties_and_dac_panel(ui, sim_frame);
                }
            }
        });
    }

    fn draw_training_lab_panel(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        ui.label(egui::RichText::new("REAL UT CALIBRATION & DAC WORKFLOW").color(Color32::from_rgb(120, 210, 255)).strong().size(11.5));
        ui.label(egui::RichText::new("Ikuti urutan kalibrasi standar ISO/ASME menggunakan Digital XT Pro dari kondisi kosongan:").color(ADOBE_MUTED).size(10.0));
        ui.add_space(6.0);

        let step_card = |ui: &mut egui::Ui, num: u8, title: &str, done: bool, desc: &str| -> bool {
            let mut clicked = false;
            egui::Frame::new()
                .fill(Color32::from_rgb(30, 33, 39))
                .stroke(Stroke::new(1.0_f32, if done { Color32::from_rgb(45, 175, 85) } else { ADOBE_BORDER }))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let mark = if done { "[OK]" } else { "[  ]" };
                        let col = if done { Color32::from_rgb(70, 235, 110) } else { Color32::from_rgb(245, 215, 70) };
                        ui.label(egui::RichText::new(format!("{} Step {}: {}", mark, num, title)).color(col).strong().size(10.5));
                    });
                    ui.label(egui::RichText::new(desc).color(ADOBE_TEXT).size(9.8));
                    if ui.small_button(format!("Load Step {} Setup", num)).clicked() {
                        clicked = true;
                    }
                });
            ui.add_space(4.0);
            clicked
        };

        if step_card(
            ui,
            1,
            "Kalibrasi Probe 0° (Step Wedge)",
            self.state.auto_cal.zero_probe_calibrated,
            "1. Taruh probe 0° di step 5mm -> Gate 1 di puncak -> tekan CAL -> F2 (CAL ZRO).\n2. Geser ke step 25mm -> Gate 1 di puncak -> tekan F4 (CAL VEL) -> Vel=5920 m/s & Zero terkunci!",
        ) {
            self.state.setup_training_stage(1);
            self.state.right_tab = RightTab::Instrument;
            self.mark_dirty();
        }

        if step_card(
            ui,
            2,
            "V1 Block (ISO 2400): Index, Sudut & Jarak",
            self.state.auto_cal.shear_range_calibrated,
            "1. Index Point: Geser probe sudut ke tanda 200mm (R100) hingga gema maksimal.\n2. Sudut: Arahkan ke lubang Ø50mm & baca skala derajat, lalu masukkan ke ANGLE.\n3. Jarak: Tekan CAL -> F2 pada gema R100 (100mm) & F4 pada gema R200 (200mm) -> Vel=3251 m/s!",
        ) {
            self.state.setup_training_stage(2);
            self.state.right_tab = RightTab::Instrument;
            self.mark_dirty();
        }

        if step_card(
            ui,
            3,
            "V2 Block (ISO 7963): R50/125 & R25/100",
            self.state.auto_cal.shear_range_calibrated && self.state.cal_block == CalBlock::V2,
            "1. Probe di titik 0 arah kanan (R50): pantulan di 50, 125, 200 mm.\n2. Klik FLIP ke kiri (R25): pantulan di 25, 100, 175 mm.\n3. Cek lubang Ø5mm untuk verifikasi sudut probe miniatur.",
        ) {
            self.state.setup_training_stage(3);
            self.state.right_tab = RightTab::Instrument;
            self.mark_dirty();
        }

        if step_card(
            ui,
            4,
            "Buat Kurva DAC Asli (ASME Block)",
            self.state.dac_enabled && self.state.dac_points.len() >= 3,
            "1. Arahkan probe terkalibrasi ke SDH 1/4T -> atur GAIN ke 80% FSH -> tekan DAC -> F1 (SETUP) -> F2 (Add Pt).\n2. Jangan ubah GAIN! Geser ke SDH 1/2T -> F2 (Add Pt), lalu SDH 3/4T -> F2 (Add Pt).\n3. Tekan SAVE / F5 untuk mengunci kurva DAC (0, -6, -14 dB)!",
        ) {
            self.state.setup_training_stage(4);
            self.state.right_tab = RightTab::Instrument;
            self.mark_dirty();
        }

        if step_card(
            ui,
            5,
            "Inspeksi Las Pipa / Elbow / TEE 3D",
            self.state.cal_block == CalBlock::None && self.state.dac_enabled && self.state.dac_points.len() >= 2,
            "Pindahkan probe ke spesimen 3D (Pipe, Elbow 90°/45°, TEE). Evaluasi tinggi gema cacat langsung terhadap kurva DAC (±dB DAC)!",
        ) {
            self.state.setup_training_stage(5);
            self.state.right_tab = RightTab::Instrument;
            self.mark_dirty();
        }

        ui.separator();
        ui.label(egui::RichText::new("LIVE ACOUSTIC PHYSICS READOUT").color(Color32::from_rgb(130, 205, 255)).strong().size(10.0));
        ui.label(format!("True Material Vel: {:.0} m/s | Inst Vel: {:.0} m/s", self.state.probe_angle.true_material_vel_ms(), self.state.velocity_ms));
        ui.label(format!("True Wedge Delay: {:.2} µs | Inst Zero: {:.2} µs", self.state.probe_angle.true_wedge_delay_us(), self.state.zero_offset_us));
        ui.label(format!("True Angle: {:.1}° | Inst Angle: {:.1}°", self.state.true_beam_angle_deg(), self.state.inst_angle_deg));
        ui.label(format!("Near Field (N): {:.1} mm | Gate 1 TOF: {:.2} µs", self.state.near_field_mm(), sim_frame.amp_gate_time_us));
    }

    fn draw_properties_and_dac_panel(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        let mut dirty = false;

        ui.collapsing(egui::RichText::new("DAC Curve Builder (Training)").strong(), |ui| {
            ui.checkbox(&mut self.state.dac_enabled, "Show DAC Curve on A-Scan");
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.state.dac_show_6db, "-6 dB (50%)");
                ui.checkbox(&mut self.state.dac_show_14db, "-14 dB (20%)");
            });
            ui.label(format!("Reference Gain: {:.1} dB  |  Active Gain: {:.1} dB", self.state.ref_gain_db, self.state.gain_db));
            if let Some(db) = sim_frame.gate1_db_vs_dac {
                ui.label(
                    egui::RichText::new(format!("Live Gate 1 vs DAC: {:+.1} dB", db))
                        .strong()
                        .color(if db >= 0.0 { Color32::from_rgb(255, 100, 100) } else { Color32::from_rgb(80, 235, 130) }),
                );
            }
            ui.horizontal(|ui| {
                if ui.button("Record Gate 1 Peak").clicked() {
                    record_dac_point_from_gate1(&mut self.state, sim_frame);
                }
                if ui.button("Open ASME Block (Build DAC)").clicked() {
                    self.state.setup_training_stage(4);
                    self.state.right_tab = RightTab::Instrument;
                    dirty = true;
                }
                if ui.button("Clear").clicked() {
                    self.state.dac_points.clear();
                    self.state.dac_enabled = false;
                }
            });
            ui.separator();
            let mut remove_idx: Option<usize> = None;
            for (i, pt) in self.state.dac_points.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("Pt {}: S={:5.1} mm  |  {:4.1}% FSH", i + 1, pt.sound_path_mm, pt.amp_pct));
                    if ui.small_button("×").clicked() {
                        remove_idx = Some(i);
                    }
                });
            }
            if let Some(ri) = remove_idx {
                self.state.dac_points.remove(ri);
            }
        });

        ui.add_space(6.0);
        ui.collapsing(egui::RichText::new("3D Specimen & Weld Geometry").strong(), |ui| {
            dirty |= ui.add(egui::Slider::new(&mut self.state.wall_thickness_mm, 6.0..=50.0).text("Wall Thickness (mm)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.pipe_diameter_inch, 4.0..=36.0).step_by(2.0).text("Pipe Dia (inch)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.misalignment_mm, -3.0..=3.0).step_by(0.5).text("Misalignment (mm)")).changed();
            dirty |= ui.checkbox(&mut self.state.flush_cap, "Flush Weld Cap").changed();
            dirty |= ui.checkbox(&mut self.state.flush_root, "Flush Weld Root").changed();
            dirty |= ui.checkbox(&mut self.state.root_corrosion, "Internal Root Corrosion").changed();
            ui.add(egui::Slider::new(&mut self.state.xray_alpha, 0.25..=1.0).text("3D X-Ray Opacity"));
            ui.checkbox(&mut self.state.show_3d_probe, "Show 3D Ultrasonic Probe");
        });

        ui.add_space(6.0);
        ui.collapsing(egui::RichText::new("Pulser / Receiver & Calibration").strong(), |ui| {
            dirty |= ui.add(egui::Slider::new(&mut self.state.gain_db, 0.0..=80.0).text("Gain (dB)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.range_mm, 15.0..=300.0).text("Range (mm)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.x_shift_mm, -20.0..=100.0).text("Delay (mm)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.velocity_ms, 2500.0..=6300.0).text("Velocity (m/s)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.frequency_mhz, 1.0..=10.0).text("Frequency (MHz)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.pulser_voltage_v, 100.0..=400.0).step_by(50.0).text("Pulser (V)")).changed();
            dirty |= ui.add(egui::Slider::new(&mut self.state.suppression_pct, 0.0..=75.0).text("Reject (%)")).changed();
            ui.horizontal(|ui| {
                ui.label("Rectify:");
                for rm in [RectifyMode::FullWave, RectifyMode::HalfPos, RectifyMode::HalfNeg, RectifyMode::Rf] {
                    if ui.selectable_label(self.state.rectify_mode == rm, rm.short_label()).clicked() {
                        self.state.rectify_mode = rm;
                        dirty = true;
                    }
                }
            });
        });

        ui.add_space(6.0);
        ui.collapsing(egui::RichText::new("Quick Normal / Training Tests").strong(), |ui| {
            if ui.button("Step 1: 0° Calibration (Step Wedge)").clicked() {
                self.state.setup_training_stage(1);
                dirty = true;
            }
            if ui.button("Step 2: V1 Block (ISO 2400)").clicked() {
                self.state.setup_training_stage(2);
                dirty = true;
            }
            if ui.button("Step 3: V2 Block (ISO 7963)").clicked() {
                self.state.setup_training_stage(3);
                dirty = true;
            }
            if ui.button("Step 4: ASME DAC Curve Exercise").clicked() {
                self.state.setup_training_stage(4);
                dirty = true;
            }
            if ui.button("Normal 0° Pipe Thickness & Lamination Test").clicked() {
                self.state.load_preset("NormalThickness");
                dirty = true;
            }
            if ui.button("Elbow 90° Shear Wave Weld Test").clicked() {
                self.state.load_preset("Elbow90Test");
                dirty = true;
            }
            if ui.button("Pipe TEE Branch Inspection").clicked() {
                self.state.load_preset("TeeBranchTest");
                dirty = true;
            }
        });

        if dirty {
            self.mark_dirty();
        }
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
            }
            ViewportLayout::Split3d2d => {
                let split_y = avail.top() + avail.height() * 0.56;
                let top_3d = Rect::from_min_max(avail.min, Pos2::new(avail.right(), split_y - 3.0));
                let bot_2d = Rect::from_min_max(Pos2::new(avail.left(), split_y + 3.0), avail.max);

                if draw_3d_viewport(ui, &mut self.state, sim_frame, top_3d) {
                    self.mark_dirty();
                }
                ui.painter().line_segment(
                    [Pos2::new(avail.left(), split_y), Pos2::new(avail.right(), split_y)],
                    Stroke::new(2.0_f32, ADOBE_BORDER),
                );
                self.draw_2d_engineering_workspace(ui, bot_2d, sim_frame, false);
            }
        }
    }

    fn draw_status_bar(&self, ui: &mut egui::Ui, frame: &SimFrame) {
        ui.horizontal(|ui| {
            let pill = |ui: &mut egui::Ui, text: &str, col: Color32| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(42, 44, 50))
                    .stroke(Stroke::new(0.8_f32, ADOBE_BORDER))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(text).size(10.5).color(col));
                    });
            };
            pill(ui, &format!("Probe {:.1}°", self.state.effective_angle_deg()), ADOBE_TEXT);
            pill(ui, &format!("Gain {:.1} dB", self.state.gain_db), Color32::from_rgb(250, 220, 80));
            pill(ui, &format!("Rng {:.0} mm", self.state.range_mm), ADOBE_TEXT);
            pill(ui, &format!("G1: {:.1}% | SP {:.2}mm | d {:.1}mm", frame.amp_gate_peak_pct, frame.amp_gate_path_mm, frame.amp_gate_depth_mm), Color32::from_rgb(80, 245, 110));
            if let Some(db) = frame.gate1_db_vs_dac {
                pill(ui, &format!("DAC {:+.1} dB", db), if db >= 0.0 { Color32::from_rgb(255, 110, 110) } else { Color32::from_rgb(95, 225, 255) });
            }
            pill(ui, &format!("WT {:.0}mm  Dia {:.0}\"", self.state.wall_thickness_mm, self.state.pipe_diameter_inch), ADOBE_MUTED);
            ui.label(egui::RichText::new(&self.state.status_notice).size(10.2).color(Color32::from_rgb(130, 185, 245)));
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
        p.rect_filled(avail, CornerRadius::ZERO, Color32::from_rgb(28, 30, 35));

        let margin_x = 18.0_f32;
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
                Pos2::new(plate_right, avail.top() + avail.height() * 0.48),
            )
        } else {
            Rect::from_min_size(avail.min, Vec2::ZERO)
        };
        let ruler_y = if show_plan_view {
            plan_rect.bottom() + 26.0
        } else {
            avail.top() + 24.0
        };
        let cs_top = ruler_y + 48.0;
        let wt = self.state.wall_thickness_mm;
        let max_cs_h = (avail.bottom() - cs_top - 16.0).max(46.0);
        let cs_h = (wt * (px_per_mm_x * 1.45).clamp(2.2, 5.2)).clamp(46.0, max_cs_h);
        let cs_rect = Rect::from_min_max(
            Pos2::new(plate_left, cs_top),
            Pos2::new(plate_right, cs_top + cs_h),
        );

        // Mouse interaction for 2D probe scan & defect drawing
        if let Some(pos) = response.interact_pointer_pos() {
            if self.state.defect_edit_mode && cs_rect.expand(12.0).contains(pos) {
                let d_x = px_to_x_mm(pos.x);
                let d_y = ((pos.y - cs_rect.top()) / (cs_h / wt)).clamp(0.5, wt - 0.5);
                if response.drag_started() {
                    self.defect_drag_start = Some([d_x, d_y]);
                } else if response.drag_stopped() {
                    if let Some(start) = self.defect_drag_start.take() {
                        let slot = self.state.selected_defect_slot.min(7);
                        let def = &mut self.state.defects[slot];
                        def.enabled = true;
                        def.segments.push((start, [d_x, d_y]));
                        def.kind = if def.segments.len() > 1 { DefectKind::VolumetricPorosity } else { DefectKind::PlanarLof };
                        self.mark_dirty();
                    }
                }
            } else if response.dragged() || response.clicked() {
                if ui.input(|i| i.pointer.secondary_clicked()) && self.state.flush_cap {
                    self.state.probe_dir_right = !self.state.probe_dir_right;
                    self.mark_dirty();
                } else {
                    let shift = ui.input(|i| i.modifiers.shift);
                    let new_x = px_to_x_mm(pos.x);
                    if shift && (self.state.mode == SimMode::Tofd || self.state.probe_mode != ProbeMode::PulseEcho) {
                        self.state.rx_x_mm = new_x;
                    } else {
                        self.state.tx_x_mm = new_x;
                        if self.state.cal_block == CalBlock::None && !self.state.flush_cap && self.state.specimen_3d.has_weld() {
                            self.state.probe_dir_right = new_x <= 0.0;
                        }
                    }
                    if show_plan_view && plan_rect.contains(pos) {
                        let frac_y = ((pos.y - plan_rect.top()) / plan_rect.height()).clamp(0.0, 1.0);
                        self.state.scan_pos_mm = frac_y * self.state.pipe_circumference_mm();
                    }
                    self.mark_dirty();
                }
            }
        }

        if self.state.cal_block != CalBlock::None {
            // Recompute exact physical mouse-drag mapping for V1 (300mm), V2 (75mm), ASME/Step (220mm)
            let cx = avail.center().x;
            let (cal_scale, cal_x_offset_mm) = match self.state.cal_block {
                CalBlock::V1 => (((avail.width() - 60.0) / 300.0).min((avail.height() - 80.0) / 105.0).max(1.1), 0.0_f32),
                CalBlock::V2 => (((avail.width() - 120.0) / 85.0).min((avail.height() - 80.0) / 48.0).clamp(2.2, 4.6), -12.5_f32),
                _ => (((avail.width() - 60.0) / 240.0).min((avail.height() - 80.0) / 55.0).clamp(1.6, 3.2), 0.0_f32),
            };
            if let Some(pos) = response.interact_pointer_pos() {
                if response.dragged() || response.clicked() {
                    if ui.input(|i| i.pointer.secondary_clicked()) {
                        self.state.probe_dir_right = !self.state.probe_dir_right;
                    } else {
                        let new_x = (pos.x - cx) / cal_scale - cal_x_offset_mm;
                        self.state.tx_x_mm = match self.state.cal_block {
                            CalBlock::V1 => new_x.clamp(-144.0, 144.0),
                            CalBlock::V2 => new_x.clamp(-24.0, 48.0),
                            _ => new_x.clamp(-115.0, 115.0),
                        };
                    }
                    self.mark_dirty();
                }
            }
            self.draw_calibration_block_view(&p, avail, sim_frame, cx, cal_scale, cal_x_offset_mm);
            return;
        }

        let circ = self.state.pipe_circumference_mm();
        let has_weld = self.state.specimen_3d.has_weld();

        // === PLAN VIEW (when in Full 2D / AUT / TOFD / RAST) ===
        if show_plan_view {
            p.rect(plan_rect, CornerRadius::ZERO, STEEL_GREY, Stroke::new(1.2_f32, Color32::from_rgb(200, 206, 214)), StrokeKind::Inside);
            p.text(Pos2::new(plan_rect.right() - 70.0, plan_rect.top() + 14.0), Align2::CENTER_CENTER, "PLAN VIEW", FontId::proportional(11.0), Color32::WHITE);

            if has_weld {
                let cap_half_mm = 6.5 + wt * 0.14;
                let weld_plan = Rect::from_min_max(Pos2::new(x_mm_to_px(-cap_half_mm), plan_rect.top()), Pos2::new(x_mm_to_px(cap_half_mm), plan_rect.bottom()));
                p.rect_filled(weld_plan, CornerRadius::ZERO, Color32::from_rgb(138, 144, 152));
                let mut hy = weld_plan.top();
                while hy < weld_plan.bottom() + weld_plan.width() {
                    let y1 = hy.min(weld_plan.bottom());
                    let x1 = weld_plan.left() + (hy - y1);
                    let x2 = (weld_plan.left() + (hy - weld_plan.top())).min(weld_plan.right());
                    let y2 = hy - (x2 - weld_plan.left());
                    if x1 < weld_plan.right() && y2 >= weld_plan.top() {
                        p.line_segment([Pos2::new(x1, y1), Pos2::new(x2, y2)], Stroke::new(0.8_f32, Color32::from_rgb(45, 48, 54)));
                    }
                    hy += 7.0;
                }
                p.rect_stroke(weld_plan, CornerRadius::ZERO, Stroke::new(1.1_f32, Color32::BLACK), StrokeKind::Inside);
            }

            if !self.state.hide_defects {
                for def in &self.state.defects {
                    if !def.enabled || def.segments.is_empty() {
                        continue;
                    }
                    let y0 = plan_rect.top() + (def.circ_start_mm / circ).clamp(0.0, 1.0) * plan_rect.height();
                    let y1 = plan_rect.top() + ((def.circ_start_mm + def.circ_length_mm) / circ).clamp(0.0, 1.0) * plan_rect.height();
                    let (mut min_x, mut max_x) = (999.0_f32, -999.0_f32);
                    for &(a, b) in &def.segments {
                        min_x = min_x.min(a[0]).min(b[0]);
                        max_x = max_x.max(a[0]).max(b[0]);
                    }
                    let drect = Rect::from_min_max(Pos2::new(x_mm_to_px(min_x.min(-2.5)), y0), Pos2::new(x_mm_to_px(max_x.max(2.5)), y1.max(y0 + 6.0)));
                    p.rect_filled(drect, CornerRadius::ZERO, Color32::from_rgb(240, 35, 35));
                }
            }

            let cur_scan_y = plan_rect.top() + 6.0 + (self.state.scan_pos_mm / circ).clamp(0.0, 1.0) * (plan_rect.height() - 12.0);
            self.draw_probe_plan(&p, x_mm_to_px(self.state.tx_x_mm), cur_scan_y, px_per_mm_x, self.state.probe_angle.color(), self.state.probe_dir_right);
            if self.state.mode == SimMode::Tofd || self.state.probe_mode != ProbeMode::PulseEcho {
                self.draw_probe_plan(&p, x_mm_to_px(self.state.rx_x_mm), cur_scan_y, px_per_mm_x, self.state.probe_angle.color(), !self.state.probe_dir_right);
            }
        }

        // === HORIZONTAL MILLIMETER RULER ===
        p.text(
            Pos2::new(plate_left, avail.top() + 10.0),
            Align2::LEFT_CENTER,
            format!("2D CROSS SECTION — {} (Drag probe left/right)", self.state.specimen_3d.label()),
            FontId::proportional(10.5),
            Color32::from_rgb(130, 195, 250),
        );
        for mm in -130_i32..=130 {
            let x = x_mm_to_px(mm as f32);
            let len = if mm % 10 == 0 { 9.0 } else if mm % 5 == 0 { 6.0 } else { 3.5 };
            p.line_segment([Pos2::new(x, ruler_y), Pos2::new(x, ruler_y + len)], Stroke::new(0.9_f32, Color32::from_rgb(185, 192, 202)));
            if mm % 20 == 0 {
                p.text(Pos2::new(x, ruler_y + 16.0), Align2::CENTER_CENTER, format!("{}", mm.abs()), FontId::proportional(9.5), Color32::from_rgb(195, 202, 212));
            }
        }
        let tx_px = x_mm_to_px(self.state.tx_x_mm);
        p.line_segment([Pos2::new(tx_px, ruler_y - 2.0), Pos2::new(tx_px, ruler_y + 11.0)], Stroke::new(2.5_f32, Color32::from_rgb(70, 175, 255)));
        if self.state.mode == SimMode::Tofd || self.state.probe_mode != ProbeMode::PulseEcho {
            let rx_px = x_mm_to_px(self.state.rx_x_mm);
            p.line_segment([Pos2::new(rx_px, ruler_y - 2.0), Pos2::new(rx_px, ruler_y + 11.0)], Stroke::new(2.5_f32, Color32::from_rgb(255, 75, 75)));
        }

        // === CROSS SECTION ===
        p.rect(cs_rect, CornerRadius::ZERO, STEEL_GREY, Stroke::new(1.3_f32, Color32::from_rgb(205, 212, 222)), StrokeKind::Inside);

        let ds_x = cs_rect.left() + 10.0;
        let max_d = wt.ceil() as i32;
        for d in 0..=max_d {
            let y = cs_rect.top() + (d as f32 / wt) * cs_h;
            let major = d % 10 == 0;
            p.line_segment([Pos2::new(ds_x, y), Pos2::new(ds_x + if major { 7.0 } else { 3.5 }, y)], Stroke::new(0.8_f32, Color32::from_rgb(30, 34, 40)));
            if major {
                p.text(Pos2::new(ds_x + 10.0, y), Align2::LEFT_CENTER, format!("{}", d), FontId::proportional(9.0), Color32::from_rgb(20, 22, 26));
            }
        }

        if has_weld {
            self.draw_weld_bevel(&p, cs_rect, x_mm_to_px, cs_h);
        }

        // Sound rays
        if self.state.show_beam || self.state.mode == SimMode::Strip || self.state.mode == SimMode::Tofd {
            let to_cs = |pt: [f32; 2]| -> Pos2 { Pos2::new(x_mm_to_px(pt[0]), cs_rect.top() + (pt[1] / wt) * cs_h) };
            for r in &sim_frame.rays {
                let a = to_cs(r.p0);
                let b = to_cs(r.p1);
                let stroke = if self.state.mode == SimMode::Tofd {
                    if r.is_diffracted { Stroke::new(1.4_f32, Color32::from_rgb(50, 255, 80)) }
                    else if r.is_center { Stroke::new(2.0_f32, Color32::from_rgb(70, 165, 255)) }
                    else { Stroke::new(0.9_f32, Color32::from_rgb(210, 215, 222)) }
                } else if r.is_center {
                    Stroke::new(1.8_f32, Color32::from_rgb(65, 255, 115))
                } else {
                    Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(110, 225, 255, 145))
                };
                p.line_segment([a, b], stroke);

                if self.state.mode == SimMode::Strip && r.is_center && self.state.amp_gate.enabled {
                    let gs = self.state.amp_gate.start_mm;
                    let ge = gs + self.state.amp_gate.width_mm;
                    let ov0 = r.s0_mm.max(gs);
                    let ov1 = r.s1_mm.min(ge);
                    if ov1 > ov0 && (r.s1_mm - r.s0_mm) > 0.01 {
                        let t0 = (ov0 - r.s0_mm) / (r.s1_mm - r.s0_mm);
                        let t1 = (ov1 - r.s0_mm) / (r.s1_mm - r.s0_mm);
                        let g0 = Pos2::new(a.x + t0 * (b.x - a.x), a.y + t0 * (b.y - a.y));
                        let g1 = Pos2::new(a.x + t1 * (b.x - a.x), a.y + t1 * (b.y - a.y));
                        p.line_segment([g0, g1], Stroke::new(4.2_f32, Color32::from_rgb(255, 235, 40)));
                    }
                }
            }
        }

        // Defects in cross section
        if !self.state.hide_defects {
            for def in &self.state.defects {
                if !def.enabled {
                    continue;
                }
                let at_slice = def.covers_circ(self.state.scan_pos_mm, circ);
                let col = if at_slice { Color32::from_rgb(255, 35, 35) } else { Color32::from_rgb(175, 70, 70) };
                for &(a, b) in &def.segments {
                    let pa = Pos2::new(x_mm_to_px(a[0]), cs_rect.top() + (a[1] / wt) * cs_h);
                    let pb = Pos2::new(x_mm_to_px(b[0]), cs_rect.top() + (b[1] / wt) * cs_h);
                    p.line_segment([pa, pb], Stroke::new(3.0_f32, col));
                }
            }
        }

        if self.state.show_plot_overlay {
            for e in &sim_frame.echoes {
                if e.amp_pct > 15.0 {
                    let ep = Pos2::new(x_mm_to_px(e.hit_point[0]), cs_rect.top() + (e.hit_point[1] / wt) * cs_h);
                    p.circle_filled(ep, 4.0, Color32::YELLOW);
                    p.circle_stroke(ep, 4.0, Stroke::new(1.0_f32, Color32::RED));
                }
            }
        }

        self.draw_probe_wedge(&p, x_mm_to_px(self.state.tx_x_mm), cs_rect.top(), px_per_mm_x, self.state.probe_angle.color(), self.state.probe_dir_right, self.state.probe_angle.is_compression());
        if self.state.mode == SimMode::Tofd || self.state.probe_mode != ProbeMode::PulseEcho {
            self.draw_probe_wedge(&p, x_mm_to_px(self.state.rx_x_mm), cs_rect.top(), px_per_mm_x, self.state.probe_angle.color(), !self.state.probe_dir_right, self.state.probe_angle.is_compression());
        }

        // Overlays (STRIP / TOFD / RAST / RAD)
        match self.state.mode {
            SimMode::Strip => self.draw_strip_overlay(ui, avail),
            SimMode::Tofd => self.draw_tofd_overlay(ui, avail),
            SimMode::Rast => self.draw_rast_overlay(ui, avail),
            _ => {}
        }
        if self.state.show_radiograph {
            self.draw_radiograph_overlay(ui, avail);
        }
    }

    fn draw_weld_bevel(&self, p: &egui::Painter, cs_rect: Rect, x_mm_to_px: impl Fn(f32) -> f32, cs_h: f32) {
        let wt = self.state.wall_thickness_mm;
        let top_w = match self.state.weld_prep {
            WeldPrep::SingleV => 4.5 + wt * 0.25,
            WeldPrep::DoubleV => 4.0 + wt * 0.16,
            WeldPrep::JBevel => 5.5 + wt * 0.12,
            WeldPrep::NarrowGap => 4.2,
            WeldPrep::Compound => 5.0 + wt * 0.20,
        };
        let root_w = 2.0_f32;
        let mis = self.state.misalignment_mm;
        let poly = match self.state.weld_prep {
            WeldPrep::DoubleV => vec![
                Pos2::new(x_mm_to_px(-top_w), cs_rect.top()),
                Pos2::new(x_mm_to_px(top_w), cs_rect.top()),
                Pos2::new(x_mm_to_px(root_w), cs_rect.top() + cs_h * 0.5),
                Pos2::new(x_mm_to_px(top_w * 0.85), cs_rect.bottom()),
                Pos2::new(x_mm_to_px(-top_w * 0.85), cs_rect.bottom()),
                Pos2::new(x_mm_to_px(-root_w), cs_rect.top() + cs_h * 0.5),
            ],
            _ => vec![
                Pos2::new(x_mm_to_px(-top_w), cs_rect.top()),
                Pos2::new(x_mm_to_px(top_w), cs_rect.top()),
                Pos2::new(x_mm_to_px(root_w + mis), cs_rect.bottom()),
                Pos2::new(x_mm_to_px(-root_w + mis), cs_rect.bottom()),
            ],
        };
        p.add(egui::Shape::convex_polygon(poly, WELD_GREY, Stroke::new(1.1_f32, Color32::from_rgb(35, 38, 44))));
        if !self.state.flush_cap {
            let cap_pts = vec![
                Pos2::new(x_mm_to_px(-top_w - 2.0), cs_rect.top()),
                Pos2::new(x_mm_to_px(-top_w * 0.5), cs_rect.top() - 4.0),
                Pos2::new(x_mm_to_px(top_w * 0.5), cs_rect.top() - 4.0),
                Pos2::new(x_mm_to_px(top_w + 2.0), cs_rect.top()),
            ];
            let cap_col = if self.state.damp_cap { Color32::from_rgb(200, 120, 210) } else { WELD_GREY };
            p.add(egui::Shape::convex_polygon(cap_pts, cap_col, Stroke::new(1.0_f32, Color32::BLACK)));
        }
        if !self.state.flush_root {
            let root_pts = vec![
                Pos2::new(x_mm_to_px(-root_w - 1.5 + mis), cs_rect.bottom()),
                Pos2::new(x_mm_to_px(-root_w * 0.6 + mis), cs_rect.bottom() + 4.5),
                Pos2::new(x_mm_to_px(root_w * 0.6 + mis), cs_rect.bottom() + 4.5),
                Pos2::new(x_mm_to_px(root_w + 1.5 + mis), cs_rect.bottom()),
            ];
            p.add(egui::Shape::convex_polygon(root_pts, WELD_GREY, Stroke::new(1.0_f32, Color32::BLACK)));
        }
    }

    fn draw_probe_plan(&self, p: &egui::Painter, cx: f32, cy: f32, px_per_mm: f32, col: Color32, dir_right: bool) {
        let w = (PROBE_HALF_WIDTH_MM * 2.0 * px_per_mm).clamp(32.0, 50.0);
        let h = 24.0_f32;
        let rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::new(w, h));
        p.rect(rect, CornerRadius::same(2), col, Stroke::new(1.1_f32, Color32::BLACK), StrokeKind::Inside);
        let cap_x = if dir_right { rect.left() } else { rect.right() - 9.0 };
        let cap = Rect::from_min_size(Pos2::new(cap_x, rect.top()), Vec2::new(9.0, h));
        p.rect(cap, CornerRadius::ZERO, Color32::from_rgb(195, 202, 212), Stroke::new(0.9_f32, Color32::BLACK), StrokeKind::Inside);
        p.circle_filled(cap.center(), 2.8, Color32::WHITE);
    }

    fn draw_probe_wedge(&self, p: &egui::Painter, cx: f32, surface_y: f32, px_per_mm: f32, col: Color32, dir_right: bool, is_zero: bool) {
        let half_w = (PROBE_HALF_WIDTH_MM * px_per_mm).clamp(15.0, 24.0);
        p.rect_filled(Rect::from_min_max(Pos2::new(cx - half_w + 2.0, surface_y - 2.5), Pos2::new(cx + half_w - 2.0, surface_y)), CornerRadius::ZERO, Color32::from_rgb(0, 235, 255));
        let top_left_h = if is_zero { 24.0 } else if dir_right { 26.0 } else { 18.0 };
        let top_right_h = if is_zero { 24.0 } else if dir_right { 18.0 } else { 26.0 };
        let pts = vec![
            Pos2::new(cx - half_w, surface_y - 2.5),
            Pos2::new(cx - half_w, surface_y - top_left_h),
            Pos2::new(cx + half_w, surface_y - top_right_h),
            Pos2::new(cx + half_w, surface_y - 2.5),
        ];
        p.add(egui::Shape::convex_polygon(pts, col, Stroke::new(1.2_f32, Color32::BLACK)));
        p.line_segment([Pos2::new(cx, surface_y - 2.5), Pos2::new(cx, surface_y - 9.0)], Stroke::new(1.4_f32, Color32::BLACK));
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
        let base_y = avail.top() + 58.0;
        let to_px = |x_mm: f32, y_mm: f32| -> Pos2 {
            Pos2::new(cx + (x_mm + x_offset_mm) * scale, base_y + y_mm * scale)
        };
        p.text(
            Pos2::new(avail.center().x, avail.top() + 14.0),
            Align2::CENTER_CENTER,
            format!("2D ISO/ASME CALIBRATION BLOCK: {}  (Drag probe | Right-Click: Flip Direction)", self.state.cal_block.label()),
            FontId::proportional(11.2),
            Color32::from_rgb(130, 210, 255),
        );

        match self.state.cal_block {
            CalBlock::V1 => {
                if self.state.v1_flat_25mm {
                    let r = Rect::from_min_max(to_px(-150.0, 0.0), to_px(150.0, 25.0));
                    p.rect(r, CornerRadius::ZERO, STEEL_GREY, Stroke::new(1.4_f32, Color32::WHITE), StrokeKind::Inside);
                    p.text(r.center(), Align2::CENTER_CENTER, "V1 BLOCK FLAT — 25.0 mm THICKNESS (0° CAL: 25, 50, 75, 100 mm)", FontId::proportional(10.5), Color32::WHITE);
                } else {
                    // TRUE ISO 2400 V1 SILHOUETTE (x in [-150..+150] = 0..300mm, height = 100mm):
                    // Left resolution step (85mm for x in [-150..-128], 91mm slot [-128..-118], 100mm [-118..+50]) + R100 quadrant centered at (+50, 0)!
                    let mut poly = vec![
                        to_px(-150.0, 0.0),
                        to_px(150.0, 0.0),
                    ];
                    // R100 arc from (150, 0) down-left to (50, 100)
                    for i in 0..=24 {
                        let a = (i as f32 / 24.0) * std::f32::consts::FRAC_PI_2;
                        poly.push(to_px(50.0 + 100.0 * a.cos(), 100.0 * a.sin()));
                    }
                    poly.push(to_px(-118.0, 100.0));
                    poly.push(to_px(-118.0, 91.0));
                    poly.push(to_px(-128.0, 91.0));
                    poly.push(to_px(-128.0, 85.0));
                    poly.push(to_px(-150.0, 85.0));
                    p.add(egui::Shape::convex_polygon(
                        vec![to_px(-150.0, 0.0), to_px(50.0, 0.0), to_px(50.0, 100.0), to_px(-118.0, 100.0), to_px(-150.0, 85.0)],
                        STEEL_GREY,
                        Stroke::NONE,
                    ));
                    // R100 quadrant fill
                    let mut quad_arc = vec![to_px(50.0, 0.0)];
                    for i in 0..=24 {
                        let a = (i as f32 / 24.0) * std::f32::consts::FRAC_PI_2;
                        quad_arc.push(to_px(50.0 + 100.0 * a.sin(), 100.0 * a.cos()));
                    }
                    p.add(egui::Shape::convex_polygon(quad_arc, STEEL_GREY, Stroke::NONE));
                    // Crisp white engineering outline
                    poly.push(poly[0]);
                    p.add(egui::Shape::line(poly, Stroke::new(1.5_f32, Color32::from_rgb(220, 226, 234))));

                    // Ø50 mm Perspex (Acrylic) circular insert at x_b=120 -> x=-30, y=35
                    let hc = to_px(-30.0, 35.0);
                    p.circle_filled(hc, 25.0 * scale, Color32::from_rgba_unmultiplied(195, 224, 245, 215));
                    p.circle_stroke(hc, 25.0 * scale, Stroke::new(1.3_f32, Color32::BLACK));
                    p.text(hc, Align2::CENTER_CENTER, "Ø50\nPerspex", FontId::proportional(9.0), Color32::from_rgb(20, 30, 45));

                    // Ø1.5 mm sensitivity hole at x_b=35 -> x=-115, y=15
                    let sdh = to_px(-115.0, 15.0);
                    p.circle_filled(sdh, (1.5 * scale).max(2.5), Color32::from_rgb(25, 215, 255));

                    // Engraved R100 Index Zero Mark at x=+50 (200mm) + Angle Scale marks (45°, 60°, 70°) along top!
                    let idx0 = to_px(50.0, 0.0);
                    p.line_segment([Pos2::new(idx0.x, idx0.y - 4.0), Pos2::new(idx0.x, idx0.y + 10.0)], Stroke::new(2.0_f32, Color32::YELLOW));
                    p.text(Pos2::new(idx0.x, idx0.y + 16.0), Align2::CENTER_CENTER, "0 (200mm)", FontId::proportional(8.5), Color32::YELLOW);

                    for &ang in &[45.0_f32, 60.0, 70.0] {
                        // Angle mark where aiming LEFT hits Ø50mm center (-30, 35): x = -30 + 35*tan(ang)
                        let ax = -30.0 + 35.0 * ang.to_radians().tan();
                        if ax < 145.0 {
                            let mp = to_px(ax, 0.0);
                            p.line_segment([Pos2::new(mp.x, mp.y), Pos2::new(mp.x, mp.y + 6.0)], Stroke::new(1.2_f32, Color32::from_rgb(130, 230, 255)));
                            p.text(Pos2::new(mp.x, mp.y + 12.0), Align2::CENTER_CENTER, format!("{}°", ang as i32), FontId::proportional(8.0), Color32::from_rgb(150, 235, 255));
                        }
                    }
                    p.text(to_px(100.0, 62.0), Align2::CENTER_CENTER, "R100", FontId::proportional(10.0), Color32::WHITE);
                    p.text(to_px(-135.0, 72.0), Align2::CENTER_CENTER, "85/91", FontId::proportional(8.5), Color32::WHITE);
                }
            }
            CalBlock::V2 => {
                // TRUE ISO 7963 V2 MINIATURE BLOCK (75 x 43 mm):
                // Concentric center O = (0, 0) on top scanning face! Left arc R25, Right arc R50, Ø5 mm hole at (0, 15 mm)!
                let mut pts = Vec::new();
                // Right R50 arc from (50, 0) down to y = 43 (asin(43/50) = 59.3 deg)
                let max_r50 = (43.0_f32 / 50.0).asin();
                for i in 0..=20 {
                    let a = (i as f32 / 20.0) * max_r50;
                    pts.push(to_px(50.0 * a.cos(), 50.0 * a.sin()));
                }
                // Flat bottom edge to x = -10, y = 43
                pts.push(to_px(-10.0, 43.0));
                // Left R25 arc from bottom-left up to (-25, 0)
                for i in 0..=16 {
                    let a = std::f32::consts::FRAC_PI_2 - (i as f32 / 16.0) * std::f32::consts::FRAC_PI_2;
                    pts.push(to_px(-25.0 * a.cos(), 25.0 * a.sin()));
                }
                p.add(egui::Shape::convex_polygon(pts, STEEL_GREY, Stroke::new(1.5_f32, Color32::from_rgb(225, 230, 238))));

                // Ø5.0 mm through-hole at (0, 15 mm)
                let hc = to_px(0.0, 15.0);
                p.circle_filled(hc, 2.5 * scale, Color32::from_rgb(26, 28, 34));
                p.circle_stroke(hc, 2.5 * scale, Stroke::new(1.2_f32, Color32::from_rgb(60, 225, 255)));

                // Concentric Center Index Mark at (0, 0)
                let idx0 = to_px(0.0, 0.0);
                p.line_segment([Pos2::new(idx0.x, idx0.y - 4.0), Pos2::new(idx0.x, idx0.y + 8.0)], Stroke::new(2.0_f32, Color32::YELLOW));
                p.text(Pos2::new(idx0.x, idx0.y - 11.0), Align2::CENTER_CENTER, "0 (R25/R50 Center)", FontId::proportional(8.8), Color32::YELLOW);
                p.text(to_px(33.0, 22.0), Align2::CENTER_CENTER, "R50", FontId::proportional(10.0), Color32::WHITE);
                p.text(to_px(-15.0, 14.0), Align2::CENTER_CENTER, "R25", FontId::proportional(9.5), Color32::WHITE);
                p.text(to_px(0.0, 26.0), Align2::CENTER_CENTER, "Ø5mm", FontId::proportional(8.5), Color32::from_rgb(130, 230, 255));
            }
            CalBlock::Asme => {
                // TRUE ASME SEC V ART 4 BASIC BLOCK: staggered 1/4T, 1/2T, 3/4T SDHs + 2%T OD/ID Notches!
                let wt = self.state.wall_thickness_mm.max(12.0);
                let y_scale = (scale * 1.4).min((avail.bottom() - base_y - 22.0) / wt);
                let blk = Rect::from_min_max(
                    Pos2::new(cx - 115.0 * scale, base_y),
                    Pos2::new(cx + 115.0 * scale, base_y + wt * y_scale),
                );
                p.rect(blk, CornerRadius::ZERO, STEEL_GREY, Stroke::new(1.5_f32, Color32::WHITE), StrokeKind::Inside);
                for &(hx, frac, lbl) in &[(-20.0_f32, 0.25_f32, "1/4T"), (0.0, 0.50, "1/2T"), (20.0, 0.75, "3/4T")] {
                    let hc = Pos2::new(cx + hx * scale, base_y + wt * frac * y_scale);
                    p.circle_filled(hc, 4.2, Color32::from_rgb(24, 28, 34));
                    p.circle_stroke(hc, 4.2, Stroke::new(1.3_f32, Color32::from_rgb(55, 225, 255)));
                    p.text(Pos2::new(hc.x, hc.y - 9.0), Align2::CENTER_CENTER, lbl, FontId::proportional(8.8), Color32::YELLOW);
                }
                // 2% T OD & ID EDM notches
                let od_n = Pos2::new(cx + 65.0 * scale, base_y);
                let id_n = Pos2::new(cx - 65.0 * scale, blk.bottom());
                p.line_segment([od_n, Pos2::new(od_n.x, od_n.y + 5.0)], Stroke::new(2.2_f32, Color32::YELLOW));
                p.line_segment([id_n, Pos2::new(id_n.x, id_n.y - 5.0)], Stroke::new(2.2_f32, Color32::YELLOW));
                p.text(Pos2::new(od_n.x, od_n.y + 12.0), Align2::CENTER_CENTER, "OD 2%T", FontId::proportional(8.0), Color32::YELLOW);
                p.text(Pos2::new(id_n.x, id_n.y - 12.0), Align2::CENTER_CENTER, "ID 2%T", FontId::proportional(8.0), Color32::YELLOW);

                for r in &sim_frame.rays {
                    let a = Pos2::new(cx + r.p0[0] * scale, base_y + r.p0[1] * y_scale);
                    let b = Pos2::new(cx + r.p1[0] * scale, base_y + r.p1[1] * y_scale);
                    p.line_segment([a, b], Stroke::new(1.6_f32, Color32::from_rgb(75, 255, 115)));
                }
                self.draw_probe_wedge(p, cx + self.state.tx_x_mm * scale, base_y, scale, self.state.probe_angle.color(), self.state.probe_dir_right, self.state.probe_angle.is_compression());
                return;
            }
            CalBlock::StepWedge => {
                let y_scale = (scale * 1.4).min((avail.bottom() - base_y - 22.0) / 26.0);
                for s in 0..5 {
                    let x0 = cx + (-100.0 + s as f32 * 40.0) * scale;
                    let h = (s + 1) as f32 * 5.0 * y_scale;
                    let r = Rect::from_min_size(Pos2::new(x0, base_y), Vec2::new(40.0 * scale, h));
                    p.rect(r, CornerRadius::ZERO, STEEL_GREY, Stroke::new(1.3_f32, Color32::WHITE), StrokeKind::Inside);
                    p.text(r.center(), Align2::CENTER_CENTER, format!("{} mm", (s + 1) * 5), FontId::proportional(10.0), Color32::WHITE);
                }
                for r in &sim_frame.rays {
                    let a = Pos2::new(cx + r.p0[0] * scale, base_y + r.p0[1] * y_scale);
                    let b = Pos2::new(cx + r.p1[0] * scale, base_y + r.p1[1] * y_scale);
                    p.line_segment([a, b], Stroke::new(1.8_f32, Color32::from_rgb(75, 255, 115)));
                }
                self.draw_probe_wedge(p, cx + self.state.tx_x_mm * scale, base_y, scale, self.state.probe_angle.color(), self.state.probe_dir_right, self.state.probe_angle.is_compression());
                return;
            }
            CalBlock::None => {}
        }

        // Draw rays and probe for V1 / V2
        for r in &sim_frame.rays {
            let a = to_px(r.p0[0], r.p0[1]);
            let b = to_px(r.p1[0], r.p1[1]);
            let st = if r.is_center {
                Stroke::new(1.8_f32, Color32::from_rgb(75, 255, 115))
            } else {
                Stroke::new(0.9_f32, Color32::from_rgba_unmultiplied(105, 225, 255, 145))
            };
            p.line_segment([a, b], st);
        }
        self.draw_probe_wedge(p, to_px(self.state.tx_x_mm, 0.0).x, base_y, scale, self.state.probe_angle.color(), self.state.probe_dir_right, self.state.probe_angle.is_compression());
    }

    fn draw_strip_overlay(&mut self, ui: &mut egui::Ui, avail: Rect) {
        let strip_rect = Rect::from_min_max(Pos2::new(avail.left() + 6.0, avail.top() + 6.0), Pos2::new(avail.left() + 260.0, avail.bottom() - 8.0));
        let p = ui.painter();
        p.rect_filled(strip_rect, CornerRadius::ZERO, Color32::BLACK);
        p.rect_stroke(strip_rect, CornerRadius::ZERO, Stroke::new(1.2_f32, ADOBE_ACCENT), StrokeKind::Inside);
        let left_col = Rect::from_min_max(Pos2::new(strip_rect.left() + 4.0, strip_rect.top() + 18.0), Pos2::new(strip_rect.center().x - 2.0, strip_rect.bottom() - 6.0));
        let right_col = Rect::from_min_max(Pos2::new(strip_rect.center().x + 2.0, strip_rect.top() + 18.0), Pos2::new(strip_rect.right() - 4.0, strip_rect.bottom() - 6.0));
        p.text(Pos2::new(left_col.center().x, strip_rect.top() + 9.0), Align2::CENTER_CENTER, "AMP & TRANSIT", FontId::proportional(9.5), Color32::WHITE);
        p.text(Pos2::new(right_col.center().x, strip_rect.top() + 9.0), Align2::CENTER_CENTER, "C-SCAN MAP", FontId::proportional(9.5), Color32::WHITE);
        p.rect_filled(left_col, CornerRadius::ZERO, Color32::WHITE);
        p.rect_filled(right_col, CornerRadius::ZERO, map_amplitude_color(0.0, self.state.color_map_scheme));

        let n = self.cached_strip.len().max(1);
        let row_h = (left_col.height() / n as f32).max(1.0);
        let mut amp_pts = Vec::with_capacity(n);
        for (i, row) in self.cached_strip.iter().enumerate() {
            let y = left_col.top() + (i as f32 / n as f32) * left_col.height();
            if row.transit_amp_pct > 0.5 && row.transit_frac > 0.01 {
                let bar_w = row.transit_frac * left_col.width() * 0.85;
                let tcol = if row.transit_amp_pct > 80.0 { Color32::YELLOW } else if row.transit_amp_pct >= 40.0 { Color32::RED } else { Color32::from_rgb(20, 195, 35) };
                p.rect_filled(Rect::from_min_size(Pos2::new(left_col.left(), y), Vec2::new(bar_w, row_h + 0.5)), CornerRadius::ZERO, tcol);
            }
            amp_pts.push(Pos2::new(left_col.left() + (row.amp_pct / 100.0).clamp(0.0, 1.0) * left_col.width(), y));
            let bin_w = right_col.width() / 32.0;
            for (bi, &bv) in row.map_bins.iter().enumerate() {
                if bv > 8.0 {
                    p.rect_filled(Rect::from_min_size(Pos2::new(right_col.left() + bi as f32 * bin_w, y), Vec2::new(bin_w + 0.5, row_h + 0.5)), CornerRadius::ZERO, map_amplitude_color(bv, self.state.color_map_scheme));
                }
            }
        }
        p.add(egui::Shape::line(amp_pts, Stroke::new(1.2_f32, Color32::BLACK)));
        let circ = self.state.pipe_circumference_mm();
        let cur_y = left_col.top() + (self.state.scan_pos_mm / circ).clamp(0.0, 1.0) * left_col.height();
        p.line_segment([Pos2::new(left_col.left(), cur_y), Pos2::new(right_col.right(), cur_y)], Stroke::new(1.5_f32, Color32::RED));
    }

    fn draw_tofd_overlay(&mut self, ui: &mut egui::Ui, avail: Rect) {
        let tofd_rect = Rect::from_min_max(Pos2::new(avail.left() + 6.0, avail.top() + 6.0), Pos2::new(avail.left() + 260.0, avail.bottom() - 8.0));
        let p = ui.painter();
        p.rect_filled(tofd_rect, CornerRadius::ZERO, Color32::BLACK);
        p.rect_stroke(tofd_rect, CornerRadius::ZERO, Stroke::new(1.2_f32, ADOBE_ACCENT), StrokeKind::Inside);
        let dscan = Rect::from_min_max(Pos2::new(tofd_rect.left() + 4.0, tofd_rect.top() + 18.0), Pos2::new(tofd_rect.right() - 4.0, tofd_rect.bottom() - 6.0));
        p.text(Pos2::new(dscan.center().x, tofd_rect.top() + 9.0), Align2::CENTER_CENTER, "TOFD D-SCAN (GREYSCALE)", FontId::proportional(9.5), Color32::WHITE);
        p.rect_filled(dscan, CornerRadius::ZERO, Color32::from_rgb(128, 128, 128));
        let nrows = self.cached_tofd.len().max(1);
        let row_h = (dscan.height() / nrows as f32).max(1.0);
        for (ri, col) in self.cached_tofd.iter().enumerate() {
            let y = dscan.top() + (ri as f32 / nrows as f32) * dscan.height();
            let ncols = col.rf_samples.len().max(1);
            let cw = (dscan.width() / ncols as f32).max(1.0);
            for (ci, &v) in col.rf_samples.iter().enumerate() {
                if v.abs() > 0.04 {
                    let g = (128.0 + v * 126.0).clamp(0.0, 255.0) as u8;
                    p.rect_filled(Rect::from_min_size(Pos2::new(dscan.left() + ci as f32 * cw, y), Vec2::new(cw + 0.6, row_h + 0.6)), CornerRadius::ZERO, Color32::from_rgb(g, g, g));
                }
            }
        }
        let circ = self.state.pipe_circumference_mm();
        let cur_y = dscan.top() + (self.state.scan_pos_mm / circ).clamp(0.0, 1.0) * dscan.height();
        p.line_segment([Pos2::new(dscan.left(), cur_y), Pos2::new(dscan.right(), cur_y)], Stroke::new(1.5_f32, Color32::RED));
    }

    fn draw_rast_overlay(&mut self, ui: &mut egui::Ui, avail: Rect) {
        let rast_rect = Rect::from_min_max(Pos2::new(avail.left() + 8.0, avail.top() + 18.0), Pos2::new(avail.right() - 12.0, avail.top() + avail.height() * 0.45));
        let p = ui.painter();
        p.rect_filled(rast_rect, CornerRadius::ZERO, Color32::BLACK);
        p.rect_stroke(rast_rect, CornerRadius::ZERO, Stroke::new(1.2_f32, ADOBE_ACCENT), StrokeKind::Inside);
        let origin = Pos2::new(rast_rect.center().x, rast_rect.top() + 16.0);
        let scale = (rast_rect.width() * 0.45) / 130.0;
        for r_mm in (20..=120).step_by(20) {
            let rad = r_mm as f32 * scale;
            let mut pts = Vec::new();
            for deg in 0..=180 {
                let a = (deg as f32).to_radians();
                let pt = Pos2::new(origin.x + rad * a.cos(), origin.y + rad * a.sin());
                if rast_rect.contains(pt) {
                    pts.push(pt);
                }
            }
            if pts.len() >= 2 {
                p.add(egui::Shape::line(pts, Stroke::new(0.8_f32, Color32::from_rgb(25, 75, 225))));
            }
        }
        let dir = if self.state.probe_dir_right { 1.0_f32 } else { -1.0_f32 };
        for m in &self.state.rast_marks {
            let rad = m.range_mm * scale;
            let a = m.angle_deg.to_radians();
            let pt = Pos2::new(origin.x + dir * rad * a.sin(), origin.y + rad * a.cos());
            if rast_rect.contains(pt) {
                let col = if m.amp_pct >= 65.0 { Color32::RED } else { Color32::from_rgb(60, 120, 255) };
                p.circle_filled(pt, 3.5, col);
            }
        }
    }

    fn draw_radiograph_overlay(&mut self, ui: &mut egui::Ui, avail: Rect) {
        let rad_rect = Rect::from_min_max(Pos2::new(avail.left() + 8.0, avail.top() + 12.0), Pos2::new(avail.left() + 120.0, avail.bottom() - 12.0));
        let p = ui.painter();
        p.rect_filled(rad_rect, CornerRadius::ZERO, Color32::from_rgb(24, 28, 32));
        p.rect_stroke(rad_rect, CornerRadius::ZERO, Stroke::new(1.2_f32, Color32::YELLOW), StrokeKind::Inside);
        p.text(Pos2::new(rad_rect.center().x, rad_rect.top() + 10.0), Align2::CENTER_CENTER, "RADIOGRAPH", FontId::proportional(9.5), Color32::YELLOW);
        let band = Rect::from_min_max(Pos2::new(rad_rect.center().x - 16.0, rad_rect.top() + 20.0), Pos2::new(rad_rect.center().x + 16.0, rad_rect.bottom() - 6.0));
        p.rect_filled(band, CornerRadius::ZERO, Color32::from_rgb(95, 102, 108));
        let circ = self.state.pipe_circumference_mm();
        for def in &self.state.defects {
            if !def.enabled || def.segments.is_empty() { continue; }
            let y0 = band.top() + (def.circ_start_mm / circ).clamp(0.0, 1.0) * band.height();
            let y1 = band.top() + ((def.circ_start_mm + def.circ_length_mm) / circ).clamp(0.0, 1.0) * band.height();
            p.rect_filled(Rect::from_min_max(Pos2::new(band.center().x - 4.5, y0), Pos2::new(band.center().x + 4.5, y1.max(y0 + 5.0))), CornerRadius::same(2), Color32::from_rgb(16, 18, 22));
        }
    }

    fn draw_tky_workspace(&mut self, ui: &mut egui::Ui, _sim_frame: &SimFrame) {
        let avail = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(avail, Sense::click_and_drag());
        let p = ui.painter();
        p.rect_filled(avail, CornerRadius::ZERO, Color32::from_rgb(26, 28, 34));
        let sc = self.state.tky_scale;
        let cx = avail.center().x + 30.0;
        let cy = avail.center().y + 20.0;
        let ring_c = Pos2::new(avail.left() + 185.0, cy + 10.0);
        p.circle_filled(ring_c, 130.0 * sc, STEEL_GREY);
        p.circle_filled(ring_c, 84.0 * sc, Color32::from_rgb(26, 28, 34));

        let chord = Rect::from_min_size(Pos2::new(cx - 45.0 * sc, cy - 140.0 * sc), Vec2::new(72.0 * sc, 280.0 * sc));
        p.rect(chord, CornerRadius::ZERO, STEEL_GREY, Stroke::new(1.2_f32, Color32::WHITE), StrokeKind::Inside);

        let ba = (-35.0_f32).to_radians();
        let b0 = Pos2::new(chord.right() - 8.0, cy - 25.0 * sc);
        let b_len = 200.0 * sc;
        let b_thick = 62.0 * sc;
        let (ux, uy) = (ba.cos(), ba.sin());
        let (nx, ny) = (-uy, ux);
        let b1 = Pos2::new(b0.x + ux * b_len, b0.y + uy * b_len);
        let b2 = Pos2::new(b1.x + nx * b_thick, b1.y + ny * b_thick);
        let b3 = Pos2::new(b0.x + nx * b_thick, b0.y + ny * b_thick);
        p.add(egui::Shape::convex_polygon(vec![b0, b1, b2, b3], STEEL_GREY, Stroke::new(1.2_f32, Color32::WHITE)));

        if resp.dragged() || resp.clicked() {
            if let Some(mpos) = resp.interact_pointer_pos() {
                let t = (((mpos.x - b0.x) * ux + (mpos.y - b0.y) * uy) / b_len).clamp(0.08, 0.92);
                self.state.tky_probe_t = t;
            }
        }
        let probe_pt = Pos2::new(b0.x + ux * b_len * self.state.tky_probe_t, b0.y + uy * b_len * self.state.tky_probe_t);
        let rad = self.state.effective_angle_deg().to_radians();
        let mut cur = probe_pt;
        let mut d_in = rad.cos();
        let d_along = -rad.sin();
        for _ in 0..3 {
            let len = b_thick / d_in.abs().max(0.2);
            let nxt = Pos2::new(cur.x + ux * d_along * len + nx * d_in * len, cur.y + uy * d_along * len + ny * d_in * len);
            p.line_segment([cur, nxt], Stroke::new(1.8_f32, Color32::from_rgb(70, 255, 110)));
            cur = nxt;
            d_in = -d_in;
        }
        p.circle_filled(probe_pt, 10.0, self.state.probe_angle.color());
    }

    fn draw_ascan_crt_generic(
        &self,
        ui: &mut egui::Ui,
        size: Vec2,
        bg: Color32,
        grid_col: Color32,
        trace_col: Color32,
        sim_frame: &SimFrame,
        show_gates: bool,
    ) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, bg);
        p.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.3_f32, Color32::WHITE), StrokeKind::Inside);
        let inner = rect.shrink2(Vec2::new(3.0, 3.0));
        for gx in 1..10 {
            let x = inner.left() + (gx as f32 / 10.0) * inner.width();
            p.line_segment([Pos2::new(x, inner.top()), Pos2::new(x, inner.bottom())], Stroke::new(0.7_f32, grid_col));
        }
        for gy in 1..5 {
            let y = inner.top() + (gy as f32 / 5.0) * inner.height();
            p.line_segment([Pos2::new(inner.left(), y), Pos2::new(inner.right(), y)], Stroke::new(0.7_f32, grid_col));
        }
        let pts: Vec<Pos2> = sim_frame
            .waveform
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let fx = i as f32 / (ASCAN_SAMPLES - 1) as f32;
                let fy = if sim_frame.is_rf {
                    0.5 - (v / 200.0).clamp(-0.48, 0.48)
                } else {
                    1.0 - (v / 105.0).clamp(0.0, 1.0)
                };
                Pos2::new(inner.left() + fx * inner.width(), inner.top() + fy * inner.height())
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.6_f32, trace_col)));
        if show_gates && !sim_frame.is_rf && self.state.amp_gate.enabled {
            let x0 = ((self.state.amp_gate.start_mm - self.state.x_shift_mm) / self.state.range_mm.max(1.0)).clamp(0.0, 1.0);
            let x1 = ((self.state.amp_gate.start_mm + self.state.amp_gate.width_mm - self.state.x_shift_mm) / self.state.range_mm.max(1.0)).clamp(0.0, 1.0);
            let y = 1.0 - (self.state.amp_gate.level_pct / 105.0).clamp(0.0, 1.0);
            if x1 > x0 {
                p.line_segment([Pos2::new(inner.left() + x0 * inner.width(), inner.top() + y * inner.height()), Pos2::new(inner.left() + x1 * inner.width(), inner.top() + y * inner.height())], Stroke::new(2.5_f32, Color32::RED));
            }
        }
    }

    fn draw_analog_ut7_contents(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        ui.vertical(|ui| {
            self.draw_ascan_crt_generic(ui, Vec2::new(330.0, 175.0), CRT_BLUE, Color32::BLACK, Color32::from_rgb(0, 245, 255), sim_frame, true);
            ui.add_space(6.0);
            ui.add(egui::Slider::new(&mut self.state.range_mm, 25.0..=300.0).text("RANGE (mm)"));
            ui.add(egui::Slider::new(&mut self.state.gain_db, 0.0..=80.0).text("AMP (dB)"));
            ui.add(egui::Slider::new(&mut self.state.x_shift_mm, -40.0..=80.0).text("X-SHIFT (mm)"));
            ui.add(egui::Slider::new(&mut self.state.suppression_pct, 0.0..=60.0).text("SUPPRESSION (%)"));
        });
    }

    fn draw_digital_ut3_contents(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        let yellow = Color32::from_rgb(245, 240, 40);
        egui::Frame::new().fill(Color32::BLACK).stroke(Stroke::new(1.5_f32, Color32::WHITE)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
            ui.label(egui::RichText::new(format!("GAIN {:02.0}dB   RANGE {:5.1}   REJ {:.0}%", self.state.gain_db, self.state.range_mm, self.state.suppression_pct)).color(yellow).monospace().size(11.0));
            self.draw_ascan_crt_generic(ui, Vec2::new(315.0, 155.0), Color32::BLACK, Color32::from_rgb(135, 130, 20), yellow, sim_frame, true);
            ui.label(egui::RichText::new(format!("VEL {:4.0}  ANGLE {:4.1}  ZERO {:4.1}", self.state.active_velocity_ms(), self.state.effective_angle_deg(), self.state.zero_offset_us)).color(yellow).monospace().size(10.0));
        });
        ui.add_space(4.0);
        ui.add(egui::Slider::new(&mut self.state.gain_db, 0.0..=80.0).text("GAIN (dB)"));
        ui.add(egui::Slider::new(&mut self.state.range_mm, 25.0..=300.0).text("RANGE (mm)"));
    }

    fn draw_aut_tofd_detector_contents(&mut self, ui: &mut egui::Ui, sim_frame: &SimFrame) {
        let trace_col = if sim_frame.is_rf { Color32::from_rgb(245, 240, 20) } else { Color32::from_rgb(20, 240, 20) };
        self.draw_ascan_crt_generic(ui, Vec2::new(330.0, 165.0), CRT_TEAL, Color32::BLACK, trace_col, sim_frame, !sim_frame.is_rf);
        ui.add_space(6.0);
        let mut ch = false;
        ch |= ui.add(egui::Slider::new(&mut self.state.gain_db, 0.0..=80.0).text("AMP (dB)")).changed();
        ch |= ui.add(egui::Slider::new(&mut self.state.range_mm, 25.0..=200.0).text("Range (mm)")).changed();
        ch |= ui.add(egui::Slider::new(&mut self.state.amp_gate.start_mm, 4.0..=120.0).text("Gate Start (mm)")).changed();
        ch |= ui.add(egui::Slider::new(&mut self.state.amp_gate.width_mm, 4.0..=60.0).text("Gate Width (mm)")).changed();
        ch |= ui.add(egui::Slider::new(&mut self.state.amp_gate.level_pct, 5.0..=90.0).text("Gate Level (%)")).changed();
        if ch {
            self.mark_dirty();
        }
    }

    fn draw_defect_editor_window(&mut self, ctx: &egui::Context) {
        let mut open = self.state.defect_edit_mode;
        egui::Window::new("Defect Editor — Pipe Circle-View").open(&mut open).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(210.0, 210.0), Sense::click_and_drag());
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(22, 24, 28));
                let c = rect.center();
                let r_out = 86.0_f32;
                let r_in = 66.0_f32;
                p.circle_filled(c, r_out, STEEL_GREY);
                p.circle_filled(c, r_in, Color32::from_rgb(22, 24, 28));
                let circ = self.state.pipe_circumference_mm();
                for (idx, def) in self.state.defects.iter().enumerate() {
                    if !def.enabled { continue; }
                    let a0 = (def.circ_start_mm / circ) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let a1 = ((def.circ_start_mm + def.circ_length_mm) / circ) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let col = if idx == self.state.selected_defect_slot { Color32::RED } else { Color32::from_rgb(190, 95, 95) };
                    let arc: Vec<Pos2> = (0..=16).map(|s| {
                        let a = a0 + (a1 - a0) * (s as f32 / 16.0);
                        Pos2::new(c.x + (r_in + 10.0) * a.cos(), c.y + (r_in + 10.0) * a.sin())
                    }).collect();
                    p.add(egui::Shape::line(arc, Stroke::new(8.0_f32, col)));
                }
                if resp.clicked() || resp.dragged() {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        let ang = (pos.y - c.y).atan2(pos.x - c.x) + std::f32::consts::FRAC_PI_2;
                        let slot = self.state.selected_defect_slot.min(7);
                        self.state.defects[slot].circ_start_mm = (ang.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU) * circ;
                        self.mark_dirty();
                    }
                }
                ui.vertical(|ui| {
                    for i in 0..8 {
                        let mk = if self.state.defects[i].enabled { " ●" } else { "" };
                        ui.radio_value(&mut self.state.selected_defect_slot, i, format!("Defect {}{}", i + 1, mk));
                    }
                    let slot = self.state.selected_defect_slot.min(7);
                    ui.add(egui::DragValue::new(&mut self.state.defects[slot].circ_length_mm).range(5.0..=250.0).prefix("Len: ").suffix(" mm"));
                    if ui.button("Add Sample Flaw").clicked() {
                        let d = &mut self.state.defects[slot];
                        d.enabled = true;
                        if d.segments.is_empty() {
                            d.segments.push(([-2.0, 7.0], [1.8, 13.0]));
                        }
                        self.mark_dirty();
                    }
                    if ui.button("Erase Defect").clicked() {
                        self.state.defects[slot].enabled = false;
                        self.state.defects[slot].segments.clear();
                        self.mark_dirty();
                    }
                });
            });
        });
        self.state.defect_edit_mode = open;
    }

    fn draw_sizing_window(&mut self, ctx: &egui::Context, sim_frame: &SimFrame) {
        let mut open = self.state.show_size_tool;
        egui::Window::new("Flaw Sizing & 6dB Drop").open(&mut open).resizable(false).show(ctx, |ui| {
            if let Some(ref e) = sim_frame.max_echo {
                ui.label(format!("Peak Echo: {} ({:.1}% FSH)", e.label, e.amp_pct));
                ui.label(format!("Sound Path (S): {:.2} mm", e.sound_path_mm));
                ui.label(format!("Surface Distance (P): {:.2} mm", e.surface_dist_mm));
                ui.label(format!("Depth (d): {:.2} mm", e.depth_mm));
                ui.label(format!("6dB Drop Level: {:.1}% FSH", e.amp_pct * 0.5));
            } else {
                ui.label("No flaw echo detected at current probe position.");
            }
        });
        self.state.show_size_tool = open;
    }

    fn draw_acc_rej_window(&mut self, ctx: &egui::Context, sim_frame: &SimFrame) {
        let mut open = self.state.show_acc_rej;
        egui::Window::new("Accept / Reject Evaluation (DAC / 40% FSH)").open(&mut open).resizable(false).show(ctx, |ui| {
            let peak = sim_frame.amp_gate_peak_pct;
            let over_dac = sim_frame.gate1_db_vs_dac.map_or(peak >= 40.0, |db| db >= 0.0);
            let col = if over_dac { Color32::from_rgb(255, 85, 85) } else { Color32::from_rgb(80, 235, 110) };
            ui.label(egui::RichText::new(if over_dac { "REJECTABLE INDICATION" } else { "ACCEPTABLE" }).strong().size(14.0).color(col));
            ui.label(format!("Gate 1 Peak: {:.1}% FSH", peak));
            if let Some(db) = sim_frame.gate1_db_vs_dac {
                ui.label(format!("Relative to DAC: {:+.1} dB", db));
            }
        });
        self.state.show_acc_rej = open;
    }

    fn draw_about_window(&mut self, ctx: &egui::Context) {
        let mut open = self.state.show_about;
        egui::Window::new("About UT Studio").open(&mut open).resizable(false).show(ctx, |ui| {
            ui.heading("UT Studio — Ultrasonic NDT Training Workstation");
            ui.label("• Digital XT Pro handheld flaw detector with carrier-modulated A-scan & interactive DAC curve builder");
            ui.label("• Interactive 3D specimens: Pipe Cylinder (Weld / Seamless), Elbow 90°, Elbow 45°, TEE, Flat Plate, Cal Blocks");
            ui.label("• Articulated 3D ultrasonic probe & live multi-skip beam ray tracing");
            ui.label("• Built in Rust with no license or access code required");
        });
        self.state.show_about = open;
    }

    fn draw_help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.state.show_help;
        egui::Window::new("Controls & Training Guide").open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label("• Left-Drag in 3D Viewport: Orbit 3D Specimen & Probe");
            ui.label("• Right-Drag / Shift+Drag in 3D, or Drag in 2D: Scan Ultrasonic Probe");
            ui.label("• Arrow Keys: Move TX probe across/around specimen (Shift+Arrows for RX)");
            ui.label("• DAC Training: Select ASME Cal Block -> peak 1/4T, 1/2T, 3/4T holes -> press ENTER or F2 (Insert) on Digital XT Pro!");
            ui.label("• F2: Toggle Instrument Dock | F3: Cap Damping | F10: Save Screenshot");
        });
        self.state.show_help = open;
    }
}
