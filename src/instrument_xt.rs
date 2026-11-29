// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

use crate::model::*;
use crate::physics::*;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2,
};

/// Draws the authentic Olympus / Panametrics-NDT EPOCH XT Ultrasonic Flaw Detector
/// matching the physical bezel, VGA dotted LCD, 4-row parameter grid, and diamond keypad.
pub fn draw_digital_xt_pro(
    ui: &mut egui::Ui,
    state: &mut SimState,
    sim_frame: &SimFrame,
    peak_trace: &mut [f32],
) -> bool {
    let mut dirty = false;

    egui::Frame::new()
        .fill(Color32::from_rgb(24, 26, 30))
        .stroke(Stroke::new(2.0_f32, Color32::from_rgb(52, 56, 66)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            let panel_w = 374.0_f32;
            ui.set_width(panel_w);

            // === 1. TOP LEMO/BNC CONNECTORS & PANAMETRICS-NDT EPOCH XT NAMEPLATE ===
            let (top_rect, _) = ui.allocate_exact_size(Vec2::new(panel_w, 28.0), Sense::hover());
            let tp = ui.painter();
            for dx in [-42.0_f32, 42.0] {
                let bnc = Rect::from_center_size(
                    Pos2::new(top_rect.center().x + dx, top_rect.top() + 3.5),
                    Vec2::new(18.0, 7.0),
                );
                tp.rect(
                    bnc,
                    CornerRadius::same(2),
                    Color32::from_rgb(192, 198, 208),
                    Stroke::new(1.0_f32, Color32::from_rgb(76, 82, 92)),
                    StrokeKind::Inside,
                );
            }
            let badge = Rect::from_min_max(
                Pos2::new(top_rect.left() + 4.0, top_rect.top() + 7.0),
                Pos2::new(top_rect.right() - 4.0, top_rect.bottom()),
            );
            tp.rect(
                badge,
                CornerRadius::same(4),
                Color32::from_rgb(15, 17, 20),
                Stroke::new(1.0_f32, Color32::from_rgb(46, 50, 58)),
                StrokeKind::Inside,
            );
            tp.text(
                Pos2::new(badge.left() + 9.0, badge.center().y),
                Align2::LEFT_CENTER,
                "PANAMETRICS-NDT™",
                FontId::proportional(10.0),
                Color32::from_rgb(215, 224, 235),
            );
            tp.text(
                Pos2::new(badge.right() - 9.0, badge.center().y),
                Align2::RIGHT_CENTER,
                "EPOCH XT",
                FontId::proportional(13.0),
                Color32::from_rgb(250, 220, 38),
            );

            ui.add_space(5.0);

            // === 2. SUNLIGHT-READABLE VGA COLOR LCD DISPLAY ===
            egui::Frame::new()
                .fill(Color32::BLACK)
                .stroke(Stroke::new(2.5_f32, Color32::from_rgb(44, 48, 56)))
                .corner_radius(CornerRadius::same(5))
                .inner_margin(egui::Margin::same(3))
                .show(ui, |ui| {
                    dirty |= draw_xt_lcd_screen(ui, state, sim_frame, peak_trace);
                });

            ui.add_space(6.0);

            // === 3. F1 .. F5 TACTILE SOFTKEYS ROW ===
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.5, 0.0);
                for i in 0..5 {
                    let lbl = format!("F{}", i + 1);
                    if xt_key(
                        ui,
                        None,
                        &lbl,
                        "",
                        Vec2::new(70.4, 24.0),
                        Color32::from_rgb(228, 232, 238),
                        Color32::from_rgb(18, 20, 24),
                        false,
                    ) {
                        handle_xt_softkey(state, sim_frame, i);
                        dirty = true;
                    }
                }
            });

            ui.add_space(7.0);

            // === 4. AUTHENTIC EPOCH XT SPLIT KEYPAD (LEFT DIAMOND + CAL | RIGHT 3x4 MATRIX) ===
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                let blue_k = Color32::from_rgb(66, 178, 232);
                let mag_k = Color32::from_rgb(208, 48, 152);
                let grn_k = Color32::from_rgb(28, 198, 88);
                let yel_k = Color32::from_rgb(245, 222, 36);
                let red_k = Color32::from_rgb(232, 54, 62);
                let org_k = Color32::from_rgb(242, 122, 34);
                let gry_k = Color32::from_rgb(224, 228, 235);
                let pwr_k = Color32::from_rgb(28, 188, 78);

                // --- LEFT CLUSTER: 3x3 DIAMOND NAV + 2x2 CAL CLUSTER ---
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    let kw = 52.0_f32;
                    let kh = 29.0_f32;

                    // Nav Row 1: [GAIN (REF GAIN)]  [▲]  [MEAS/RESET]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            Some("REF GAIN"),
                            "GAIN",
                            &format!("±{:.1}", state.gain_step_db),
                            Vec2::new(kw, kh),
                            blue_k,
                            Color32::BLACK,
                            state.xt_active_param == XtActiveParam::Gain,
                        ) {
                            if state.second_fn {
                                state.ref_gain_db = state.gain_db;
                                state.second_fn = false;
                                state.status_notice =
                                    format!("REF GAIN locked at {:.1} dB", state.ref_gain_db);
                            } else if state.xt_active_param == XtActiveParam::Gain {
                                // Cycling GAIN key steps dB increment just like real EPOCH XT!
                                state.gain_step_db =
                                    match (state.gain_step_db * 10.0).round() as i32 {
                                        1 => 0.5,
                                        5 => 1.0,
                                        10 => 2.0,
                                        20 => 6.0,
                                        _ => 0.1,
                                    };
                                state.status_notice =
                                    format!("Gain increment set to ±{:.1} dB", state.gain_step_db);
                            } else {
                                state.xt_active_param = XtActiveParam::Gain;
                            }
                        }
                        if xt_key(
                            ui,
                            None,
                            "@UP",
                            "COARSE",
                            Vec2::new(kw, kh),
                            grn_k,
                            Color32::BLACK,
                            false,
                        ) {
                            adjust_active_param(state, 1.0, true);
                            dirty = true;
                        }
                        if xt_key(
                            ui,
                            None,
                            "MEAS",
                            "RESET",
                            Vec2::new(kw, kh),
                            mag_k,
                            Color32::WHITE,
                            false,
                        ) {
                            peak_trace.fill(0.0);
                            state.xt_menu_page = XtMenuPage::Main;
                            state.second_fn = false;
                            state.status_notice = "Peak envelopes & alarms reset".into();
                        }
                    });

                    // Nav Row 2: [◄]  [ENTER]  [►]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            None,
                            "@LT",
                            "FINE -",
                            Vec2::new(kw, kh),
                            grn_k,
                            Color32::BLACK,
                            false,
                        ) {
                            adjust_active_param(state, -1.0, false);
                            dirty = true;
                        }
                        if xt_key(
                            ui,
                            None,
                            "ENTER",
                            if state.xt_menu_page == XtMenuPage::Cal {
                                "CAP"
                            } else if state.dac_setup_mode {
                                "ADD PT"
                            } else {
                                "STEP"
                            },
                            Vec2::new(kw, kh),
                            mag_k,
                            Color32::WHITE,
                            false,
                        ) {
                            if state.xt_menu_page == XtMenuPage::Cal {
                                if state.auto_cal.t1_captured_us.is_none() {
                                    capture_cal_zero_step(state, sim_frame);
                                } else {
                                    capture_cal_vel_step(state, sim_frame);
                                }
                            } else if state.dac_setup_mode
                                || state.xt_menu_page == XtMenuPage::MeasSetup
                            {
                                record_dac_point_from_gate1(state, sim_frame);
                            } else {
                                cycle_active_param_in_menu(state);
                            }
                            dirty = true;
                        }
                        if xt_key(
                            ui,
                            None,
                            "@RT",
                            "FINE +",
                            Vec2::new(kw, kh),
                            grn_k,
                            Color32::BLACK,
                            false,
                        ) {
                            adjust_active_param(state, 1.0, false);
                            dirty = true;
                        }
                    });

                    // Nav Row 3: [FREEZE]  [▼]  [SAVE]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            None,
                            "FREEZE",
                            if state.freeze_ascan { "HELD" } else { "" },
                            Vec2::new(kw, kh),
                            if state.freeze_ascan {
                                Color32::from_rgb(155, 238, 255)
                            } else {
                                blue_k
                            },
                            Color32::BLACK,
                            state.freeze_ascan,
                        ) {
                            state.freeze_ascan = !state.freeze_ascan;
                        }
                        if xt_key(
                            ui,
                            None,
                            "@DN",
                            "COARSE",
                            Vec2::new(kw, kh),
                            grn_k,
                            Color32::BLACK,
                            false,
                        ) {
                            adjust_active_param(state, -1.0, true);
                            dirty = true;
                        }
                        if xt_key(
                            ui,
                            None,
                            "SAVE",
                            "CURVE",
                            Vec2::new(kw, kh),
                            mag_k,
                            Color32::WHITE,
                            false,
                        ) {
                            state.dac_setup_mode = false;
                            if state.dac_points.len() >= 2 {
                                state.dac_enabled = true;
                                state.status_notice = format!(
                                    "DAC Saved ({} pts, Ref {:.1} dB)",
                                    state.dac_points.len(),
                                    state.ref_gain_db
                                );
                            } else {
                                state.status_notice = "Session parameters latched.".into();
                            }
                        }
                    });

                    ui.add_space(3.0);

                    // Cal Row 4 & 5 (2-column wide yellow keys matching real EPOCH XT bottom-left!)
                    let cw = 80.0_f32;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            Some("AUTO CAL"),
                            "CAL",
                            "ZERO/VEL",
                            Vec2::new(cw, kh),
                            yel_k,
                            Color32::BLACK,
                            state.xt_menu_page == XtMenuPage::Cal,
                        ) {
                            state.xt_menu_page = XtMenuPage::Cal;
                            state.xt_active_param = XtActiveParam::CalRef1;
                        }
                        if xt_key(
                            ui,
                            Some("REJECT"),
                            "VEL",
                            "INSERT",
                            Vec2::new(cw, kh),
                            yel_k,
                            Color32::BLACK,
                            matches!(
                                state.xt_active_param,
                                XtActiveParam::Velocity | XtActiveParam::Reject
                            ),
                        ) {
                            if state.second_fn {
                                state.xt_active_param = XtActiveParam::Reject;
                                state.second_fn = false;
                            } else {
                                state.xt_active_param = XtActiveParam::Velocity;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            Some("SHIFT"),
                            "2ND F",
                            if state.second_fn { "* ON" } else { "" },
                            Vec2::new(cw, kh),
                            if state.second_fn {
                                Color32::from_rgb(255, 195, 60)
                            } else {
                                gry_k
                            },
                            Color32::BLACK,
                            state.second_fn,
                        ) {
                            state.second_fn = !state.second_fn;
                        }
                        if xt_key(
                            ui,
                            Some("ZOOM"),
                            "ZERO",
                            "DELETE",
                            Vec2::new(cw, kh),
                            yel_k,
                            Color32::BLACK,
                            state.xt_active_param == XtActiveParam::Zero || state.zoom_gate1,
                        ) {
                            if state.second_fn {
                                state.zoom_gate1 = !state.zoom_gate1;
                                state.second_fn = false;
                                state.status_notice = if state.zoom_gate1 {
                                    "ZOOM Active: Graticule expanded to Gate 1 span".into()
                                } else {
                                    "ZOOM Off: Full Range restored".into()
                                };
                                dirty = true;
                            } else {
                                state.xt_active_param = XtActiveParam::Zero;
                            }
                        }
                    });
                });

                // --- RIGHT CLUSTER: 3x4 COLOR-CODED EPOCH XT MATRIX ---
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    let mw = 64.0_f32;
                    let mh = 35.5_f32;

                    // Matrix Row 1: [GATES (ALARMS)]  [PULSER]  [DISPLAY SETUP]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            Some("ALARMS"),
                            "GATES",
                            "1 / 2",
                            Vec2::new(mw, mh),
                            red_k,
                            Color32::WHITE,
                            state.xt_menu_page == XtMenuPage::Gates,
                        ) {
                            state.xt_menu_page = XtMenuPage::Gates;
                            state.xt_active_param = XtActiveParam::Gate1Start;
                        }
                        if xt_key(
                            ui,
                            None,
                            "PULSER",
                            "2 ABC",
                            Vec2::new(mw, mh),
                            org_k,
                            Color32::WHITE,
                            state.xt_menu_page == XtMenuPage::Pulser,
                        ) {
                            state.xt_menu_page = XtMenuPage::Pulser;
                            state.xt_active_param = XtActiveParam::Energy;
                        }
                        if xt_key(
                            ui,
                            Some("FULL/SPLIT"),
                            "DISPLAY",
                            "SETUP 3",
                            Vec2::new(mw, mh),
                            gry_k,
                            Color32::BLACK,
                            state.xt_menu_page == XtMenuPage::DisplaySetup,
                        ) {
                            if state.second_fn {
                                state.viewport_layout = match state.viewport_layout {
                                    ViewportLayout::Split3d2d => ViewportLayout::Full3d,
                                    ViewportLayout::Full3d => ViewportLayout::Full2d,
                                    ViewportLayout::Full2d => ViewportLayout::Split3d2d,
                                };
                                state.second_fn = false;
                            } else {
                                state.xt_menu_page = XtMenuPage::DisplaySetup;
                            }
                        }
                    });

                    // Matrix Row 2: [PEAK MEM]  [RCVR]  [MEAS SETUP (DAC/TCG/E-E)]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            Some("PEAK HOLD"),
                            "PEAK MEM",
                            "4 GHI",
                            Vec2::new(mw, mh),
                            if state.peak_memory {
                                Color32::from_rgb(255, 110, 118)
                            } else {
                                red_k
                            },
                            Color32::WHITE,
                            state.peak_memory,
                        ) {
                            state.peak_memory = !state.peak_memory;
                            if !state.peak_memory {
                                peak_trace.fill(0.0);
                            }
                        }
                        if xt_key(
                            ui,
                            None,
                            "RCVR",
                            "5 JKL",
                            Vec2::new(mw, mh),
                            org_k,
                            Color32::WHITE,
                            state.xt_menu_page == XtMenuPage::Rcvr,
                        ) {
                            state.xt_menu_page = XtMenuPage::Rcvr;
                            state.xt_active_param = XtActiveParam::Filter;
                        }
                        if xt_key(
                            ui,
                            Some("DAC / E-E"),
                            "MEAS",
                            "SETUP 6",
                            Vec2::new(mw, mh),
                            gry_k,
                            Color32::BLACK,
                            state.xt_menu_page == XtMenuPage::MeasSetup,
                        ) {
                            state.xt_menu_page = XtMenuPage::MeasSetup;
                        }
                    });

                    // Matrix Row 3: [RANGE (DELAY)]  [ID (FLIP)]  [INSTR SETUP]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            Some("DELAY"),
                            "RANGE",
                            "7 PQRS",
                            Vec2::new(mw, mh),
                            yel_k,
                            Color32::BLACK,
                            matches!(
                                state.xt_active_param,
                                XtActiveParam::Range | XtActiveParam::Delay
                            ),
                        ) {
                            if state.second_fn {
                                state.xt_active_param = XtActiveParam::Delay;
                                state.second_fn = false;
                            } else {
                                state.xt_active_param = XtActiveParam::Range;
                            }
                        }
                        if xt_key(
                            ui,
                            Some("FLIP DIR"),
                            "ID",
                            "8 TUV",
                            Vec2::new(mw, mh),
                            blue_k,
                            Color32::BLACK,
                            false,
                        ) {
                            state.probe_dir_right = !state.probe_dir_right;
                            if state.cal_block == CalBlock::V2 {
                                state.auto_cal.ref1_mm =
                                    if state.probe_dir_right { 50.0 } else { 25.0 };
                                state.auto_cal.ref2_mm =
                                    if state.probe_dir_right { 125.0 } else { 100.0 };
                            }
                            dirty = true;
                        }
                        if xt_key(
                            ui,
                            Some("UNITS/PRF"),
                            "INSTR",
                            "SETUP 9",
                            Vec2::new(mw, mh),
                            gry_k,
                            Color32::BLACK,
                            state.xt_menu_page == XtMenuPage::InstrSetup,
                        ) {
                            state.xt_menu_page = XtMenuPage::InstrSetup;
                            state.xt_active_param = XtActiveParam::Prf;
                        }
                    });

                    // Matrix Row 4: [ANGLE (THICK)]  [ALPHA (COUP)]  [ON/OFF]
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                        if xt_key(
                            ui,
                            Some("THICK"),
                            "ANGLE",
                            "•",
                            Vec2::new(mw, mh),
                            yel_k,
                            Color32::BLACK,
                            matches!(
                                state.xt_active_param,
                                XtActiveParam::Angle | XtActiveParam::Thickness
                            ),
                        ) {
                            if state.second_fn {
                                state.xt_active_param = XtActiveParam::Thickness;
                                state.second_fn = false;
                            } else {
                                state.xt_active_param = XtActiveParam::Angle;
                            }
                        }
                        if xt_key(
                            ui,
                            Some("COUPLANT"),
                            "ALPHA",
                            "0 */-+",
                            Vec2::new(mw, mh),
                            blue_k,
                            Color32::BLACK,
                            state.couplant == CouplantType::NoneAir,
                        ) {
                            // Quick couplant toggle right from keypad (Dry <-> Ultragel <-> Glycerin)
                            state.couplant = match state.couplant {
                                CouplantType::Ultragel => CouplantType::Glycerin,
                                CouplantType::Glycerin => CouplantType::Water,
                                CouplantType::Water => CouplantType::NoneAir,
                                _ => CouplantType::Ultragel,
                            };
                            state.status_notice =
                                format!("Couplant switched to: {}", state.couplant.label());
                            dirty = true;
                        }
                        if xt_key(
                            ui,
                            None,
                            "ON",
                            "/ OFF",
                            Vec2::new(mw, mh),
                            pwr_k,
                            Color32::WHITE,
                            false,
                        ) {
                            state.powered_on = !state.powered_on;
                            dirty = true;
                        }
                    });
                });
            });

            // Bottom OLYMPUS emblem + Quick Rotary Thumbwheel Slider
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("OLYMPUS")
                        .color(Color32::from_rgb(225, 232, 242))
                        .strong()
                        .size(11.0),
                );
                ui.label(
                    egui::RichText::new("• UTX @dead14")
                        .color(Color32::from_rgb(118, 138, 162))
                        .size(9.2),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(state.xt_active_param.label())
                        .color(Color32::from_rgb(105, 195, 255))
                        .strong()
                        .size(10.5),
                );
                dirty |= draw_active_param_thumbwheel(ui, state);
            });
        });

    dirty
}

fn draw_active_param_thumbwheel(ui: &mut egui::Ui, state: &mut SimState) -> bool {
    match state.xt_active_param {
        XtActiveParam::Gain => ui
            .add(
                egui::Slider::new(&mut state.gain_db, 0.0..=110.0)
                    .step_by(0.1)
                    .suffix(" dB"),
            )
            .changed(),
        XtActiveParam::Range => ui
            .add(egui::Slider::new(&mut state.range_mm, 10.0..=500.0).suffix(" mm"))
            .changed(),
        XtActiveParam::Delay => ui
            .add(egui::Slider::new(&mut state.x_shift_mm, -15.0..=200.0).suffix(" mm"))
            .changed(),
        XtActiveParam::Velocity => ui
            .add(egui::Slider::new(&mut state.velocity_ms, 1500.0..=7000.0).suffix(" m/s"))
            .changed(),
        XtActiveParam::Zero => ui
            .add(
                egui::Slider::new(&mut state.zero_offset_us, 0.0..=25.0)
                    .step_by(0.01)
                    .suffix(" µs"),
            )
            .changed(),
        XtActiveParam::Angle => {
            let ch = ui
                .add(
                    egui::Slider::new(&mut state.inst_angle_deg, 0.0..=85.0)
                        .step_by(0.1)
                        .suffix("°"),
                )
                .changed();
            if (state.inst_angle_deg - state.true_beam_angle_deg()).abs() <= 0.4
                && !state.is_compression_probe()
            {
                state.auto_cal.angle_beam_verified = true;
            }
            ch
        }
        XtActiveParam::Thickness => ui
            .add(egui::Slider::new(&mut state.inst_thickness_mm, 2.0..=80.0).suffix(" mm"))
            .changed(),
        XtActiveParam::Reject => ui
            .add(egui::Slider::new(&mut state.suppression_pct, 0.0..=80.0).suffix("%"))
            .changed(),
        XtActiveParam::Prf => {
            let mut p = state.prf_hz as f32;
            let ch = ui
                .add(egui::Slider::new(&mut p, 10.0..=1000.0).suffix(" Hz"))
                .changed();
            state.prf_hz = p as u16;
            ch
        }
        XtActiveParam::Energy => ui
            .add(
                egui::Slider::new(&mut state.pulser_voltage_v, 50.0..=475.0)
                    .step_by(25.0)
                    .suffix(" V"),
            )
            .changed(),
        XtActiveParam::Frequency => ui
            .add(
                egui::Slider::new(&mut state.frequency_mhz, 0.5..=15.0)
                    .step_by(0.25)
                    .suffix(" MHz"),
            )
            .changed(),
        XtActiveParam::Gate1Start => ui
            .add(egui::Slider::new(&mut state.amp_gate.start_mm, 0.5..=400.0).suffix(" mm"))
            .changed(),
        XtActiveParam::Gate1Width => ui
            .add(egui::Slider::new(&mut state.amp_gate.width_mm, 2.0..=200.0).suffix(" mm"))
            .changed(),
        XtActiveParam::Gate1Level => ui
            .add(egui::Slider::new(&mut state.amp_gate.level_pct, 4.0..=95.0).suffix("%"))
            .changed(),
        XtActiveParam::Gate2Start => ui
            .add(egui::Slider::new(&mut state.transit_gate.start_mm, 1.0..=450.0).suffix(" mm"))
            .changed(),
        XtActiveParam::Gate2Width => ui
            .add(egui::Slider::new(&mut state.transit_gate.width_mm, 2.0..=200.0).suffix(" mm"))
            .changed(),
        XtActiveParam::Gate2Level => ui
            .add(egui::Slider::new(&mut state.transit_gate.level_pct, 4.0..=95.0).suffix("%"))
            .changed(),
        XtActiveParam::CalRef1 => ui
            .add(
                egui::Slider::new(&mut state.auto_cal.ref1_mm, 2.0..=200.0)
                    .step_by(1.0)
                    .suffix(" mm"),
            )
            .changed(),
        XtActiveParam::CalRef2 => ui
            .add(
                egui::Slider::new(&mut state.auto_cal.ref2_mm, 5.0..=300.0)
                    .step_by(1.0)
                    .suffix(" mm"),
            )
            .changed(),
        _ => false,
    }
}

fn draw_xt_lcd_screen(
    ui: &mut egui::Ui,
    state: &mut SimState,
    sim_frame: &SimFrame,
    peak_trace: &[f32],
) -> bool {
    let mut dirty = false;
    let lcd_w = 364.0_f32;
    let lcd_h = 286.0_f32;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(lcd_w, lcd_h), Sense::click_and_drag());
    let p = ui.painter();

    if !state.powered_on {
        p.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(8, 10, 12));
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "EPOCH XT — POWERED OFF\nPress [ON/OFF] to boot instrument",
            FontId::monospace(11.0),
            Color32::from_rgb(95, 105, 118),
        );
        return false;
    }

    // Scroll wheel over LCD adjusts active parameter smoothly like the EPOCH XT thumbwheel!
    if resp.hovered() {
        let sc = ui.input(|i| i.raw_scroll_delta.y);
        if sc.abs() > 0.5 {
            adjust_active_param(state, sc.signum(), false);
            dirty = true;
        }
    }

    p.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);

    // === 1. TOP TELEMETRY READOUT BAR (exact EPOCH XT layout!) ===
    let hdr_h = 33.0_f32;
    let hdr = Rect::from_min_size(rect.min, Vec2::new(lcd_w, hdr_h));
    p.rect_filled(hdr, CornerRadius::ZERO, Color32::from_rgb(6, 10, 16));

    let g1_amp = sim_frame.amp_gate_peak_pct;
    let g1_sp = sim_frame.amp_gate_path_mm;
    let g1_d = sim_frame.amp_gate_depth_mm;
    let g1_s = sim_frame.amp_gate_surf_mm;

    // 1% Box (turns RED when >= 100% saturation just like Image #3 `1% 110.00`!)
    let amp_col = if g1_amp >= 100.0 {
        Color32::from_rgb(255, 65, 65)
    } else {
        Color32::from_rgb(245, 232, 55)
    };
    p.text(
        Pos2::new(hdr.left() + 5.0, hdr.top() + 9.0),
        Align2::LEFT_CENTER,
        format!("1% {:6.2}", g1_amp),
        FontId::monospace(10.5),
        amp_col,
    );
    p.text(
        Pos2::new(hdr.left() + 88.0, hdr.top() + 9.0),
        Align2::LEFT_CENTER,
        format!(
            "1d {}",
            if g1_amp > 1.0 {
                state.format_len(g1_d)
            } else {
                "---".into()
            }
        ),
        FontId::monospace(10.5),
        Color32::from_rgb(75, 248, 95),
    );

    // Second line of top-left telemetry: CAL prompt OR DAC dB/% OR Surface distance + TOF
    let sub_line = if state.xt_menu_page == XtMenuPage::Cal {
        match (state.auto_cal.t1_captured_us, state.auto_cal.t2_captured_us) {
            (None, _) => format!("CAL ZERO: S1={:.1}mm -> [F2/ENTER]", state.auto_cal.ref1_mm),
            (Some(_), None) => {
                format!("CAL VEL:  S2={:.1}mm -> [F4/ENTER]", state.auto_cal.ref2_mm)
            }
            (Some(_), Some(_)) => "2-PT CALIBRATION LOCKED ✓".to_string(),
        }
    } else if let (Some(db_dac), Some(pct_dac)) =
        (sim_frame.gate1_db_vs_dac, sim_frame.gate1_pct_dac)
    {
        format!("DAC {:+5.1}dB ({:4.0}%DAC)", db_dac, pct_dac)
    } else if state.couplant == CouplantType::NoneAir {
        "NO COUPLANT — DRY AIR GAP!".to_string()
    } else if !state.is_compression_probe() {
        let leg_idx = ((g1_sp * state.effective_angle_deg().to_radians().cos())
            / state.inst_thickness_mm.max(1.0))
        .floor() as i32
            + 1;
        format!(
            "1→ {} {}  L{}  t:{:.2}µs",
            state.format_len(g1_s),
            state.unit_str(),
            leg_idx.clamp(1, 9),
            sim_frame.amp_gate_time_us
        )
    } else {
        format!(
            "TOF: {:5.2} µs   N:{:.1}mm",
            sim_frame.amp_gate_time_us,
            state.near_field_mm()
        )
    };
    let sub_col = if state.couplant == CouplantType::NoneAir {
        Color32::from_rgb(255, 80, 80)
    } else if state.xt_menu_page == XtMenuPage::Cal {
        Color32::from_rgb(95, 235, 255)
    } else {
        Color32::from_rgb(175, 215, 240)
    };
    p.text(
        Pos2::new(hdr.left() + 5.0, hdr.bottom() - 7.5),
        Align2::LEFT_CENTER,
        sub_line,
        FontId::monospace(9.3),
        sub_col,
    );

    // Top-right HUGE bright-green primary digital measurement (`1TH`, `E-E`, or `1SP`)!
    let (pri_tag, pri_val_opt) = if state.echo_to_echo {
        ("E-E", sim_frame.echo_to_echo_mm)
    } else if state.is_compression_probe() {
        ("1TH", if g1_amp > 1.0 { Some(g1_sp) } else { None })
    } else {
        ("1SP", if g1_amp > 1.0 { Some(g1_sp) } else { None })
    };
    p.text(
        Pos2::new(hdr.right() - 122.0, hdr.top() + 8.5),
        Align2::RIGHT_CENTER,
        pri_tag,
        FontId::monospace(10.5),
        Color32::from_rgb(80, 255, 95),
    );
    let pri_txt = match pri_val_opt {
        Some(v) => state.format_len(v),
        None => "---.--".to_string(),
    };
    p.text(
        Pos2::new(hdr.right() - 25.0, hdr.center().y + 1.0),
        Align2::RIGHT_CENTER,
        pri_txt,
        FontId::monospace(19.5),
        Color32::from_rgb(55, 255, 72),
    );
    // Battery icon + unit on far right
    let bat = Rect::from_min_size(
        Pos2::new(hdr.right() - 21.0, hdr.top() + 4.0),
        Vec2::new(15.0, 7.5),
    );
    p.rect_stroke(
        bat,
        CornerRadius::same(1),
        Stroke::new(1.0_f32, Color32::from_rgb(120, 235, 110)),
        StrokeKind::Inside,
    );
    p.rect_filled(
        bat.shrink(1.8),
        CornerRadius::ZERO,
        Color32::from_rgb(80, 235, 95),
    );
    p.text(
        Pos2::new(hdr.right() - 12.0, hdr.bottom() - 8.0),
        Align2::CENTER_CENTER,
        state.unit_str(),
        FontId::monospace(9.5),
        Color32::from_rgb(245, 228, 60),
    );

    // === 2. A-SCAN GRATICULE WITH AUTHENTIC EPOCH XT DOTTED DIVISIONS ===
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + 22.0, hdr.bottom() + 2.0),
        Pos2::new(rect.right() - 22.0, rect.bottom() - 78.0),
    );
    p.rect_filled(plot, CornerRadius::ZERO, Color32::from_rgb(2, 5, 8));

    // Dotted 10x5 graticule (5 sub-dots per division, just like Image #3 & Image #5!)
    let dot_col = Color32::from_rgb(138, 154, 165);
    let line_col = Color32::from_rgb(58, 72, 82);
    for gx in 0..=10 {
        let x = plot.left() + (gx as f32 / 10.0) * plot.width();
        if state.grid_dots_style {
            for sub_y in 0..=25 {
                let y = plot.top() + (sub_y as f32 / 25.0) * plot.height();
                p.circle_filled(Pos2::new(x, y), 0.75, dot_col);
            }
        } else {
            p.line_segment(
                [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
                Stroke::new(0.6_f32, line_col),
            );
        }
        // Bottom tick & label
        p.line_segment(
            [
                Pos2::new(x, plot.bottom()),
                Pos2::new(x, plot.bottom() + 3.5),
            ],
            Stroke::new(1.0_f32, Color32::from_rgb(190, 215, 230)),
        );
        if gx > 0 && gx <= 10 {
            p.text(
                Pos2::new(x, plot.bottom() + 8.5),
                Align2::CENTER_CENTER,
                format!("{}", gx),
                FontId::monospace(8.2),
                Color32::from_rgb(195, 210, 222),
            );
        }
    }
    for gy in 0..=5 {
        let y = plot.top() + (gy as f32 / 5.0) * plot.height();
        if state.grid_dots_style {
            for sub_x in 0..=50 {
                let x = plot.left() + (sub_x as f32 / 50.0) * plot.width();
                p.circle_filled(Pos2::new(x, y), 0.75, dot_col);
            }
        } else {
            p.line_segment(
                [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                Stroke::new(0.6_f32, line_col),
            );
        }
        let pct = (5 - gy) * 20;
        if pct > 0 {
            p.text(
                Pos2::new(plot.left() - 3.0, y),
                Align2::RIGHT_CENTER,
                format!("{}", pct),
                FontId::monospace(7.8),
                Color32::from_rgb(190, 206, 218),
            );
        }
    }

    // Right status gutter icons
    let gx_r = plot.right() + 11.0;
    p.text(
        Pos2::new(gx_r, plot.top() + 10.0),
        Align2::CENTER_CENTER,
        "1",
        FontId::monospace(10.0),
        Color32::from_rgb(255, 80, 80),
    );
    p.text(
        Pos2::new(gx_r, plot.top() + 24.0),
        Align2::CENTER_CENTER,
        "2",
        FontId::monospace(10.0),
        if state.transit_gate.enabled {
            Color32::from_rgb(75, 225, 255)
        } else {
            Color32::from_rgb(85, 92, 102)
        },
    );
    p.text(
        Pos2::new(gx_r, plot.center().y),
        Align2::CENTER_CENTER,
        state.rectify_mode.icon_char(),
        FontId::monospace(9.5),
        Color32::from_rgb(250, 232, 55),
    );
    if state.zoom_gate1 {
        p.text(
            Pos2::new(gx_r, plot.bottom() - 24.0),
            Align2::CENTER_CENTER,
            "ZM",
            FontId::monospace(8.5),
            Color32::from_rgb(90, 235, 255),
        );
    }
    if state.freeze_ascan {
        p.text(
            Pos2::new(gx_r, plot.bottom() - 10.0),
            Align2::CENTER_CENTER,
            "FZ",
            FontId::monospace(8.5),
            Color32::from_rgb(255, 190, 65),
        );
    }

    // === 3. LIVE VIBRATING MULTI-PEAKED GREEN A-SCAN WAVEFORM ===
    let n = sim_frame.waveform.len().max(2);
    let mut wave_pts = Vec::with_capacity(n);
    for (i, &v) in sim_frame.waveform.iter().enumerate() {
        let fx = i as f32 / (n - 1) as f32;
        let x = plot.left() + fx * plot.width();
        let y = if sim_frame.is_rf {
            plot.center().y - (v / 108.0).clamp(-1.0, 1.0) * (plot.height() * 0.48)
        } else {
            plot.bottom() - (v / 108.0).clamp(0.0, 1.0) * plot.height()
        };
        wave_pts.push(Pos2::new(x, y));
        if !sim_frame.is_rf && v > 0.8 {
            p.line_segment(
                [Pos2::new(x, plot.bottom()), Pos2::new(x, y)],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(28, 195, 42, 165)),
            );
        }
    }
    p.add(Shape::line(
        wave_pts,
        Stroke::new(1.25_f32, Color32::from_rgb(72, 255, 78)),
    ));

    // Peak Memory Envelope
    if state.peak_memory && !sim_frame.is_rf && peak_trace.len() == n {
        let pk_pts: Vec<Pos2> = peak_trace
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let fx = i as f32 / (n - 1) as f32;
                Pos2::new(
                    plot.left() + fx * plot.width(),
                    plot.bottom() - (v / 108.0).clamp(0.0, 1.0) * plot.height(),
                )
            })
            .collect();
        p.add(Shape::line(
            pk_pts,
            Stroke::new(1.1_f32, Color32::from_rgb(135, 225, 255)),
        ));
    }

    // === 4. DAC / TCG CURVES ===
    let (delay, rng) = if state.zoom_gate1 && state.amp_gate.enabled {
        (state.amp_gate.start_mm, state.amp_gate.width_mm.max(5.0))
    } else {
        (state.x_shift_mm, state.range_mm.max(5.0))
    };

    if state.dac_enabled && !sim_frame.is_rf {
        if state.tcg_enabled && state.dac_points.len() >= 2 {
            // In TCG mode, reference curve is horizontal at 80% FSH!
            let y80 = plot.bottom() - (80.0 / 108.0) * plot.height();
            p.line_segment(
                [Pos2::new(plot.left(), y80), Pos2::new(plot.right(), y80)],
                Stroke::new(1.5_f32, Color32::from_rgb(255, 235, 45)),
            );
        } else if state.dac_points.len() >= 2 {
            let draw_dac_curve = |scale_mult: f32, col: Color32, width: f32| {
                let mut pts = Vec::new();
                for step in 0..=90 {
                    let s = delay + (step as f32 / 90.0) * rng;
                    if let Some(amp) = state.dac_level_at(s) {
                        let y = plot.bottom()
                            - ((amp * scale_mult) / 108.0).clamp(0.0, 1.0) * plot.height();
                        pts.push(Pos2::new(
                            plot.left() + (step as f32 / 90.0) * plot.width(),
                            y,
                        ));
                    }
                }
                if pts.len() >= 2 {
                    p.add(Shape::line(pts, Stroke::new(width, col)));
                }
            };
            draw_dac_curve(1.0, Color32::from_rgb(255, 235, 45), 1.6);
            if state.dac_show_6db {
                draw_dac_curve(0.5012, Color32::from_rgb(65, 218, 250), 1.0);
            }
            if state.dac_show_14db {
                draw_dac_curve(0.1995, Color32::from_rgb(235, 90, 245), 1.0);
            }
        }
        let gain_mult =
            10.0_f32.powf((state.gain_db - state.ref_gain_db - state.dac_transfer_db) / 20.0);
        for dp in &state.dac_points {
            let fx = (dp.sound_path_mm - delay) / rng;
            if (0.0..=1.0).contains(&fx) {
                let px = plot.left() + fx * plot.width();
                let py_amp = if state.tcg_enabled {
                    80.0
                } else {
                    dp.amp_pct * gain_mult
                };
                let py = plot.bottom() - (py_amp / 108.0).clamp(0.0, 1.0) * plot.height();
                p.circle_filled(Pos2::new(px, py), 3.2, Color32::from_rgb(255, 245, 85));
                p.circle_stroke(Pos2::new(px, py), 3.2, Stroke::new(1.0_f32, Color32::BLACK));
            }
        }
    }

    // === 5. INTERACTIVE GATES (RED GATE 1 & CYAN GATE 2) ===
    if !sim_frame.is_rf {
        // Allow intuitive direct mouse drag on Gate 1 inside the graticule!
        if resp.dragged() {
            if let Some(mp) = resp.interact_pointer_pos() {
                if plot.contains(mp) {
                    let s_mouse = delay + ((mp.x - plot.left()) / plot.width()) * rng;
                    let lvl_mouse =
                        ((plot.bottom() - mp.y) / plot.height() * 108.0).clamp(5.0, 95.0);
                    if ui.input(|i| i.modifiers.shift) && state.transit_gate.enabled {
                        state.transit_gate.start_mm =
                            (s_mouse - state.transit_gate.width_mm * 0.5).max(0.5);
                        state.transit_gate.level_pct = lvl_mouse;
                    } else {
                        state.amp_gate.start_mm =
                            (s_mouse - state.amp_gate.width_mm * 0.5).max(0.5);
                        state.amp_gate.level_pct = lvl_mouse;
                    }
                    dirty = true;
                }
            }
        }

        let draw_gate = |g: Gate, col: Color32| {
            if !g.enabled {
                return;
            }
            let f0 = ((g.start_mm - delay) / rng).clamp(0.0, 1.0);
            let f1 = ((g.start_mm + g.width_mm - delay) / rng).clamp(0.0, 1.0);
            let gy = plot.bottom() - (g.level_pct / 108.0).clamp(0.0, 1.0) * plot.height();
            if f1 > f0 {
                let x_a = plot.left() + f0 * plot.width();
                let x_b = plot.left() + f1 * plot.width();
                p.line_segment(
                    [Pos2::new(x_a, gy), Pos2::new(x_b, gy)],
                    Stroke::new(2.6_f32, col),
                );
                p.line_segment(
                    [Pos2::new(x_a, gy - 4.0), Pos2::new(x_a, gy + 4.0)],
                    Stroke::new(1.6_f32, col),
                );
                p.line_segment(
                    [Pos2::new(x_b, gy - 4.0), Pos2::new(x_b, gy + 4.0)],
                    Stroke::new(1.6_f32, col),
                );
            }
        };
        draw_gate(state.amp_gate, Color32::from_rgb(248, 36, 36));
        draw_gate(state.transit_gate, Color32::from_rgb(55, 220, 250));
    }

    // Outer cyan-white VGA graticule border (exact match with Image #3!)
    p.rect_stroke(
        plot,
        CornerRadius::ZERO,
        Stroke::new(1.2_f32, Color32::from_rgb(175, 220, 238)),
        StrokeKind::Inside,
    );

    // === 6. AUTHENTIC 4-ROW EPOCH XT PARAMETER TABLE WITH BLUE ACTIVE SELECTION ===
    let tbl_top = plot.bottom() + 14.0;
    let tbl_bot = rect.bottom() - 15.0;
    let tbl_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, tbl_top),
        Pos2::new(rect.right() - 2.0, tbl_bot),
    );
    p.rect_filled(tbl_rect, CornerRadius::ZERO, Color32::from_rgb(8, 12, 18));

    let cells: [(XtActiveParam, &str, String); 12] = [
        (
            XtActiveParam::Delay,
            "Dly",
            state.format_len(state.x_shift_mm),
        ),
        (
            XtActiveParam::Gain,
            "Gain",
            format!("{:.1}dB", state.gain_db),
        ),
        (
            XtActiveParam::Range,
            "Rng",
            state.format_len(state.range_mm),
        ),
        (
            XtActiveParam::Velocity,
            "Vel",
            if state.unit_imperial_inch {
                format!("{:.4}", state.active_velocity_ms() / 25400.0)
            } else {
                format!("{:.0}m/s", state.active_velocity_ms())
            },
        ),
        (XtActiveParam::Prf, "PRF", format!("{}Hz", state.prf_hz)),
        (
            XtActiveParam::Gate1Start,
            "Mode",
            state.probe_mode.short_xt_label().into(),
        ),
        (
            XtActiveParam::Zero,
            "Zero",
            format!("{:.3}µs", state.zero_offset_us),
        ),
        (
            XtActiveParam::Frequency,
            "Freq",
            format!("{:.2}MHz", state.frequency_mhz),
        ),
        (
            XtActiveParam::Filter,
            "Filt",
            state.filter_band.label().into(),
        ),
        (
            XtActiveParam::Angle,
            "Ang",
            format!("{:.1}°", state.effective_angle_deg()),
        ),
        (
            XtActiveParam::Energy,
            "Pwr",
            format!("{:.0}V/{}Ω", state.pulser_voltage_v, state.damping_ohm),
        ),
        (
            XtActiveParam::Rectify,
            "Rect",
            if state.suppression_pct > 0.5 {
                format!(
                    "{} R{:.0}%",
                    state.rectify_mode.icon_char(),
                    state.suppression_pct
                )
            } else {
                state.rectify_mode.short_label().into()
            },
        ),
    ];

    let cw = tbl_rect.width() / 3.0;
    let rh = tbl_rect.height() / 4.0;
    for (idx, (param, lbl, val)) in cells.iter().enumerate() {
        let col = idx % 3;
        let row = idx / 3;
        let cr = Rect::from_min_size(
            Pos2::new(
                tbl_rect.left() + col as f32 * cw,
                tbl_rect.top() + row as f32 * rh,
            ),
            Vec2::new(cw - 1.0, rh),
        );
        let is_sel = state.xt_active_param == *param;
        if is_sel {
            // Iconic EPOCH XT royal-blue parameter highlight box!
            p.rect_filled(cr, CornerRadius::same(2), Color32::from_rgb(16, 92, 198));
        }
        if resp.clicked() {
            if let Some(mp) = resp.interact_pointer_pos() {
                if cr.contains(mp) {
                    state.xt_active_param = *param;
                }
            }
        }
        p.text(
            Pos2::new(cr.left() + 3.0, cr.center().y),
            Align2::LEFT_CENTER,
            *lbl,
            FontId::monospace(8.5),
            Color32::WHITE,
        );
        p.text(
            Pos2::new(cr.right() - 3.0, cr.center().y),
            Align2::RIGHT_CENTER,
            val,
            FontId::monospace(8.7),
            if is_sel {
                Color32::from_rgb(255, 250, 120)
            } else {
                Color32::from_rgb(245, 222, 55)
            },
        );
    }

    // === 7. ON-SCREEN F1..F5 SOFTKEY LABELS ===
    let sk_y = rect.bottom() - 14.0;
    let labels = xt_softkey_labels(state);
    let sk_w = rect.width() / 5.0;
    for (i, lbl) in labels.iter().enumerate() {
        let cr = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * sk_w, sk_y),
            Vec2::new(sk_w - 1.0, 14.0),
        );
        p.rect_filled(cr, CornerRadius::ZERO, Color32::from_rgb(185, 192, 202));
        p.rect_stroke(
            cr,
            CornerRadius::ZERO,
            Stroke::new(0.8_f32, Color32::from_rgb(48, 54, 62)),
            StrokeKind::Inside,
        );
        p.text(
            cr.center(),
            Align2::CENTER_CENTER,
            lbl,
            FontId::proportional(8.6),
            Color32::BLACK,
        );
    }

    dirty
}

fn xt_softkey_labels(state: &SimState) -> [String; 5] {
    match state.xt_menu_page {
        XtMenuPage::Main => [
            "Auto CAL".into(),
            "DAC/TCG".into(),
            "Gates".into(),
            if state.echo_to_echo {
                "E-to-E ✓".into()
            } else {
                "E-to-E".into()
            },
            state.couplant.short_label().chars().take(8).collect(),
        ],
        XtMenuPage::Cal => [
            format!("S1:{:.0}", state.auto_cal.ref1_mm),
            if state.auto_cal.t1_captured_us.is_some() {
                "ZERO ✓".into()
            } else {
                "CAL ZERO".into()
            },
            format!("S2:{:.0}", state.auto_cal.ref2_mm),
            if state.auto_cal.t2_captured_us.is_some() {
                "VEL ✓".into()
            } else {
                "CAL VEL".into()
            },
            "ResetCal".into(),
        ],
        XtMenuPage::MeasSetup => [
            if state.dac_setup_mode {
                "SETUP*".into()
            } else if state.dac_enabled {
                "DAC ON".into()
            } else {
                "DAC OFF".into()
            },
            "Add Pt".into(),
            if state.tcg_enabled {
                "TCG ON".into()
            } else {
                "TCG OFF".into()
            },
            if state.echo_to_echo {
                "E-E ON".into()
            } else {
                "E-E OFF".into()
            },
            "Done/Clr".into(),
        ],
        XtMenuPage::Gates => [
            "G1 Strt".into(),
            "G1 Wdth".into(),
            "G1 Lvl".into(),
            if state.transit_gate.enabled {
                "G2 ON".into()
            } else {
                "G2 OFF".into()
            },
            "G2 Strt".into(),
        ],
        XtMenuPage::Pulser => [
            format!("{:.0}V", state.pulser_voltage_v),
            format!("{}Ω", state.damping_ohm),
            state.probe_mode.short_xt_label().into(),
            format!("{:.2}MHz", state.frequency_mhz),
            format!("{}Hz", state.prf_hz),
        ],
        XtMenuPage::Rcvr => [
            state.filter_band.label().into(),
            "FullW".into(),
            "Half+/-".into(),
            "RF Wave".into(),
            format!("Rej {:.0}%", state.suppression_pct),
        ],
        XtMenuPage::DisplaySetup => [
            if state.grid_dots_style {
                "Grid:Dot".into()
            } else {
                "Grid:Lin".into()
            },
            "Split3D".into(),
            "3D Only".into(),
            "2D Only".into(),
            if state.zoom_gate1 {
                "Zoom ON".into()
            } else {
                "Zoom G1".into()
            },
        ],
        XtMenuPage::InstrSetup => [
            if state.unit_imperial_inch {
                "Unit: in".into()
            } else {
                "Unit: mm".into()
            },
            "PRF -".into(),
            "PRF +".into(),
            "Cal V1".into(),
            "Cal V2".into(),
        ],
    }
}

fn capture_cal_zero_step(state: &mut SimState, sim_frame: &SimFrame) {
    if sim_frame.amp_gate_peak_pct < 5.0 {
        state.status_notice =
            "CAL ZERO: Position Gate 1 over the first known reference echo (S1) first!".into();
        return;
    }
    state.auto_cal.t1_captured_us = Some(sim_frame.amp_gate_time_us);
    state.auto_cal.t2_captured_us = None;
    state.xt_active_param = XtActiveParam::CalRef2;
    state.status_notice = format!(
        "CAL ZERO captured t1={:.3}µs at S1={:.1}mm — Now gate S2={:.1}mm echo & press F4 (CAL VEL) or ENTER!",
        sim_frame.amp_gate_time_us, state.auto_cal.ref1_mm, state.auto_cal.ref2_mm
    );
}

fn capture_cal_vel_step(state: &mut SimState, sim_frame: &SimFrame) {
    if state.auto_cal.t1_captured_us.is_none() {
        state.status_notice = "Capture S1 with F2 (CAL ZERO) first!".into();
        return;
    }
    if sim_frame.amp_gate_peak_pct < 5.0 {
        state.status_notice =
            "CAL VEL: Position Gate 1 over the second known reference echo (S2) first!".into();
        return;
    }
    state.auto_cal.t2_captured_us = Some(sim_frame.amp_gate_time_us);
    state.solve_two_point_calibration();
}

fn handle_xt_softkey(state: &mut SimState, sim_frame: &SimFrame, idx: usize) {
    match state.xt_menu_page {
        XtMenuPage::Main => match idx {
            0 => {
                state.xt_menu_page = XtMenuPage::Cal;
                state.xt_active_param = XtActiveParam::CalRef1;
            }
            1 => state.xt_menu_page = XtMenuPage::MeasSetup,
            2 => {
                state.xt_menu_page = XtMenuPage::Gates;
                state.xt_active_param = XtActiveParam::Gate1Start;
            }
            3 => {
                state.echo_to_echo = !state.echo_to_echo;
                if state.echo_to_echo {
                    state.transit_gate.enabled = true;
                    state.transit_gate.start_mm = state.amp_gate.start_mm + 16.0;
                    state.status_notice = "Echo-to-Echo ON: Gate 1 on B1, Gate 2 on B2 — cancels coating & zero offset!".into();
                }
            }
            4 => {
                state.couplant = match state.couplant {
                    CouplantType::Ultragel => CouplantType::NoneAir,
                    CouplantType::NoneAir => CouplantType::Glycerin,
                    _ => CouplantType::Ultragel,
                };
            }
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
                state.status_notice = "Calibration reset (Zero = 0.000 µs)".into();
            }
            _ => {}
        },
        XtMenuPage::MeasSetup => match idx {
            0 => {
                if !state.dac_setup_mode {
                    state.dac_setup_mode = true;
                    state.dac_enabled = true;
                    state.status_notice =
                        "DAC Setup: Gate 1/4T SDH at ~80% FSH -> press F2 (Add Pt) or ENTER!"
                            .into();
                } else {
                    state.dac_setup_mode = false;
                    state.dac_enabled = !state.dac_enabled;
                }
            }
            1 => record_dac_point_from_gate1(state, sim_frame),
            2 => {
                if state.dac_points.len() >= 2 {
                    state.dac_enabled = true;
                    state.tcg_enabled = !state.tcg_enabled;
                    state.status_notice = if state.tcg_enabled {
                        "TCG (Time-Corrected Gain) ON: All reference depths equalized to 80% FSH!"
                            .into()
                    } else {
                        "TCG OFF: Standard curved DAC display".into()
                    };
                } else {
                    state.status_notice =
                        "Record at least 2 DAC points before enabling TCG!".into();
                }
            }
            3 => {
                state.echo_to_echo = !state.echo_to_echo;
                if state.echo_to_echo {
                    state.transit_gate.enabled = true;
                }
            }
            4 => {
                if state.dac_setup_mode && state.dac_points.len() >= 2 {
                    state.dac_setup_mode = false;
                    state.dac_enabled = true;
                    state.status_notice = format!(
                        "DAC Curve completed ({} reference points)!",
                        state.dac_points.len()
                    );
                } else {
                    state.dac_points.clear();
                    state.dac_enabled = false;
                    state.tcg_enabled = false;
                    state.dac_setup_mode = false;
                    state.status_notice = "DAC & TCG cleared".into();
                }
            }
            _ => {}
        },
        XtMenuPage::Gates => match idx {
            0 => state.xt_active_param = XtActiveParam::Gate1Start,
            1 => state.xt_active_param = XtActiveParam::Gate1Width,
            2 => state.xt_active_param = XtActiveParam::Gate1Level,
            3 => state.transit_gate.enabled = !state.transit_gate.enabled,
            4 => {
                state.transit_gate.enabled = true;
                state.xt_active_param = XtActiveParam::Gate2Start;
            }
            _ => {}
        },
        XtMenuPage::Pulser => match idx {
            0 => {
                state.pulser_voltage_v = if state.pulser_voltage_v >= 450.0 {
                    100.0
                } else {
                    state.pulser_voltage_v + 100.0
                };
            }
            1 => {
                state.damping_ohm = match state.damping_ohm {
                    50 => 63,
                    63 => 150,
                    150 => 400,
                    _ => 50,
                };
            }
            2 => state.probe_mode = state.probe_mode.next(),
            3 => {
                state.frequency_mhz = match (state.frequency_mhz * 100.0).round() as i32 {
                    100 => 2.25,
                    225 => 4.0,
                    400 => 5.0,
                    500 => 10.0,
                    _ => 1.0,
                };
                state.probe_id = ProbeCatalogId::CustomProbe;
            }
            4 => {
                state.prf_hz = match state.prf_hz {
                    30 => 60,
                    60 => 120,
                    120 => 250,
                    250 => 500,
                    500 => 1000,
                    _ => 30,
                };
            }
            _ => {}
        },
        XtMenuPage::Rcvr => match idx {
            0 => state.filter_band = state.filter_band.next(),
            1 => state.rectify_mode = RectifyMode::FullWave,
            2 => {
                state.rectify_mode = if state.rectify_mode == RectifyMode::HalfPos {
                    RectifyMode::HalfNeg
                } else {
                    RectifyMode::HalfPos
                };
            }
            3 => state.rectify_mode = RectifyMode::Rf,
            4 => state.xt_active_param = XtActiveParam::Reject,
            _ => {}
        },
        XtMenuPage::DisplaySetup => match idx {
            0 => state.grid_dots_style = !state.grid_dots_style,
            1 => state.viewport_layout = ViewportLayout::Split3d2d,
            2 => state.viewport_layout = ViewportLayout::Full3d,
            3 => state.viewport_layout = ViewportLayout::Full2d,
            4 => state.zoom_gate1 = !state.zoom_gate1,
            _ => {}
        },
        XtMenuPage::InstrSetup => match idx {
            0 => state.unit_imperial_inch = !state.unit_imperial_inch,
            1 => state.prf_hz = (state.prf_hz.saturating_sub(30)).max(10),
            2 => state.prf_hz = (state.prf_hz + 60).min(1000),
            3 => state.setup_training_stage(2),
            4 => state.setup_training_stage(3),
            _ => {}
        },
    }
}

pub fn record_dac_point_from_gate1(state: &mut SimState, sim_frame: &SimFrame) {
    if sim_frame.amp_gate_peak_pct < 5.0 {
        state.status_notice = "DAC Add Pt: Gate a valid reflector peak (>5% FSH) first!".into();
        return;
    }
    let sp = sim_frame.amp_gate_path_mm;
    let amp = sim_frame.amp_gate_peak_pct;
    if state.dac_points.is_empty() {
        state.ref_gain_db = state.gain_db;
    }
    let norm_mult = 10.0_f32.powf((state.ref_gain_db - state.gain_db) / 20.0);
    let norm_amp = (amp * norm_mult).clamp(3.0, 108.0);
    state.dac_points.push(DacPoint {
        sound_path_mm: sp,
        amp_pct: norm_amp,
        ref_gain_db: state.ref_gain_db,
    });
    state.dac_points.sort_by(|a, b| {
        a.sound_path_mm
            .partial_cmp(&b.sound_path_mm)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    state.dac_enabled = true;
    state.status_notice = format!(
        "DAC Pt #{} captured: S={:.1} mm, {:.1}% FSH (Ref {:.1} dB)",
        state.dac_points.len(),
        sp,
        norm_amp,
        state.ref_gain_db
    );
}

fn cycle_active_param_in_menu(state: &mut SimState) {
    state.xt_active_param = match state.xt_active_param {
        XtActiveParam::Gain => XtActiveParam::Range,
        XtActiveParam::Range => XtActiveParam::Gate1Start,
        XtActiveParam::Gate1Start => XtActiveParam::Gate1Width,
        XtActiveParam::Gate1Width => XtActiveParam::Gate1Level,
        _ => XtActiveParam::Gain,
    };
}

fn adjust_active_param(state: &mut SimState, dir: f32, coarse: bool) {
    let mult = if coarse { 5.0 } else { 1.0 } * dir;
    match state.xt_active_param {
        XtActiveParam::Gain => {
            let step = if coarse {
                state.gain_step_db.max(1.0) * 2.0 * dir
            } else {
                state.gain_step_db * dir
            };
            state.gain_db = (state.gain_db + step).clamp(0.0, 110.0);
        }
        XtActiveParam::Range => state.range_mm = (state.range_mm + 2.5 * mult).clamp(10.0, 500.0),
        XtActiveParam::Delay => {
            state.x_shift_mm = (state.x_shift_mm + 1.0 * mult).clamp(-15.0, 200.0)
        }
        XtActiveParam::Velocity => {
            state.velocity_ms = (state.velocity_ms + 5.0 * mult).clamp(1500.0, 7000.0)
        }
        XtActiveParam::Zero => {
            state.zero_offset_us = (state.zero_offset_us + 0.02 * mult).clamp(0.0, 25.0)
        }
        XtActiveParam::Angle => {
            state.inst_angle_deg = (state.inst_angle_deg + 0.1 * mult).clamp(0.0, 85.0)
        }
        XtActiveParam::Thickness => {
            state.inst_thickness_mm = (state.inst_thickness_mm + 0.2 * mult).clamp(2.0, 80.0)
        }
        XtActiveParam::Reject => {
            state.suppression_pct = (state.suppression_pct + 1.0 * mult).clamp(0.0, 80.0)
        }
        XtActiveParam::Prf => {
            let nl = (state.prf_hz as f32 + 10.0 * mult).clamp(10.0, 1000.0);
            state.prf_hz = nl as u16;
        }
        XtActiveParam::Energy => {
            state.pulser_voltage_v = (state.pulser_voltage_v + 25.0 * dir).clamp(50.0, 475.0);
        }
        XtActiveParam::Damping => {
            state.damping_ohm = if dir > 0.0 { 400 } else { 50 };
        }
        XtActiveParam::Frequency => {
            state.frequency_mhz = (state.frequency_mhz + 0.25 * dir).clamp(0.5, 15.0);
        }
        XtActiveParam::Filter => state.filter_band = state.filter_band.next(),
        XtActiveParam::Rectify => state.rectify_mode = state.rectify_mode.next(),
        XtActiveParam::Gate1Start => {
            state.amp_gate.start_mm = (state.amp_gate.start_mm + 1.0 * mult).clamp(0.5, 400.0)
        }
        XtActiveParam::Gate1Width => {
            state.amp_gate.width_mm = (state.amp_gate.width_mm + 1.0 * mult).clamp(2.0, 200.0)
        }
        XtActiveParam::Gate1Level => {
            state.amp_gate.level_pct = (state.amp_gate.level_pct + 2.0 * mult).clamp(4.0, 95.0)
        }
        XtActiveParam::Gate2Start => {
            state.transit_gate.start_mm =
                (state.transit_gate.start_mm + 1.0 * mult).clamp(1.0, 450.0)
        }
        XtActiveParam::Gate2Width => {
            state.transit_gate.width_mm =
                (state.transit_gate.width_mm + 1.0 * mult).clamp(2.0, 200.0)
        }
        XtActiveParam::Gate2Level => {
            state.transit_gate.level_pct =
                (state.transit_gate.level_pct + 2.0 * mult).clamp(4.0, 95.0)
        }
        XtActiveParam::CalRef1 => {
            state.auto_cal.ref1_mm = (state.auto_cal.ref1_mm + 1.0 * mult).clamp(2.0, 250.0)
        }
        XtActiveParam::CalRef2 => {
            state.auto_cal.ref2_mm = (state.auto_cal.ref2_mm + 1.0 * mult).clamp(5.0, 300.0)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn xt_key(
    ui: &mut egui::Ui,
    legend_above: Option<&str>,
    top_text: &str,
    sub_text: &str,
    size: Vec2,
    fill: Color32,
    fg: Color32,
    active_ring: bool,
) -> bool {
    let extra_top = if legend_above.is_some() { 9.0 } else { 0.0 };
    let (full_rect, resp) =
        ui.allocate_exact_size(Vec2::new(size.x, size.y + extra_top), Sense::click());
    let p = ui.painter();

    if let Some(leg) = legend_above {
        p.text(
            Pos2::new(full_rect.center().x, full_rect.top() + 4.0),
            Align2::CENTER_CENTER,
            leg,
            FontId::proportional(7.4),
            Color32::from_rgb(205, 214, 226),
        );
    }

    let rect = Rect::from_min_max(
        Pos2::new(full_rect.left(), full_rect.top() + extra_top),
        full_rect.max,
    );
    let bg = if resp.is_pointer_button_down_on() {
        Color32::from_rgb(
            fill.r().saturating_sub(32),
            fill.g().saturating_sub(32),
            fill.b().saturating_sub(32),
        )
    } else if resp.hovered() {
        Color32::from_rgb(
            fill.r().saturating_add(18),
            fill.g().saturating_add(18),
            fill.b().saturating_add(18),
        )
    } else {
        fill
    };

    // Subtle 3D tactile bevel shadow + active ring
    p.rect_filled(
        rect.translate(Vec2::new(0.0, 1.5)),
        CornerRadius::same(4),
        Color32::from_rgb(8, 10, 14),
    );
    let border = if active_ring {
        Stroke::new(1.6_f32, Color32::WHITE)
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(18, 22, 28))
    };
    p.rect(rect, CornerRadius::same(4), bg, border, StrokeKind::Inside);

    let top_c = Pos2::new(rect.center().x, rect.top() + rect.height() * 0.36);
    if let Some(dir_tag) = top_text.strip_prefix('@') {
        let tri = match dir_tag {
            "UP" => vec![
                Pos2::new(top_c.x, top_c.y - 4.5),
                Pos2::new(top_c.x + 5.0, top_c.y + 3.5),
                Pos2::new(top_c.x - 5.0, top_c.y + 3.5),
            ],
            "DN" => vec![
                Pos2::new(top_c.x - 5.0, top_c.y - 3.5),
                Pos2::new(top_c.x + 5.0, top_c.y - 3.5),
                Pos2::new(top_c.x, top_c.y + 4.5),
            ],
            "LT" => vec![
                Pos2::new(top_c.x - 4.5, top_c.y),
                Pos2::new(top_c.x + 3.5, top_c.y - 4.5),
                Pos2::new(top_c.x + 3.5, top_c.y + 4.5),
            ],
            _ => vec![
                Pos2::new(top_c.x + 4.5, top_c.y),
                Pos2::new(top_c.x - 3.5, top_c.y + 4.5),
                Pos2::new(top_c.x - 3.5, top_c.y - 4.5),
            ],
        };
        p.add(Shape::convex_polygon(tri, fg, Stroke::NONE));
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - rect.height() * 0.24),
            Align2::CENTER_CENTER,
            sub_text,
            FontId::proportional(7.4),
            fg,
        );
    } else if sub_text.is_empty() {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            top_text,
            FontId::proportional(10.0),
            fg,
        );
    } else {
        p.text(
            top_c,
            Align2::CENTER_CENTER,
            top_text,
            FontId::proportional(9.4),
            fg,
        );
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - rect.height() * 0.25),
            Align2::CENTER_CENTER,
            sub_text,
            FontId::proportional(7.4),
            fg,
        );
    }
    resp.clicked()
}
