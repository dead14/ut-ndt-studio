use crate::model::*;
use crate::physics::*;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};

/// Draws the realistic handheld Digital XT Pro Ultrasonic Flaw Detector.
/// Starts cleanly in plain UT mode (NO pre-baked DAC) and supports authentic
/// 2-point CAL ZERO / CAL VEL calibration and step-by-step ASME DAC curve construction.
pub fn draw_digital_xt_pro(
    ui: &mut egui::Ui,
    state: &mut SimState,
    sim_frame: &SimFrame,
    peak_trace: &[f32],
) -> bool {
    let mut dirty = false;

    egui::Frame::new()
        .fill(Color32::from_rgb(28, 30, 34))
        .stroke(Stroke::new(2.0_f32, Color32::from_rgb(56, 60, 68)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(7))
        .show(ui, |ui| {
            ui.set_width(308.0);

            // Top dual BNC connector stubs & header nameplate
            let (top_rect, _) = ui.allocate_exact_size(Vec2::new(308.0, 26.0), Sense::hover());
            let tp = ui.painter();
            for dx in [-24.0_f32, 24.0] {
                let bnc = Rect::from_center_size(Pos2::new(top_rect.center().x + dx, top_rect.top() + 4.0), Vec2::new(14.0, 8.0));
                tp.rect(bnc, CornerRadius::same(1), Color32::from_rgb(185, 192, 200), Stroke::new(1.0_f32, Color32::from_rgb(80, 84, 90)), StrokeKind::Inside);
            }
            let badge = Rect::from_min_max(Pos2::new(top_rect.left() + 8.0, top_rect.top() + 8.0), Pos2::new(top_rect.right() - 8.0, top_rect.bottom()));
            tp.rect_filled(badge, CornerRadius::same(3), Color32::from_rgb(16, 18, 22));
            tp.text(Pos2::new(badge.left() + 8.0, badge.center().y), Align2::LEFT_CENTER, "NDT WORKSTATION", FontId::proportional(9.5), Color32::from_rgb(180, 188, 198));
            tp.text(Pos2::new(badge.right() - 8.0, badge.center().y), Align2::RIGHT_CENTER, "DIGITAL XT PRO", FontId::proportional(11.5), Color32::from_rgb(250, 215, 45));

            ui.add_space(4.0);

            // === HIGH-CONTRAST COLOR LCD DISPLAY ===
            egui::Frame::new()
                .fill(Color32::BLACK)
                .stroke(Stroke::new(2.0_f32, Color32::from_rgb(72, 78, 86)))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::same(3))
                .show(ui, |ui| {
                    draw_xt_lcd_screen(ui, state, sim_frame, peak_trace);
                });

            ui.add_space(5.0);

            // === F1 .. F5 SOFTKEYS ROW ===
            let soft_labels = xt_softkey_labels(state);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                for i in 0..5 {
                    let lbl = format!("F{}", i + 1);
                    if keypad_btn(ui, &lbl, &soft_labels[i], Vec2::new(58.0, 26.0), Color32::from_rgb(232, 236, 240), Color32::BLACK) {
                        handle_xt_softkey(state, sim_frame, i);
                        dirty = true;
                    }
                }
            });

            ui.add_space(5.0);

            // === COLOR-CODED TACTILE INSTRUMENT KEYPAD ===
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                // LEFT CLUSTER
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if keypad_btn(ui, "GAIN", "REF", Vec2::new(44.0, 28.0), Color32::from_rgb(60, 185, 240), Color32::BLACK) {
                            if state.second_fn {
                                state.ref_gain_db = state.gain_db;
                                state.second_fn = false;
                                state.status_notice = format!("Reference Gain set to {:.1} dB", state.ref_gain_db);
                            } else {
                                state.xt_active_param = XtActiveParam::Gain;
                            }
                        }
                        if keypad_btn(ui, "UP", "+COARSE", Vec2::new(44.0, 28.0), Color32::from_rgb(20, 195, 85), Color32::BLACK) {
                            adjust_active_param(state, 1.0, true);
                            dirty = true;
                        }
                        if keypad_btn(ui, "DAC", if state.dac_enabled { "ON" } else { "SETUP" }, Vec2::new(44.0, 28.0), Color32::from_rgb(215, 45, 165), Color32::WHITE) {
                            state.xt_menu_page = XtMenuPage::Dac;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if keypad_btn(ui, "<", "-FINE", Vec2::new(44.0, 28.0), Color32::from_rgb(20, 195, 85), Color32::BLACK) {
                            adjust_active_param(state, -1.0, false);
                            dirty = true;
                        }
                        if keypad_btn(ui, "ENTER", if state.xt_menu_page == XtMenuPage::Cal { "CAL" } else { "ADD PT" }, Vec2::new(44.0, 28.0), Color32::from_rgb(215, 45, 165), Color32::WHITE) {
                            if state.xt_menu_page == XtMenuPage::Cal {
                                // Smart ENTER in CAL mode: captures S1 if not set, else S2 and solves!
                                if state.auto_cal.t1_captured_us.is_none() {
                                    capture_cal_zero_step(state, sim_frame);
                                } else {
                                    capture_cal_vel_step(state, sim_frame);
                                }
                            } else {
                                record_dac_point_from_gate1(state, sim_frame);
                            }
                            dirty = true;
                        }
                        if keypad_btn(ui, ">", "+FINE", Vec2::new(44.0, 28.0), Color32::from_rgb(20, 195, 85), Color32::BLACK) {
                            adjust_active_param(state, 1.0, false);
                            dirty = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        let frz_col = if state.freeze_ascan { Color32::from_rgb(130, 235, 255) } else { Color32::from_rgb(60, 185, 240) };
                        if keypad_btn(ui, "FREEZE", if state.freeze_ascan { "ON" } else { "LIVE" }, Vec2::new(44.0, 28.0), frz_col, Color32::BLACK) {
                            state.freeze_ascan = !state.freeze_ascan;
                        }
                        if keypad_btn(ui, "DN", "-COARSE", Vec2::new(44.0, 28.0), Color32::from_rgb(20, 195, 85), Color32::BLACK) {
                            adjust_active_param(state, -1.0, true);
                            dirty = true;
                        }
                        if keypad_btn(ui, "SAVE", "DONE", Vec2::new(44.0, 28.0), Color32::from_rgb(215, 45, 165), Color32::WHITE) {
                            state.dac_setup_mode = false;
                            if state.dac_points.len() >= 2 {
                                state.dac_enabled = true;
                                state.status_notice = format!("DAC Curve saved & active ({} points, Ref {:.1} dB)", state.dac_points.len(), state.ref_gain_db);
                            } else {
                                state.status_notice = "Need at least 2 DAC points to generate curve!".into();
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if keypad_btn(ui, "CAL", "Z/VEL", Vec2::new(44.0, 28.0), Color32::from_rgb(245, 225, 35), Color32::BLACK) {
                            state.xt_menu_page = XtMenuPage::Cal;
                            state.xt_active_param = XtActiveParam::CalRef1;
                        }
                        if keypad_btn(ui, "VEL", "REJECT", Vec2::new(44.0, 28.0), Color32::from_rgb(245, 225, 35), Color32::BLACK) {
                            if state.second_fn {
                                state.xt_active_param = XtActiveParam::Reject;
                                state.second_fn = false;
                            } else {
                                state.xt_active_param = XtActiveParam::Velocity;
                            }
                        }
                        let fn_col = if state.second_fn { Color32::from_rgb(255, 220, 90) } else { Color32::from_rgb(235, 238, 242) };
                        if keypad_btn(ui, "2nd F", if state.second_fn { "ACTIVE" } else { "SHIFT" }, Vec2::new(44.0, 28.0), fn_col, Color32::BLACK) {
                            state.second_fn = !state.second_fn;
                        }
                    });
                });

                // RIGHT CLUSTER
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if keypad_btn(ui, "GATES", "1 / 2", Vec2::new(50.0, 28.0), Color32::from_rgb(235, 55, 65), Color32::WHITE) {
                            state.xt_menu_page = XtMenuPage::Gates;
                            state.xt_active_param = XtActiveParam::Gate1Start;
                        }
                        if keypad_btn(ui, "PULSER", "FREQ/D", Vec2::new(50.0, 28.0), Color32::from_rgb(245, 115, 35), Color32::WHITE) {
                            state.xt_menu_page = XtMenuPage::Pulser;
                        }
                        if keypad_btn(ui, "DISPLAY", "SETUP", Vec2::new(50.0, 28.0), Color32::from_rgb(232, 236, 240), Color32::BLACK) {
                            state.xt_menu_page = XtMenuPage::Display;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        let pk_col = if state.peak_memory { Color32::from_rgb(255, 115, 120) } else { Color32::from_rgb(235, 55, 65) };
                        if keypad_btn(ui, "PEAK", if state.peak_memory { "HOLD" } else { "MEM" }, Vec2::new(50.0, 28.0), pk_col, Color32::WHITE) {
                            state.peak_memory = !state.peak_memory;
                        }
                        if keypad_btn(ui, "RCVR", "RECT", Vec2::new(50.0, 28.0), Color32::from_rgb(245, 115, 35), Color32::WHITE) {
                            state.xt_menu_page = XtMenuPage::Rcvr;
                        }
                        if keypad_btn(ui, "MEAS", "MAIN", Vec2::new(50.0, 28.0), Color32::from_rgb(232, 236, 240), Color32::BLACK) {
                            state.xt_menu_page = XtMenuPage::Main;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if keypad_btn(ui, "RANGE", "DELAY", Vec2::new(50.0, 28.0), Color32::from_rgb(245, 225, 35), Color32::BLACK) {
                            if state.second_fn {
                                state.xt_active_param = XtActiveParam::Delay;
                                state.second_fn = false;
                            } else {
                                state.xt_active_param = XtActiveParam::Range;
                            }
                        }
                        if keypad_btn(ui, "ZERO", "DELETE", Vec2::new(50.0, 28.0), Color32::from_rgb(245, 225, 35), Color32::BLACK) {
                            if state.second_fn && !state.dac_points.is_empty() {
                                state.dac_points.pop();
                                state.second_fn = false;
                                state.status_notice = "Deleted last DAC point".into();
                            } else {
                                state.xt_active_param = XtActiveParam::Zero;
                            }
                        }
                        if keypad_btn(ui, "FLIP", "PROBE", Vec2::new(50.0, 28.0), Color32::from_rgb(60, 185, 240), Color32::BLACK) {
                            state.probe_dir_right = !state.probe_dir_right;
                            dirty = true;
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if keypad_btn(ui, "ANGLE", "VERIFY", Vec2::new(50.0, 28.0), Color32::from_rgb(245, 225, 35), Color32::BLACK) {
                            state.xt_active_param = XtActiveParam::Angle;
                        }
                        if keypad_btn(ui, "RECT", state.rectify_mode.short_label(), Vec2::new(50.0, 28.0), Color32::from_rgb(60, 185, 240), Color32::BLACK) {
                            state.rectify_mode = state.rectify_mode.next();
                            dirty = true;
                        }
                        if keypad_btn(ui, "ON/OFF", "RESET", Vec2::new(50.0, 28.0), Color32::from_rgb(20, 185, 75), Color32::WHITE) {
                            state.x_shift_mm = 0.0;
                            state.suppression_pct = 0.0;
                            state.freeze_ascan = false;
                            dirty = true;
                        }
                    });
                });
            });

            // Active parameter fine slider right below keypad
            ui.add_space(5.0);
            egui::Frame::new()
                .fill(Color32::from_rgb(20, 22, 26))
                .corner_radius(CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(state.xt_active_param.label())
                                .color(Color32::from_rgb(250, 215, 50))
                                .strong()
                                .size(10.0),
                        );
                        match state.xt_active_param {
                            XtActiveParam::Gain => {
                                dirty |= ui.add(egui::Slider::new(&mut state.gain_db, 0.0..=80.0).suffix(" dB")).changed();
                            }
                            XtActiveParam::Range => {
                                dirty |= ui.add(egui::Slider::new(&mut state.range_mm, 15.0..=300.0).suffix(" mm")).changed();
                            }
                            XtActiveParam::Delay => {
                                dirty |= ui.add(egui::Slider::new(&mut state.x_shift_mm, -20.0..=150.0).suffix(" mm")).changed();
                            }
                            XtActiveParam::Velocity => {
                                dirty |= ui.add(egui::Slider::new(&mut state.velocity_ms, 2000.0..=6500.0).suffix(" m/s")).changed();
                            }
                            XtActiveParam::Zero => {
                                dirty |= ui.add(egui::Slider::new(&mut state.zero_offset_us, 0.0..=20.0).suffix(" µs")).changed();
                            }
                            XtActiveParam::Angle => {
                                dirty |= ui.add(egui::Slider::new(&mut state.inst_angle_deg, 0.0..=78.0).step_by(0.1).suffix("°")).changed();
                                if (state.inst_angle_deg - state.probe_angle.true_physical_deg()).abs() <= 0.3 && !state.probe_angle.is_compression() {
                                    state.auto_cal.angle_beam_verified = true;
                                }
                            }
                            XtActiveParam::Gate1Start => {
                                dirty |= ui.add(egui::Slider::new(&mut state.amp_gate.start_mm, 1.0..=240.0).suffix(" mm")).changed();
                            }
                            XtActiveParam::Gate1Width => {
                                dirty |= ui.add(egui::Slider::new(&mut state.amp_gate.width_mm, 4.0..=140.0).suffix(" mm")).changed();
                            }
                            XtActiveParam::Gate1Level => {
                                dirty |= ui.add(egui::Slider::new(&mut state.amp_gate.level_pct, 5.0..=92.0).suffix("%")).changed();
                            }
                            XtActiveParam::Reject => {
                                dirty |= ui.add(egui::Slider::new(&mut state.suppression_pct, 0.0..=75.0).suffix("%")).changed();
                            }
                            XtActiveParam::CalRef1 => {
                                ui.add(egui::Slider::new(&mut state.auto_cal.ref1_mm, 5.0..=150.0).step_by(5.0).suffix(" mm"));
                            }
                            XtActiveParam::CalRef2 => {
                                ui.add(egui::Slider::new(&mut state.auto_cal.ref2_mm, 10.0..=250.0).step_by(5.0).suffix(" mm"));
                            }
                        }
                    });
                });
        });

    dirty
}

fn draw_xt_lcd_screen(
    ui: &mut egui::Ui,
    state: &SimState,
    sim_frame: &SimFrame,
    peak_trace: &[f32],
) {
    let lcd_w = 298.0_f32;
    let lcd_h = 236.0_f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(lcd_w, lcd_h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);

    // 1. TOP TELEMETRY BAR
    let hdr_h = 28.0_f32;
    let hdr = Rect::from_min_size(rect.min, Vec2::new(lcd_w, hdr_h));
    p.rect_filled(hdr, CornerRadius::ZERO, Color32::from_rgb(12, 16, 22));
    p.line_segment([hdr.left_bottom(), hdr.right_bottom()], Stroke::new(1.0_f32, Color32::from_rgb(90, 96, 110)));

    let g1_amp = sim_frame.amp_gate_peak_pct;
    let g1_sp = sim_frame.amp_gate_path_mm;
    let g1_d = sim_frame.amp_gate_depth_mm;

    p.text(Pos2::new(hdr.left() + 4.0, hdr.top() + 8.0), Align2::LEFT_CENTER, format!("1% {:5.1}", g1_amp), FontId::monospace(9.8), Color32::from_rgb(240, 235, 70));
    p.text(Pos2::new(hdr.left() + 66.0, hdr.top() + 8.0), Align2::LEFT_CENTER, format!("1↓ {:5.2}", g1_d), FontId::monospace(9.8), Color32::from_rgb(240, 235, 70));

    if state.xt_menu_page == XtMenuPage::Cal {
        let cal_txt = match (state.auto_cal.t1_captured_us, state.auto_cal.t2_captured_us) {
            (None, _) => format!("CAL S1={:.0}mm (F2 ZERO)", state.auto_cal.ref1_mm),
            (Some(_), None) => format!("S1 OK -> S2={:.0}mm (F3 VEL)", state.auto_cal.ref2_mm),
            (Some(_), Some(_)) => "2-PT CAL COMPLETE!".to_string(),
        };
        p.text(Pos2::new(hdr.left() + 4.0, hdr.bottom() - 7.0), Align2::LEFT_CENTER, cal_txt, FontId::monospace(9.0), Color32::from_rgb(100, 240, 255));
    } else if let Some(db_dac) = sim_frame.gate1_db_vs_dac {
        let dac_col = if db_dac >= 0.0 { Color32::from_rgb(255, 95, 95) } else { Color32::from_rgb(100, 235, 255) };
        p.text(Pos2::new(hdr.left() + 4.0, hdr.bottom() - 7.0), Align2::LEFT_CENTER, format!("DAC {:+5.1} dB", db_dac), FontId::monospace(9.5), dac_col);
    } else if state.dac_setup_mode {
        p.text(Pos2::new(hdr.left() + 4.0, hdr.bottom() - 7.0), Align2::LEFT_CENTER, format!("DAC SETUP ({} pts)", state.dac_points.len()), FontId::monospace(9.2), Color32::from_rgb(255, 195, 70));
    } else {
        p.text(Pos2::new(hdr.left() + 4.0, hdr.bottom() - 7.0), Align2::LEFT_CENTER, format!("1→ {:5.2}mm  t:{:4.1}µs", sim_frame.amp_gate_surf_mm, sim_frame.amp_gate_time_us), FontId::monospace(9.0), Color32::from_rgb(165, 215, 240));
    }

    p.text(Pos2::new(hdr.right() - 96.0, hdr.top() + 7.0), Align2::RIGHT_CENTER, "1SP", FontId::monospace(9.2), Color32::from_rgb(250, 225, 40));
    let sp_str = if g1_amp > 1.0 { format!("{:6.2}", g1_sp) } else { "---.--".to_string() };
    p.text(Pos2::new(hdr.right() - 21.0, hdr.center().y), Align2::RIGHT_CENTER, sp_str, FontId::monospace(16.5), Color32::from_rgb(60, 255, 70));
    p.text(Pos2::new(hdr.right() - 3.0, hdr.bottom() - 7.0), Align2::RIGHT_CENTER, "mm", FontId::proportional(8.5), Color32::from_rgb(245, 225, 60));

    // 2. MAIN A-SCAN GRATICULE AREA
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 20.0, hdr.bottom() + 4.0),
        Pos2::new(rect.right() - 18.0, rect.bottom() - 48.0),
    );
    p.rect_filled(plot, CornerRadius::ZERO, Color32::from_rgb(4, 6, 8));

    let grid_col = Color32::from_rgb(68, 76, 82);
    for gx in 0..=10 {
        let x = plot.left() + (gx as f32 / 10.0) * plot.width();
        p.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], Stroke::new(0.6_f32, grid_col));
        if gx > 0 && gx < 10 && gx % 2 == 0 {
            p.text(Pos2::new(x, plot.bottom() + 6.0), Align2::CENTER_CENTER, format!("{}", gx), FontId::monospace(8.2), Color32::from_rgb(180, 185, 190));
        }
    }
    for gy in 0..=5 {
        let y = plot.top() + (gy as f32 / 5.0) * plot.height();
        p.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(0.6_f32, grid_col));
        let pct = (5 - gy) * 20;
        p.text(Pos2::new(plot.left() - 3.0, y), Align2::RIGHT_CENTER, format!("{}", pct), FontId::monospace(7.8), Color32::from_rgb(175, 182, 190));
    }
    // 80% FSH Calibration reference line (subtle dashed hint during DAC setup!)
    if state.dac_setup_mode {
        let y80 = plot.top() + 0.2 * plot.height();
        p.line_segment([Pos2::new(plot.left(), y80), Pos2::new(plot.right(), y80)], Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(255, 225, 60, 120)));
    }
    p.rect_stroke(plot, CornerRadius::ZERO, Stroke::new(1.0_f32, Color32::from_rgb(190, 196, 204)), StrokeKind::Inside);

    // Right status gutter icons
    p.text(Pos2::new(plot.right() + 9.0, plot.top() + 12.0), Align2::CENTER_CENTER, "1", FontId::monospace(10.0), Color32::from_rgb(245, 225, 45));
    p.text(Pos2::new(plot.right() + 9.0, plot.top() + 26.0), Align2::CENTER_CENTER, "2", FontId::monospace(10.0), if state.transit_gate.enabled { Color32::from_rgb(245, 225, 45) } else { Color32::from_rgb(110, 115, 125) });
    p.text(Pos2::new(plot.right() + 9.0, plot.center().y + 10.0), Align2::CENTER_CENTER, state.rectify_mode.short_label(), FontId::monospace(10.5), Color32::from_rgb(250, 235, 50));

    // 3. REAL TIME-DOMAIN FILLED GREEN A-SCAN WAVEFORM
    let n = sim_frame.waveform.len().max(2);
    let mut wave_pts = Vec::with_capacity(n);
    for (i, &v) in sim_frame.waveform.iter().enumerate() {
        let fx = i as f32 / (n - 1) as f32;
        let x = plot.left() + fx * plot.width();
        let y = if sim_frame.is_rf {
            plot.center().y - (v / 105.0).clamp(-1.0, 1.0) * (plot.height() * 0.48)
        } else {
            plot.bottom() - (v / 105.0).clamp(0.0, 1.0) * plot.height()
        };
        wave_pts.push(Pos2::new(x, y));
        if !sim_frame.is_rf && v > 1.2 {
            p.line_segment([Pos2::new(x, plot.bottom()), Pos2::new(x, y)], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(35, 185, 35, 155)));
        }
    }
    p.add(Shape::line(wave_pts, Stroke::new(1.3_f32, Color32::from_rgb(80, 255, 70))));

    // Peak Memory Envelope
    if state.peak_memory && !sim_frame.is_rf {
        let pk_pts: Vec<Pos2> = peak_trace
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let fx = i as f32 / (peak_trace.len().max(2) - 1) as f32;
                Pos2::new(plot.left() + fx * plot.width(), plot.bottom() - (v / 105.0).clamp(0.0, 1.0) * plot.height())
            })
            .collect();
        p.add(Shape::line(pk_pts, Stroke::new(1.0_f32, Color32::from_rgb(200, 235, 255))));
    }

    // 4. DAC CURVES (ONLY DRAWN WHEN USER BUILT THEM & ENABLED DAC!)
    let delay = state.x_shift_mm;
    let rng = state.range_mm.max(10.0);
    if state.dac_enabled && !sim_frame.is_rf {
        if state.dac_points.len() >= 2 {
            let draw_dac_curve = |scale_mult: f32, col: Color32, width: f32| {
                let mut pts = Vec::new();
                for step in 0..=80 {
                    let s = delay + (step as f32 / 80.0) * rng;
                    if let Some(amp) = state.dac_level_at(s) {
                        let y = plot.bottom() - ((amp * scale_mult) / 105.0).clamp(0.0, 1.0) * plot.height();
                        pts.push(Pos2::new(plot.left() + (step as f32 / 80.0) * plot.width(), y));
                    }
                }
                if pts.len() >= 2 {
                    p.add(Shape::line(pts, Stroke::new(width, col)));
                }
            };
            draw_dac_curve(1.0, Color32::from_rgb(255, 235, 40), 1.6);
            if state.dac_show_6db {
                draw_dac_curve(0.5012, Color32::from_rgb(55, 215, 245), 1.0);
            }
            if state.dac_show_14db {
                draw_dac_curve(0.1995, Color32::from_rgb(225, 85, 235), 1.0);
            }
        }
        let gain_mult = 10.0_f32.powf((state.gain_db - state.ref_gain_db) / 20.0);
        for dp in &state.dac_points {
            let fx = (dp.sound_path_mm - delay) / rng;
            if (0.0..=1.0).contains(&fx) {
                let px = plot.left() + fx * plot.width();
                let py = plot.bottom() - ((dp.amp_pct * gain_mult) / 105.0).clamp(0.0, 1.0) * plot.height();
                p.circle_filled(Pos2::new(px, py), 3.2, Color32::from_rgb(255, 245, 80));
                p.circle_stroke(Pos2::new(px, py), 3.2, Stroke::new(1.0_f32, Color32::BLACK));
            }
        }
    }

    // 5. RED GATE 1 BAR & YELLOW GATE 2 BAR
    if !sim_frame.is_rf {
        let draw_gate = |g: Gate, col: Color32| {
            if !g.enabled { return; }
            let f0 = ((g.start_mm - delay) / rng).clamp(0.0, 1.0);
            let f1 = ((g.start_mm + g.width_mm - delay) / rng).clamp(0.0, 1.0);
            let gy = plot.bottom() - (g.level_pct / 105.0).clamp(0.0, 1.0) * plot.height();
            if f1 > f0 {
                let x_a = plot.left() + f0 * plot.width();
                let x_b = plot.left() + f1 * plot.width();
                p.line_segment([Pos2::new(x_a, gy), Pos2::new(x_b, gy)], Stroke::new(2.4_f32, col));
                p.line_segment([Pos2::new(x_a, gy - 4.0), Pos2::new(x_a, gy + 4.0)], Stroke::new(1.5_f32, col));
                p.line_segment([Pos2::new(x_b, gy - 4.0), Pos2::new(x_b, gy + 4.0)], Stroke::new(1.5_f32, col));
            }
        };
        draw_gate(state.amp_gate, Color32::from_rgb(245, 30, 30));
        draw_gate(state.transit_gate, Color32::from_rgb(245, 215, 35));
    }

    // 6. BOTTOM PARAMETER STRIP
    let bot_y = plot.bottom() + 12.0;
    p.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), bot_y), Pos2::new(rect.right(), rect.bottom() - 13.0)), CornerRadius::ZERO, Color32::from_rgb(20, 24, 30));
    p.text(
        Pos2::new(rect.left() + 4.0, bot_y + 6.0),
        Align2::LEFT_CENTER,
        format!("Dly:{:5.1}  Rng:{:5.1}  Gain:{:4.1}dB", state.x_shift_mm, state.range_mm, state.gain_db),
        FontId::monospace(8.4),
        Color32::from_rgb(240, 215, 70),
    );
    p.text(
        Pos2::new(rect.left() + 4.0, bot_y + 16.0),
        Align2::LEFT_CENTER,
        format!("Vel:{:4.0}m/s Zero:{:4.2}µs Ang:{:4.1}° {:.1}MHz", state.active_velocity_ms(), state.zero_offset_us, state.effective_angle_deg(), state.frequency_mhz),
        FontId::monospace(8.1),
        Color32::from_rgb(170, 220, 245),
    );

    // 7. ON-SCREEN SOFTKEY LABELS BAR
    let sk_y = rect.bottom() - 13.0;
    let labels = xt_softkey_labels(state);
    let cell_w = rect.width() / 5.0;
    for (i, lbl) in labels.iter().enumerate() {
        let cr = Rect::from_min_size(Pos2::new(rect.left() + i as f32 * cell_w, sk_y), Vec2::new(cell_w - 1.0, 13.0));
        p.rect_filled(cr, CornerRadius::ZERO, Color32::from_rgb(175, 182, 190));
        p.rect_stroke(cr, CornerRadius::ZERO, Stroke::new(0.8_f32, Color32::from_rgb(55, 60, 68)), StrokeKind::Inside);
        p.text(cr.center(), Align2::CENTER_CENTER, lbl, FontId::proportional(8.4), Color32::BLACK);
    }
}

fn xt_softkey_labels(state: &SimState) -> [String; 5] {
    match state.xt_menu_page {
        XtMenuPage::Main => [
            "CAL Z/V".into(),
            "DAC Set".into(),
            "Gate 1".into(),
            "Pulser".into(),
            "Rcvr".into(),
        ],
        XtMenuPage::Cal => [
            format!("S1:{:.0}", state.auto_cal.ref1_mm),
            if state.auto_cal.t1_captured_us.is_some() { "ZERO ✓".into() } else { "CAL ZRO".into() },
            format!("S2:{:.0}", state.auto_cal.ref2_mm),
            if state.auto_cal.t2_captured_us.is_some() { "VEL ✓".into() } else { "CAL VEL".into() },
            "ResetCal".into(),
        ],
        XtMenuPage::Dac => [
            if state.dac_setup_mode { "SETUP*".into() } else if state.dac_enabled { "DAC ON".into() } else { "DAC OFF".into() },
            "Add Pt".into(),
            "Del Pt".into(),
            "-6/-14".into(),
            "Done/Clr".into(),
        ],
        XtMenuPage::Gates => ["G1 Strt".into(), "G1 Wdth".into(), "G1 Lvl".into(), "G2 On/Of".into(), "Main".into()],
        XtMenuPage::Pulser => ["1.0MHz".into(), "2.25MHz".into(), "4.0MHz".into(), "5.0MHz".into(), format!("{}Ω", state.damping_ohm)],
        XtMenuPage::Rcvr => ["FullW".into(), "+Half".into(), "-Half".into(), "RF Mode".into(), "Rej 0%".into()],
        XtMenuPage::Display => ["Split".into(), "3D Only".into(), "2D Only".into(), "Beam".into(), "Main".into()],
    }
}

fn capture_cal_zero_step(state: &mut SimState, sim_frame: &SimFrame) {
    if sim_frame.amp_gate_peak_pct < 5.0 {
        state.status_notice = "CAL ZERO: Move Gate 1 over the S1 reference echo first!".into();
        return;
    }
    state.auto_cal.t1_captured_us = Some(sim_frame.amp_gate_time_us);
    state.auto_cal.t2_captured_us = None;
    state.xt_active_param = XtActiveParam::CalRef2;
    state.status_notice = format!(
        "CAL ZERO captured t1={:.2}µs for S1={:.1}mm — Now place Gate 1 over S2={:.1}mm echo and press F4 (CAL VEL)!",
        sim_frame.amp_gate_time_us, state.auto_cal.ref1_mm, state.auto_cal.ref2_mm
    );
}

fn capture_cal_vel_step(state: &mut SimState, sim_frame: &SimFrame) {
    if state.auto_cal.t1_captured_us.is_none() {
        state.status_notice = "Run F2 (CAL ZERO) on S1 reference echo first!".into();
        return;
    }
    if sim_frame.amp_gate_peak_pct < 5.0 {
        state.status_notice = "CAL VEL: Move Gate 1 over the S2 reference echo first!".into();
        return;
    }
    state.auto_cal.t2_captured_us = Some(sim_frame.amp_gate_time_us);
    state.solve_two_point_calibration();
}

fn handle_xt_softkey(state: &mut SimState, sim_frame: &SimFrame, idx: usize) {
    match state.xt_menu_page {
        XtMenuPage::Main => match idx {
            0 => { state.xt_menu_page = XtMenuPage::Cal; state.xt_active_param = XtActiveParam::CalRef1; }
            1 => { state.xt_menu_page = XtMenuPage::Dac; }
            2 => { state.xt_menu_page = XtMenuPage::Gates; state.xt_active_param = XtActiveParam::Gate1Start; }
            3 => { state.xt_menu_page = XtMenuPage::Pulser; }
            4 => { state.xt_menu_page = XtMenuPage::Rcvr; }
            _ => {}
        },
        XtMenuPage::Cal => match idx {
            0 => state.xt_active_param = XtActiveParam::CalRef1,
            1 => capture_cal_zero_step(state, sim_frame),
            2 => state.xt_active_param = XtActiveParam::CalRef2,
            3 => capture_cal_vel_step(state, sim_frame),
            4 => {
                state.auto_cal.t1_captured_us = None;
                state.auto_cal.t2_captured_us = None;
                state.zero_offset_us = 0.0;
                state.status_notice = "Calibration reset (Zero = 0.00 µs)".into();
            }
            _ => {}
        },
        XtMenuPage::Dac => match idx {
            0 => {
                if !state.dac_setup_mode {
                    state.dac_setup_mode = true;
                    state.dac_enabled = true;
                    state.status_notice = "DAC Setup Active: Peak 1/4T SDH to 80% FSH & press F2 (Add Pt)!".into();
                } else {
                    state.dac_setup_mode = false;
                    state.dac_enabled = !state.dac_enabled;
                }
            }
            1 => record_dac_point_from_gate1(state, sim_frame),
            2 => {
                if !state.dac_points.is_empty() {
                    state.dac_points.pop();
                    state.status_notice = format!("Deleted last DAC point ({} remaining)", state.dac_points.len());
                }
            }
            3 => {
                state.dac_show_6db = !state.dac_show_6db;
                state.dac_show_14db = state.dac_show_6db;
            }
            4 => {
                if state.dac_setup_mode && state.dac_points.len() >= 2 {
                    state.dac_setup_mode = false;
                    state.dac_enabled = true;
                    state.status_notice = format!("DAC Curve finished ({} points) — Ready to inspect welds!", state.dac_points.len());
                } else {
                    state.dac_points.clear();
                    state.dac_enabled = false;
                    state.dac_setup_mode = false;
                    state.status_notice = "DAC cleared (Plain UT mode)".into();
                }
            }
            _ => {}
        },
        XtMenuPage::Gates => match idx {
            0 => state.xt_active_param = XtActiveParam::Gate1Start,
            1 => state.xt_active_param = XtActiveParam::Gate1Width,
            2 => state.xt_active_param = XtActiveParam::Gate1Level,
            3 => state.transit_gate.enabled = !state.transit_gate.enabled,
            4 => state.xt_menu_page = XtMenuPage::Main,
            _ => {}
        },
        XtMenuPage::Pulser => match idx {
            0 => state.frequency_mhz = 1.0,
            1 => state.frequency_mhz = 2.25,
            2 => state.frequency_mhz = 4.0,
            3 => state.frequency_mhz = 5.0,
            4 => {
                state.damping_ohm = match state.damping_ohm {
                    50 => 150,
                    150 => 400,
                    _ => 50,
                };
            }
            _ => {}
        },
        XtMenuPage::Rcvr => match idx {
            0 => state.rectify_mode = RectifyMode::FullWave,
            1 => state.rectify_mode = RectifyMode::HalfPos,
            2 => state.rectify_mode = RectifyMode::HalfNeg,
            3 => state.rectify_mode = RectifyMode::Rf,
            4 => state.suppression_pct = 0.0,
            _ => {}
        },
        XtMenuPage::Display => match idx {
            0 => state.viewport_layout = ViewportLayout::Split3d2d,
            1 => state.viewport_layout = ViewportLayout::Full3d,
            2 => state.viewport_layout = ViewportLayout::Full2d,
            3 => state.show_beam = !state.show_beam,
            4 => state.xt_menu_page = XtMenuPage::Main,
            _ => {}
        },
    }
}

pub fn record_dac_point_from_gate1(state: &mut SimState, sim_frame: &SimFrame) {
    if sim_frame.amp_gate_peak_pct < 5.0 {
        state.status_notice = "DAC Add Pt: Position Gate 1 over an SDH echo peak first!".into();
        return;
    }
    let sp = sim_frame.amp_gate_path_mm;
    let amp = sim_frame.amp_gate_peak_pct;
    if state.dac_points.is_empty() {
        state.ref_gain_db = state.gain_db;
    }
    let norm_mult = 10.0_f32.powf((state.ref_gain_db - state.gain_db) / 20.0);
    let norm_amp = (amp * norm_mult).clamp(5.0, 100.0);
    state.dac_points.push(DacPoint {
        sound_path_mm: sp,
        amp_pct: norm_amp,
        ref_gain_db: state.ref_gain_db,
    });
    state
        .dac_points
        .sort_by(|a, b| a.sound_path_mm.partial_cmp(&b.sound_path_mm).unwrap_or(std::cmp::Ordering::Equal));
    state.dac_enabled = true;
    state.status_notice = format!(
        "DAC Pt #{} recorded: S={:.1} mm, {:.1}% FSH (Ref Gain {:.1} dB)",
        state.dac_points.len(),
        sp,
        norm_amp,
        state.ref_gain_db
    );
}

fn adjust_active_param(state: &mut SimState, dir: f32, coarse: bool) {
    let m = if coarse { 5.0 } else { 1.0 } * dir;
    match state.xt_active_param {
        XtActiveParam::Gain => state.gain_db = (state.gain_db + 0.5 * m).clamp(0.0, 80.0),
        XtActiveParam::Range => state.range_mm = (state.range_mm + 2.5 * m).clamp(15.0, 300.0),
        XtActiveParam::Delay => state.x_shift_mm = (state.x_shift_mm + 1.0 * m).clamp(-20.0, 150.0),
        XtActiveParam::Velocity => state.velocity_ms = (state.velocity_ms + 10.0 * m).clamp(2000.0, 6500.0),
        XtActiveParam::Zero => state.zero_offset_us = (state.zero_offset_us + 0.1 * m).clamp(0.0, 20.0),
        XtActiveParam::Angle => state.inst_angle_deg = (state.inst_angle_deg + 0.1 * m).clamp(0.0, 78.0),
        XtActiveParam::Gate1Start => state.amp_gate.start_mm = (state.amp_gate.start_mm + 1.0 * m).clamp(1.0, 240.0),
        XtActiveParam::Gate1Width => state.amp_gate.width_mm = (state.amp_gate.width_mm + 1.0 * m).clamp(4.0, 140.0),
        XtActiveParam::Gate1Level => state.amp_gate.level_pct = (state.amp_gate.level_pct + 2.0 * m).clamp(5.0, 92.0),
        XtActiveParam::Reject => state.suppression_pct = (state.suppression_pct + 2.0 * m).clamp(0.0, 75.0),
        XtActiveParam::CalRef1 => state.auto_cal.ref1_mm = (state.auto_cal.ref1_mm + 5.0 * dir).clamp(5.0, 150.0),
        XtActiveParam::CalRef2 => state.auto_cal.ref2_mm = (state.auto_cal.ref2_mm + 5.0 * dir).clamp(10.0, 250.0),
    }
}

fn keypad_btn(
    ui: &mut egui::Ui,
    top_text: &str,
    sub_text: &str,
    size: Vec2,
    fill: Color32,
    fg: Color32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    let bg = if resp.is_pointer_button_down_on() {
        Color32::from_rgb((fill.r() as i32 - 30).max(0) as u8, (fill.g() as i32 - 30).max(0) as u8, (fill.b() as i32 - 30).max(0) as u8)
    } else if resp.hovered() {
        Color32::from_rgb((fill.r() as i32 + 18).min(255) as u8, (fill.g() as i32 + 18).min(255) as u8, (fill.b() as i32 + 18).min(255) as u8)
    } else {
        fill
    };
    p.rect(rect, CornerRadius::same(4), bg, Stroke::new(1.0_f32, Color32::from_rgb(12, 14, 18)), StrokeKind::Inside);
    if sub_text.is_empty() {
        p.text(rect.center(), Align2::CENTER_CENTER, top_text, FontId::proportional(10.0), fg);
    } else {
        p.text(Pos2::new(rect.center().x, rect.top() + 9.0), Align2::CENTER_CENTER, top_text, FontId::proportional(9.4), fg);
        p.text(Pos2::new(rect.center().x, rect.bottom() - 7.0), Align2::CENTER_CENTER, sub_text, FontId::proportional(7.3), fg);
    }
    resp.clicked()
}
