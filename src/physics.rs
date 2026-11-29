// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

use crate::model::*;
use std::f32::consts::{PI, TAU};

pub const ASCAN_SAMPLES: usize = 520;

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct RaySegment {
    pub p0: [f32; 2],
    pub p1: [f32; 2],
    pub s0_mm: f32,
    pub s1_mm: f32,
    pub is_center: bool,
    pub is_diffracted: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct EchoHit {
    pub arrival_time_us: f32,
    pub sound_path_mm: f32,
    pub amp_pct: f32,
    pub depth_mm: f32,
    pub surface_dist_mm: f32,
    pub hit_point: [f32; 2],
    pub label: &'static str,
    pub polarity: f32,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct SimFrame {
    pub waveform: Vec<f32>,
    pub is_rf: bool,
    pub rays: Vec<RaySegment>,
    pub echoes: Vec<EchoHit>,
    pub amp_gate_peak_pct: f32,
    pub amp_gate_path_mm: f32,
    pub amp_gate_time_us: f32,
    pub amp_gate_depth_mm: f32,
    pub amp_gate_surf_mm: f32,
    pub gate1_db_vs_dac: Option<f32>,
    pub gate1_pct_dac: Option<f32>,
    pub transit_gate_peak_pct: f32,
    pub transit_gate_path_mm: f32,
    pub transit_gate_time_us: f32,
    /// Echo-to-Echo thickness (mm) when echo_to_echo & both gates capture echoes
    pub echo_to_echo_mm: Option<f32>,
    pub max_echo: Option<EchoHit>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct StripRow {
    pub amp_pct: f32,
    pub transit_frac: f32,
    pub transit_amp_pct: f32,
    pub map_bins: [f32; 32],
}

#[derive(Debug, Clone)]
pub struct TofdColumn {
    pub rf_samples: Vec<f32>,
}

/// Exact wall thickness & defect profile of the Corrosion & Pitting Step Block at `x_mm` in `[-110..+110]`
/// Returns `(local_backwall_mm, Option<(fbh_depth_mm, fbh_dia_mm, label)>, is_rough_pitting)`
pub fn corrosion_block_profile_at(x_mm: f32) -> (f32, Option<(f32, f32, &'static str)>, bool) {
    let x = x_mm.clamp(-110.0, 110.0);
    if x < -55.0 {
        // Zone 1: Nominal 20.0 mm clean reference step
        (20.0, None, false)
    } else if x < -5.0 {
        // Zone 2: Smooth Erosion / General Wall Loss Scour Bowl dipping to 12.4 mm at x = -30
        let u = ((x - (-30.0)) / 25.0).clamp(-1.0, 1.0);
        let loss = 7.6 * (1.0 - u * u).powf(1.4);
        (20.0 - loss, None, false)
    } else if x < 55.0 {
        // Zone 3: 16.0 mm step with two machined Flat-Bottom Holes (FBH) simulating isolated pits
        let fbh = if (x - 12.0).abs() < 6.0 {
            Some((9.5, 4.2, "FBH Ø4.2 (9.5mm)"))
        } else if (x - 38.0).abs() < 5.5 {
            Some((11.5, 2.5, "FBH Ø2.5 (11.5mm)"))
        } else {
            None
        };
        (16.0, fbh, false)
    } else {
        // Zone 4: Rough Internal Pitting Cluster (irregular remaining wall 8.8..11.8 mm)
        let rip = 1.4 * (x * 0.45).sin() + 0.8 * (x * 1.15).cos();
        ((10.4 + rip).clamp(8.5, 12.2), None, true)
    }
}

fn seg_intersect(p: [f32; 2], r: [f32; 2], q: [f32; 2], s: [f32; 2]) -> Option<(f32, f32)> {
    let rxs = r[0] * s[1] - r[1] * s[0];
    if rxs.abs() < 1e-6 {
        return None;
    }
    let qmp = [q[0] - p[0], q[1] - p[1]];
    let t = (qmp[0] * s[1] - qmp[1] * s[0]) / rxs;
    let u = (qmp[0] * r[1] - qmp[1] * r[0]) / rxs;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Some((t, u))
    } else {
        None
    }
}

fn point_to_seg_dist(pt: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, [f32; 2]) {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    if len2 < 1e-6 {
        let d = ((pt[0] - a[0]).powi(2) + (pt[1] - a[1]).powi(2)).sqrt();
        return (d, a);
    }
    let t = (((pt[0] - a[0]) * ab[0] + (pt[1] - a[1]) * ab[1]) / len2).clamp(0.0, 1.0);
    let proj = [a[0] + t * ab[0], a[1] + t * ab[1]];
    let d = ((pt[0] - proj[0]).powi(2) + (pt[1] - proj[1]).powi(2)).sqrt();
    (d, proj)
}

fn ray_circle_hit(p: [f32; 2], d: [f32; 2], c: [f32; 2], r: f32) -> Option<(f32, [f32; 2])> {
    let oc = [p[0] - c[0], p[1] - c[1]];
    let a = d[0] * d[0] + d[1] * d[1];
    let b = 2.0 * (oc[0] * d[0] + oc[1] * d[1]);
    let cc = oc[0] * oc[0] + oc[1] * oc[1] - r * r;
    let disc = b * b - 4.0 * a * cc;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let t1 = (-b - sq) / (2.0 * a);
    let t2 = (-b + sq) / (2.0 * a);
    let t = if t1 > 0.5 {
        t1
    } else if t2 > 0.5 {
        t2
    } else {
        return None;
    };
    Some((t, [p[0] + t * d[0], p[1] + t * d[1]]))
}

/// Complete dB + Pulser + Damping + Filter + Couplant + Surface Roughness amplitude factor!
fn specimen_gain_and_coupling_factor(state: &SimState) -> f32 {
    let mat = state.active_material();
    let couplant_fac = state
        .couplant
        .coupling_amplitude_factor(mat, state.contact_pressure);
    if couplant_fac <= 1e-5 {
        return 0.0; // Dry / Air Gap = zero acoustic transmission into specimen!
    }
    let rough_loss = (-0.028 * state.surface_roughness_ra_um * (state.frequency_mhz / 4.0)).exp();
    let volt_boost = (state.pulser_voltage_v / 200.0).sqrt().clamp(0.5, 1.55);
    let damp_sens = match state.damping_ohm {
        0..=55 => 0.78,
        56..=90 => 0.88,
        91..=220 => 1.0,
        _ => 1.18, // 400 Ω higher sensitivity, longer ringing
    };
    let (filter_sig, _) = state.filter_band.response_at(state.frequency_mhz);
    // Calibrated reference: 38 dB produces ~80% FSH on 1/4T SDH / ~95% on V1 R100
    let db_lin = 10.0_f32.powf((state.gain_db - 36.0) / 20.0);
    let lift_loss = (-2.8 * state.advanced.probe_lift_mm.max(0.0)).exp();
    let tilt_loss = state
        .advanced
        .probe_tilt_deg
        .to_radians()
        .cos()
        .abs()
        .powf(1.6);
    let skew_loss = state
        .advanced
        .probe_skew_deg
        .to_radians()
        .cos()
        .abs()
        .powf(0.7);
    let bubble_phase = (state.tx_x_mm * 0.37 + state.scan_pos_mm * 0.11)
        .sin()
        .abs();
    let bubble_loss = 1.0 - state.advanced.couplant_bubbles.clamp(0.0, 0.8) * bubble_phase;
    let uniformity = state.advanced.couplant_uniformity.clamp(0.05, 1.0);
    let pulse_spacing = state.advanced.scan_speed_mm_s.max(0.0) / state.prf_hz.max(1) as f32;
    let sampling_loss = (1.0 - (pulse_spacing - 0.6).max(0.0) * 0.12).clamp(0.18, 1.0);
    let immersion_loss = if state.advanced.immersion_enabled {
        0.88
    } else {
        1.0
    };
    db_lin
        * volt_boost
        * damp_sens
        * filter_sig
        * couplant_fac
        * rough_loss
        * lift_loss
        * tilt_loss
        * skew_loss
        * bubble_loss
        * uniformity
        * sampling_loss
        * immersion_loss
}

/// Instrument-only receiver gain (for internal wedge / delay-line echoes that do NOT cross the couplant!)
fn internal_wedge_gain_factor(state: &SimState) -> f32 {
    let volt_boost = (state.pulser_voltage_v / 200.0).sqrt().clamp(0.5, 1.55);
    let (filter_sig, _) = state.filter_band.response_at(state.frequency_mhz);
    10.0_f32.powf((state.gain_db - 36.0) / 20.0) * volt_boost * filter_sig
}

/// Physically based distance-amplitude law:
/// - Near-field Fresnel oscillations for `s < N`
/// - Far-field power-law divergence `(N / s)^spread_exp` (`0.5` planar backwall, `0.75` cylindrical SDH, `1.0` FBH/point)
/// - Material & frequency dependent attenuation `alpha(mat, f)` in dB/mm!
fn physical_distance_atten(state: &SimState, true_path_mm: f32, spread_exp: f32) -> f32 {
    let mat = state.active_material();
    let n_mm = state.near_field_mm().clamp(4.0, 95.0);
    let s = true_path_mm.max(2.5);
    let geom = if s < n_mm {
        let u = s / n_mm;
        // Realistic Fresnel axial pressure variation peaking at S = N
        0.78 + 0.24 * (PI * (1.0 / u.max(0.22))).sin().abs() * u.sqrt()
    } else {
        (n_mm / s).powf(spread_exp)
    };
    // Attenuation scales ~ f^1.35 (absorption + Rayleigh/stochastic grain scattering)
    let freq_scale = (state.frequency_mhz / 4.0).powf(1.35).clamp(0.18, 4.5);
    let texture_scatter = 1.0 + state.advanced.anisotropy_pct.abs() * 0.018;
    let alpha = mat.atten_db_per_mm_4mhz() * freq_scale * texture_scatter;
    let mat_atten = 10.0_f32.powf(-alpha * 2.0 * s / 20.0);
    (geom * mat_atten).clamp(0.002, 1.45)
}

/// Converts a true physical one-way sound path `true_path_mm` in the active material into an `EchoHit`,
/// including Dual-Element V-path geometry and external paint/epoxy coating delay!
fn make_material_echo(
    state: &SimState,
    true_path_mm: f32,
    amp_pct: f32,
    hit_point: [f32; 2],
    label: &'static str,
    polarity: f32,
    crosses_coating_once: bool,
) -> EchoHit {
    let v_true = state.true_material_vel_ms();
    let t_wedge = state.true_wedge_delay_us();
    // Dual-element V-path correction (separation half-spacing b ~ 2.6 mm on D790)
    let eff_path = if state.wedge_shoe.is_dual_tr() || state.probe_mode == ProbeMode::DualElement {
        let b = 2.6_f32;
        (true_path_mm * true_path_mm + b * b).sqrt()
    } else {
        true_path_mm
    };
    // Optional paint/epoxy coating round-trip delay (V_epoxy = 2450 m/s):
    // Note: B1 crosses coating 1 round-trip; B2 ALSO crosses coating only 1 round-trip when reverberating inside steel!
    let coat_us = if crosses_coating_once
        && state.is_compression_probe()
        && state.coating_thickness_mm > 0.02
    {
        (2000.0 * state.coating_thickness_mm) / 2450.0
    } else {
        0.0
    };
    let t_us = t_wedge + coat_us + (2000.0 * eff_path) / v_true;
    let disp_s = state.time_us_to_display_mm(t_us);
    let inst_rad = state.effective_angle_deg().to_radians();
    let wt = state.inst_thickness_mm.max(1.0);
    let z_raw = disp_s.max(0.0) * inst_rad.cos();
    let leg = (z_raw / wt).floor() as i32;
    let d = if state.is_compression_probe() {
        disp_s.max(0.0)
    } else if leg % 2 == 0 {
        z_raw - leg as f32 * wt
    } else {
        (leg + 1) as f32 * wt - z_raw
    };
    EchoHit {
        arrival_time_us: t_us,
        sound_path_mm: disp_s,
        amp_pct: amp_pct.clamp(0.0, 220.0), // Clamped later after RF synthesis so saturation at ~110% is realistic
        depth_mm: d.max(0.0),
        surface_dist_mm: disp_s.max(0.0) * inst_rad.sin(),
        hit_point,
        label,
        polarity,
    }
}

/// Internal wedge / delay-line echo (occurs even when couplant is DRY!)
fn add_internal_shoe_echoes(state: &SimState, echoes: &mut Vec<EchoHit>) {
    let wg = internal_wedge_gain_factor(state);
    let is_dry = state.couplant == CouplantType::NoneAir;
    if state.wedge_shoe.is_delay_line() {
        // Rexolite 10mm Delay-Line interface echo at t = 8.56 µs & 2nd multiple at 17.12 µs!
        // When dry (air), reflection at tip is 100%; when coupled to steel, ~82% reflects back, 18% enters steel.
        let tip_refl = if is_dry { 1.0 } else { 0.78 };
        for m in 1..=2 {
            let t_us = state.wedge_shoe.true_wedge_delay_us() * m as f32;
            let disp_s = state.time_us_to_display_mm(t_us);
            let amp = 58.0 * tip_refl * 0.42_f32.powi(m - 1) * wg;
            echoes.push(EchoHit {
                arrival_time_us: t_us,
                sound_path_mm: disp_s,
                amp_pct: amp,
                depth_mm: disp_s.max(0.0),
                surface_dist_mm: 0.0,
                hit_point: [state.tx_x_mm, 0.0],
                label: "Delay Tip",
                polarity: -1.0,
            });
        }
    } else if state.wedge_shoe.is_angled() {
        // Faint internal Rexolite/Perspex wedge nose reverberation (stronger if dry/uncoupled!)
        let damp_sponge = if is_dry { 0.34 } else { 0.11 };
        let t_nose = state.wedge_shoe.true_wedge_delay_us() * 1.18;
        let disp_s = state.time_us_to_display_mm(t_nose);
        echoes.push(EchoHit {
            arrival_time_us: t_nose,
            sound_path_mm: disp_s,
            amp_pct: 22.0 * damp_sponge * wg,
            depth_mm: 0.0,
            surface_dist_mm: 0.0,
            hit_point: [state.tx_x_mm, 0.0],
            label: "Wedge Echo",
            polarity: 1.0,
        });
    }
}

fn add_advanced_material_echoes(
    state: &SimState,
    active_defects: &[&Defect],
    echoes: &mut Vec<EchoHit>,
    coupling: f32,
    scan_pos_mm: f32,
) {
    if coupling <= 0.0 {
        return;
    }

    if state.advanced.immersion_enabled {
        let t_us = 2000.0 * state.advanced.water_path_mm.max(0.1) / 1480.0;
        echoes.push(EchoHit {
            arrival_time_us: t_us,
            sound_path_mm: state.time_us_to_display_mm(t_us),
            amp_pct: (42.0 * coupling).clamp(0.0, 110.0),
            depth_mm: 0.0,
            surface_dist_mm: 0.0,
            hit_point: [state.tx_x_mm, 0.0],
            label: "Water / Entry Surface",
            polarity: -1.0,
        });
    }

    if state.advanced.cladding_enabled {
        let d = state
            .advanced
            .cladding_thickness_mm
            .clamp(0.2, state.wall_thickness_mm.max(1.0) * 0.7);
        echoes.push(make_material_echo(
            state,
            d,
            34.0 * coupling * physical_distance_atten(state, d, 0.35),
            [state.tx_x_mm, d],
            "Cladding Interface",
            -1.0,
            true,
        ));
    }

    if state.advanced.surface_wave && !state.is_compression_probe() {
        let surface_path = (state.tx_x_mm.abs() + 18.0).clamp(8.0, 90.0);
        echoes.push(make_material_echo(
            state,
            surface_path,
            26.0 * coupling * physical_distance_atten(state, surface_path, 0.45),
            [0.0, 0.2],
            "Creeping / Surface Wave",
            1.0,
            false,
        ));
    }

    if state.advanced.crack_tip_diffraction {
        for defect in active_defects.iter().copied() {
            let circ_weight = defect.circumferential_weight(
                scan_pos_mm,
                state.pipe_circumference_mm(),
                state.crystal_dia_mm * 0.8,
            );
            if matches!(
                defect.kind,
                DefectKind::PlanarLof
                    | DefectKind::RootCrack
                    | DefectKind::ToeCrack
                    | DefectKind::RootIncompletePen
            ) {
                if let Some((top, bottom)) = defect.vertical_tips() {
                    for (tip, label, polarity) in [
                        (top, "Upper Tip Diffraction", 1.0),
                        (bottom, "Lower Tip Diffraction", -1.0),
                    ] {
                        let path = ((tip[0] - state.tx_x_mm).powi(2) + tip[1].powi(2)).sqrt();
                        let amp = 19.0
                            * defect.reflectivity
                            * circ_weight
                            * coupling
                            * physical_distance_atten(state, path, 0.92);
                        if amp > 0.8 {
                            echoes.push(make_material_echo(
                                state, path, amp, tip, label, polarity, false,
                            ));
                        }
                    }
                }
            }
        }
    }

    if state.advanced.mode_conversion {
        let converted: Vec<EchoHit> = echoes
            .iter()
            .filter(|e| e.sound_path_mm > 4.0 && e.amp_pct > 8.0)
            .take(5)
            .map(|e| {
                let mut c = e.clone();
                c.arrival_time_us *= 1.18;
                c.sound_path_mm = state.time_us_to_display_mm(c.arrival_time_us);
                c.amp_pct *= 0.18;
                c.polarity *= -1.0;
                c.label = "Mode Converted L-T";
                c
            })
            .collect();
        echoes.extend(converted);
    }
}

pub fn simulate_at(state: &SimState, scan_pos_mm: f32, include_rays: bool) -> SimFrame {
    if !state.powered_on {
        return SimFrame {
            waveform: vec![0.0; ASCAN_SAMPLES],
            is_rf: false,
            rays: Vec::new(),
            echoes: Vec::new(),
            amp_gate_peak_pct: 0.0,
            amp_gate_path_mm: 0.0,
            amp_gate_time_us: 0.0,
            amp_gate_depth_mm: 0.0,
            amp_gate_surf_mm: 0.0,
            gate1_db_vs_dac: None,
            gate1_pct_dac: None,
            transit_gate_peak_pct: 0.0,
            transit_gate_path_mm: 0.0,
            transit_gate_time_us: 0.0,
            echo_to_echo_mm: None,
            max_echo: None,
        };
    }
    match state.mode {
        SimMode::Tofd => simulate_tofd(state, scan_pos_mm, include_rays),
        SimMode::Tky => simulate_tky(state, include_rays),
        _ => {
            if state.cal_block != CalBlock::None {
                simulate_cal_block(state, include_rays)
            } else {
                simulate_weld_or_pipe(state, scan_pos_mm, include_rays)
            }
        }
    }
}

fn simulate_cal_block(state: &SimState, include_rays: bool) -> SimFrame {
    let true_ang = state.true_beam_angle_deg();
    let dir_sign = if state.probe_dir_right {
        1.0_f32
    } else {
        -1.0_f32
    };
    let gf = specimen_gain_and_coupling_factor(state);
    let half_spread = state.beam_half_angle_deg();
    let mut rays = Vec::new();
    let mut echoes = Vec::new();

    add_internal_shoe_echoes(state, &mut echoes);

    match state.cal_block {
        // =========================================================================
        // 1. EXACT IIW TYPE 1 / ISO 2400 (V1) BLOCK (300 x 100 x 25 mm)
        // x_b = tx_x_mm + 150.0 in [0..300]:
        //   - Ø50.0 mm hole at (x_b = 38.1, y = 35.0) [Open Hole or Perspex Plug]
        //   - Ø1.5 mm SDH at (x_b = 38.1, y = 85.0) [15 mm from bottom!]
        //   - Resolution slot at x_b in [200.0..202.0] (depth 85.0 mm from top)
        //   - Resolution step at x_b in [202.0..241.46] (depth 91.0 mm from top)
        //   - R100 quadrant centered at (x_b = 200.0, y = 0.0) from (241.46, 91.0) to (300.0, 0.0)
        // =========================================================================
        CalBlock::V1 => {
            let x_b = (state.tx_x_mm + 150.0).clamp(6.0, 294.0);
            if state.v1_flat_25mm {
                let thick = 25.0_f32;
                if include_rays && gf > 0.0 {
                    rays.push(RaySegment {
                        p0: [state.tx_x_mm, 0.0],
                        p1: [state.tx_x_mm, thick],
                        s0_mm: 0.0,
                        s1_mm: thick,
                        is_center: true,
                        is_diffracted: false,
                    });
                }
                if gf > 0.0 {
                    for m in 1..=8 {
                        let s_true = thick * m as f32;
                        let amp = 98.0
                            * physical_distance_atten(state, s_true, 0.45)
                            * 0.76_f32.powi(m - 1)
                            * gf;
                        if amp > 1.2 {
                            echoes.push(make_material_echo(
                                state,
                                s_true,
                                amp,
                                [state.tx_x_mm, thick],
                                "V1 25mm BW",
                                1.0,
                                false,
                            ));
                        }
                    }
                }
            } else if state.is_compression_probe() {
                let beam_r = (state.crystal_dia_mm * 0.5).max(3.0);
                // Check Ø50 mm hole at x_b = 38.1, y = 35.0 (or y = 65.0 if flipped)
                let hole_y = if state.v1_flipped_bottom { 65.0 } else { 35.0 };
                let sdh_y = if state.v1_flipped_bottom { 15.0 } else { 85.0 };

                if (x_b - 38.1).abs() < 25.5 {
                    let dx = x_b - 38.1;
                    let chord_half = (25.0_f32 * 25.0 - dx * dx).max(0.0).sqrt();
                    let top_crown = (hole_y - chord_half).max(4.0);
                    let slope_cos = (chord_half / 25.0).clamp(0.1, 1.0);
                    if include_rays && gf > 0.0 {
                        let end_y = if state.v1_perspex_insert {
                            hole_y + chord_half
                        } else {
                            top_crown
                        };
                        rays.push(RaySegment {
                            p0: [state.tx_x_mm, 0.0],
                            p1: [state.tx_x_mm, end_y],
                            s0_mm: 0.0,
                            s1_mm: end_y,
                            is_center: true,
                            is_diffracted: false,
                        });
                    }
                    if gf > 0.0 {
                        echoes.push(make_material_echo(
                            state,
                            top_crown,
                            84.0 * slope_cos.powi(2)
                                * physical_distance_atten(state, top_crown, 0.55)
                                * gf,
                            [state.tx_x_mm, top_crown],
                            "Ø50 Crown",
                            1.0,
                            false,
                        ));
                        if state.v1_perspex_insert {
                            let perspex_d = 2.0 * chord_half;
                            let eq_steel = perspex_d * (TRUE_VEL_STEEL_L_MS / TRUE_VEL_PERSPEX_MS);
                            echoes.push(make_material_echo(
                                state,
                                top_crown + eq_steel,
                                54.0 * slope_cos.powi(2)
                                    * physical_distance_atten(state, top_crown + perspex_d, 0.65)
                                    * gf,
                                [state.tx_x_mm, hole_y + chord_half],
                                "Perspex 50eq",
                                -1.0,
                                false,
                            ));
                        }
                    }
                } else if !state.v1_flipped_bottom && (x_b + beam_r > 198.0 && x_b - beam_r < 242.0)
                {
                    // TRUE V1 85 / 91 / 100 mm Resolution Test right around x_b = 200 mm!
                    let span = 2.0 * beam_r;
                    let ov100 =
                        ((x_b + beam_r).min(200.0) - (x_b - beam_r).max(0.0)).max(0.0) / span;
                    let ov85 = ((x_b + beam_r).min(204.0) - (x_b - beam_r).max(198.0)).max(0.0)
                        / span.min(10.0);
                    let ov91 =
                        ((x_b + beam_r).min(241.5) - (x_b - beam_r).max(202.0)).max(0.0) / span;
                    if include_rays && gf > 0.0 {
                        rays.push(RaySegment {
                            p0: [state.tx_x_mm, 0.0],
                            p1: [state.tx_x_mm, 91.0],
                            s0_mm: 0.0,
                            s1_mm: 91.0,
                            is_center: true,
                            is_diffracted: false,
                        });
                    }
                    if gf > 0.0 {
                        if ov85 > 0.04 {
                            echoes.push(make_material_echo(
                                state,
                                85.0,
                                76.0 * ov85.clamp(0.25, 0.9)
                                    * physical_distance_atten(state, 85.0, 0.45)
                                    * gf,
                                [51.0, 85.0],
                                "V1 85mm Slot",
                                1.0,
                                false,
                            ));
                        }
                        if ov91 > 0.04 {
                            echoes.push(make_material_echo(
                                state,
                                91.0,
                                90.0 * ov91 * physical_distance_atten(state, 91.0, 0.45) * gf,
                                [state.tx_x_mm, 91.0],
                                "V1 91mm Step",
                                1.0,
                                false,
                            ));
                        }
                        if ov100 > 0.04 {
                            echoes.push(make_material_echo(
                                state,
                                100.0,
                                95.0 * ov100 * physical_distance_atten(state, 100.0, 0.45) * gf,
                                [state.tx_x_mm, 100.0],
                                "V1 100mm BW",
                                1.0,
                                false,
                            ));
                        }
                    }
                } else if x_b <= 200.0 {
                    if include_rays && gf > 0.0 {
                        rays.push(RaySegment {
                            p0: [state.tx_x_mm, 0.0],
                            p1: [state.tx_x_mm, 100.0],
                            s0_mm: 0.0,
                            s1_mm: 100.0,
                            is_center: true,
                            is_diffracted: false,
                        });
                    }
                    if gf > 0.0 {
                        if (x_b - 38.1).abs() < 6.0 && state.v1_flipped_bottom {
                            echoes.push(make_material_echo(
                                state,
                                sdh_y,
                                68.0 * physical_distance_atten(state, sdh_y, 0.75) * gf,
                                [38.1 - 150.0, sdh_y],
                                "V1 Ø1.5 SDH",
                                1.0,
                                false,
                            ));
                        }
                        for m in 1..=3 {
                            let s_true = 100.0 * m as f32;
                            echoes.push(make_material_echo(
                                state,
                                s_true,
                                96.0 * physical_distance_atten(state, s_true, 0.45)
                                    * 0.72_f32.powi(m - 1)
                                    * gf,
                                [state.tx_x_mm, 100.0],
                                "V1 100mm BW",
                                1.0,
                                false,
                            ));
                        }
                    }
                } else {
                    let dx = x_b - 200.0;
                    let h = (100.0_f32 * 100.0 - dx * dx).max(6.0).sqrt().min(91.0);
                    if include_rays && gf > 0.0 {
                        rays.push(RaySegment {
                            p0: [state.tx_x_mm, 0.0],
                            p1: [state.tx_x_mm, h],
                            s0_mm: 0.0,
                            s1_mm: h,
                            is_center: true,
                            is_diffracted: false,
                        });
                    }
                    if gf > 0.0 {
                        let cos_slope = (h / 100.0).clamp(0.1, 1.0);
                        echoes.push(make_material_echo(
                            state,
                            h,
                            85.0 * cos_slope.powi(4) * physical_distance_atten(state, h, 0.5) * gf,
                            [state.tx_x_mm, h],
                            "V1 R100 Slope",
                            1.0,
                            false,
                        ));
                    }
                }
            } else if gf > 0.0 {
                // ANGLE BEAM ON IIW TYPE 1 / V1 BLOCK
                let rad = true_ang.to_radians();
                let vx = dir_sign * rad.sin();
                let vy = rad.cos();
                let hole_y = if state.v1_flipped_bottom { 65.0 } else { 35.0 };
                let sdh_y = if state.v1_flipped_bottom { 15.0 } else { 85.0 };

                // A) Aiming RIGHT toward R100 Quadrant centered at (200, 0)
                if state.probe_dir_right && !state.v1_flipped_bottom && x_b >= 135.0 {
                    if let Some((t_hit, hit_b)) =
                        ray_circle_hit([x_b, 0.0], [vx, vy], [200.0, 0.0], 100.0)
                    {
                        if hit_b[0] >= 200.0 && hit_b[1] <= 91.5 {
                            if include_rays {
                                rays.push(RaySegment {
                                    p0: [state.tx_x_mm, 0.0],
                                    p1: [hit_b[0] - 150.0, hit_b[1]],
                                    s0_mm: 0.0,
                                    s1_mm: t_hit,
                                    is_center: true,
                                    is_diffracted: false,
                                });
                                for &da in &[-half_spread, half_spread] {
                                    let ar = (true_ang + da).clamp(15.0, 84.0).to_radians();
                                    if let Some((te, he)) = ray_circle_hit(
                                        [x_b, 0.0],
                                        [dir_sign * ar.sin(), ar.cos()],
                                        [200.0, 0.0],
                                        100.0,
                                    ) {
                                        if he[1] <= 92.0 {
                                            rays.push(RaySegment {
                                                p0: [state.tx_x_mm, 0.0],
                                                p1: [he[0] - 150.0, he[1]],
                                                s0_mm: 0.0,
                                                s1_mm: te,
                                                is_center: false,
                                                is_diffracted: false,
                                            });
                                        }
                                    }
                                }
                            }
                            let n_arc = [(200.0 - hit_b[0]) / 100.0, (0.0 - hit_b[1]) / 100.0];
                            let cos_inc = (-(vx * n_arc[0] + vy * n_arc[1])).clamp(0.0, 1.0);
                            let dev_mm = x_b - 200.0;
                            let index_peak = (-0.014 * dev_mm * dev_mm).exp() * cos_inc.powf(4.0);
                            let amp100 =
                                96.0 * index_peak * physical_distance_atten(state, t_hit, 0.5) * gf;
                            if amp100 > 1.2 {
                                echoes.push(make_material_echo(
                                    state,
                                    t_hit,
                                    amp100,
                                    [hit_b[0] - 150.0, hit_b[1]],
                                    "V1 R100 (1st)",
                                    1.0,
                                    false,
                                ));
                                // 2nd reflection at 200 mm via 2mm zero slot / corner at x_b=200!
                                let amp200 = amp100 * 0.54 * (-0.010 * dev_mm * dev_mm).exp();
                                if amp200 > 1.2 {
                                    echoes.push(make_material_echo(
                                        state,
                                        t_hit * 2.0,
                                        amp200,
                                        [hit_b[0] - 150.0, hit_b[1]],
                                        "V1 R200 (2nd)",
                                        1.0,
                                        false,
                                    ));
                                }
                            }
                        }
                    }
                }

                // B) Aiming toward Ø50.0 mm Hole at (x_b = 38.1, y = hole_y) — BEAM ANGLE VERIFICATION!
                let hole_c = [38.1_f32, hole_y];
                let ray_end = [x_b + vx * 220.0, vy * 220.0];
                let (d_center, proj) = point_to_seg_dist(hole_c, [x_b, 0.0], ray_end);
                if d_center < 28.0 && (hole_c[0] - x_b) * dir_sign > 2.0 {
                    let dist_to_c = ((proj[0] - x_b).powi(2) + proj[1].powi(2)).sqrt();
                    let s_surf = (dist_to_c - 25.0).max(5.0);
                    let hit_pt = [x_b + vx * s_surf, vy * s_surf];
                    if include_rays && rays.is_empty() {
                        rays.push(RaySegment {
                            p0: [state.tx_x_mm, 0.0],
                            p1: [hit_pt[0] - 150.0, hit_pt[1]],
                            s0_mm: 0.0,
                            s1_mm: s_surf,
                            is_center: true,
                            is_diffracted: false,
                        });
                    }
                    let align = (-0.025 * d_center * d_center).exp();
                    let refl_k = if state.v1_perspex_insert { 0.72 } else { 0.95 };
                    let amp_h =
                        94.0 * refl_k * align * physical_distance_atten(state, s_surf, 0.65) * gf;
                    if amp_h > 1.5 {
                        echoes.push(make_material_echo(
                            state,
                            s_surf,
                            amp_h,
                            [hit_pt[0] - 150.0, hit_pt[1]],
                            "V1 Ø50 Angle",
                            1.0,
                            false,
                        ));
                    }
                }

                // C) Aiming toward Ø1.5 mm SDH at (x_b = 38.1, y = sdh_y)
                let sdh_c = [38.1_f32, sdh_y];
                let (d_sdh, _) = point_to_seg_dist(sdh_c, [x_b, 0.0], ray_end);
                if d_sdh < 7.0 && (sdh_c[0] - x_b) * dir_sign > 1.0 {
                    let s_sdh = ((sdh_c[0] - x_b).powi(2) + sdh_c[1].powi(2)).sqrt();
                    if include_rays && rays.is_empty() {
                        rays.push(RaySegment {
                            p0: [state.tx_x_mm, 0.0],
                            p1: [sdh_c[0] - 150.0, sdh_c[1]],
                            s0_mm: 0.0,
                            s1_mm: s_sdh,
                            is_center: true,
                            is_diffracted: false,
                        });
                    }
                    let amp_sdh = 72.0
                        * (-0.18 * d_sdh * d_sdh).exp()
                        * physical_distance_atten(state, s_sdh, 0.75)
                        * gf;
                    if amp_sdh > 1.5 {
                        echoes.push(make_material_echo(
                            state,
                            s_sdh,
                            amp_sdh,
                            [sdh_c[0] - 150.0, sdh_c[1]],
                            "V1 Ø1.5 SDH",
                            1.0,
                            false,
                        ));
                    }
                }

                if include_rays && rays.is_empty() {
                    let leg = (100.0 / vy.max(0.15)).min(170.0);
                    rays.push(RaySegment {
                        p0: [state.tx_x_mm, 0.0],
                        p1: [
                            (x_b + vx * leg - 150.0).clamp(-150.0, 150.0),
                            (vy * leg).min(100.0),
                        ],
                        s0_mm: 0.0,
                        s1_mm: leg,
                        is_center: true,
                        is_diffracted: false,
                    });
                }
            }
        }

        // =========================================================================
        // 2. EXACT ISO 7963 V2 MINIATURE BLOCK (75 x 43 x 12.5/20 mm)
        // Top scanning face: x in [-25..+50], y = 0. Concentric center O = (0, 0).
        // Left arc R25 -> tangent at (-12.24, 21.80) -> straight sloped bottom to (25.51, 43.0) -> Right arc R50!
        // Reference SDH hole (Ø5.0 or Ø1.5 mm) at (-2.5, 20.0)!
        // =========================================================================
        CalBlock::V2 => {
            let x0 = state.tx_x_mm.clamp(-23.0, 48.0);
            if state.is_compression_probe() {
                // Depth to sloped tangent bottom / arcs directly under x0
                let h = if x0 < -12.24 {
                    (25.0_f32 * 25.0 - x0 * x0).max(6.0).sqrt()
                } else if x0 <= 25.51 {
                    21.80 + (x0 - (-12.24)) * (21.20 / 37.75)
                } else {
                    (50.0_f32 * 50.0 - x0 * x0).max(8.0).sqrt()
                };
                if include_rays && gf > 0.0 {
                    rays.push(RaySegment {
                        p0: [x0, 0.0],
                        p1: [x0, h],
                        s0_mm: 0.0,
                        s1_mm: h,
                        is_center: true,
                        is_diffracted: false,
                    });
                }
                if gf > 0.0 {
                    // Only horizontal-ish or hole gives strong 0° echo; sloped bottom deflects!
                    if (x0 - (-2.5)).abs() < 4.5 {
                        let r_h = if state.v2_hole_5mm { 2.5 } else { 0.75 };
                        echoes.push(make_material_echo(
                            state,
                            20.0 - r_h,
                            78.0 * physical_distance_atten(state, 18.0, 0.65) * gf,
                            [-2.5, 20.0 - r_h],
                            "V2 Hole Top",
                            1.0,
                            false,
                        ));
                    } else {
                        echoes.push(make_material_echo(
                            state,
                            h,
                            28.0 * physical_distance_atten(state, h, 0.6) * gf,
                            [x0, h],
                            "V2 Sloped Bot",
                            1.0,
                            false,
                        ));
                    }
                }
            } else if gf > 0.0 {
                let rad = true_ang.to_radians();
                let vx = dir_sign * rad.sin();
                let vy = rad.cos();

                let r_pri = if state.probe_dir_right {
                    50.0_f32
                } else {
                    25.0_f32
                };
                let r_opp = if state.probe_dir_right {
                    25.0_f32
                } else {
                    50.0_f32
                };

                if let Some((t_arc, hit_arc)) =
                    ray_circle_hit([x0, 0.0], [vx, vy], [0.0, 0.0], r_pri)
                {
                    let on_valid_arc = if state.probe_dir_right {
                        hit_arc[0] >= 25.5 && hit_arc[1] <= 43.0 // Right R50 arc (above sharp vertex)
                    } else {
                        hit_arc[0] <= -12.2 && hit_arc[1] <= 21.9 // Left R25 arc (above tangent point)
                    };
                    if on_valid_arc {
                        if include_rays {
                            rays.push(RaySegment {
                                p0: [x0, 0.0],
                                p1: hit_arc,
                                s0_mm: 0.0,
                                s1_mm: t_arc,
                                is_center: true,
                                is_diffracted: false,
                            });
                            let opp_pt =
                                [-hit_arc[0] * (r_opp / r_pri), hit_arc[1] * (r_opp / r_pri)];
                            if opp_pt[1] <= 22.0 || !state.probe_dir_right {
                                rays.push(RaySegment {
                                    p0: [0.0, 0.0],
                                    p1: opp_pt,
                                    s0_mm: t_arc,
                                    s1_mm: t_arc + r_opp,
                                    is_center: false,
                                    is_diffracted: false,
                                });
                            }
                        }
                        let align = (-0.020 * x0 * x0).exp();
                        for k in 0..3 {
                            let s_true = t_arc + (r_pri + r_opp) * k as f32;
                            let amp = 95.0
                                * align
                                * 0.58_f32.powi(k)
                                * physical_distance_atten(state, s_true, 0.52)
                                * gf;
                            if amp > 1.5 {
                                echoes.push(make_material_echo(
                                    state,
                                    s_true,
                                    amp,
                                    hit_arc,
                                    if state.probe_dir_right {
                                        "V2 R50/125/200"
                                    } else {
                                        "V2 R25/100/175"
                                    },
                                    1.0,
                                    false,
                                ));
                            }
                        }
                    }
                }

                // SDH Hole at (-2.5, 20.0) — hit when aiming LEFT from top scale [35°..65°]!
                let hole = [-2.5_f32, 20.0_f32];
                let hole_r = if state.v2_hole_5mm { 2.5 } else { 0.75 };
                let (d_h, proj) = point_to_seg_dist(hole, [x0, 0.0], [x0 + vx * 85.0, vy * 85.0]);
                if d_h < hole_r + 4.0 && (hole[0] - x0) * dir_sign > 2.0 {
                    let s_hole =
                        (((proj[0] - x0).powi(2) + proj[1].powi(2)).sqrt() - hole_r).max(5.0);
                    if include_rays && rays.is_empty() {
                        rays.push(RaySegment {
                            p0: [x0, 0.0],
                            p1: hole,
                            s0_mm: 0.0,
                            s1_mm: s_hole,
                            is_center: true,
                            is_diffracted: false,
                        });
                    }
                    let size_k = if state.v2_hole_5mm { 1.0 } else { 0.68 };
                    let amp_h = 86.0
                        * size_k
                        * (-0.20 * d_h * d_h).exp()
                        * physical_distance_atten(state, s_hole, 0.72)
                        * gf;
                    if amp_h > 1.5 {
                        echoes.push(make_material_echo(
                            state,
                            s_hole,
                            amp_h,
                            hole,
                            "V2 Angle Hole",
                            1.0,
                            false,
                        ));
                    }
                }
            }
        }

        // =========================================================================
        // 3. ASME SECTION V ART 4 BASIC CALIBRATION BLOCK (T-434.2.1)
        // =========================================================================
        CalBlock::Asme => {
            let wt = state.wall_thickness_mm.clamp(10.0, 60.0);
            let x0 = state.tx_x_mm.clamp(-115.0, 115.0);
            let sdh_dia = if wt <= 25.4 {
                2.4
            } else if wt <= 50.8 {
                3.2
            } else {
                4.8
            };
            let sdh_size_fac = (sdh_dia / 2.4_f32).sqrt();

            if state.is_compression_probe() {
                if include_rays && gf > 0.0 {
                    rays.push(RaySegment {
                        p0: [x0, 0.0],
                        p1: [x0, wt],
                        s0_mm: 0.0,
                        s1_mm: wt,
                        is_center: true,
                        is_diffracted: false,
                    });
                }
                if gf > 0.0 {
                    for &(hx, frac, lbl) in &[
                        (-25.0_f32, 0.25_f32, "1/4T SDH"),
                        (0.0, 0.50, "1/2T SDH"),
                        (25.0, 0.75, "3/4T SDH"),
                    ] {
                        let dx = (x0 - hx).abs();
                        if dx < 5.5 {
                            let d_sdh = wt * frac - sdh_dia * 0.5;
                            let amp = 82.0
                                * sdh_size_fac
                                * (-0.15 * dx * dx).exp()
                                * physical_distance_atten(state, d_sdh, 0.75)
                                * gf;
                            echoes.push(make_material_echo(
                                state,
                                d_sdh,
                                amp,
                                [hx, wt * frac],
                                lbl,
                                1.0,
                                false,
                            ));
                        }
                    }
                    for m in 1..=4 {
                        let s_true = wt * m as f32;
                        echoes.push(make_material_echo(
                            state,
                            s_true,
                            95.0 * physical_distance_atten(state, s_true, 0.45)
                                * 0.72_f32.powi(m - 1)
                                * gf,
                            [x0, wt],
                            "ASME Backwall",
                            1.0,
                            false,
                        ));
                    }
                }
            } else if gf > 0.0 {
                let rad = true_ang.to_radians();
                let vx = dir_sign * rad.sin();
                let vy = rad.cos().max(0.18);
                let leg1_s = wt / vy;
                let p1 = [x0 + vx * leg1_s, wt];
                let p2 = [p1[0] + vx * leg1_s, 0.0];
                let p3 = [p2[0] + vx * leg1_s, wt];

                if include_rays {
                    rays.push(RaySegment {
                        p0: [x0, 0.0],
                        p1,
                        s0_mm: 0.0,
                        s1_mm: leg1_s,
                        is_center: true,
                        is_diffracted: false,
                    });
                    rays.push(RaySegment {
                        p0: p1,
                        p1: p2,
                        s0_mm: leg1_s,
                        s1_mm: leg1_s * 2.0,
                        is_center: true,
                        is_diffracted: false,
                    });
                    rays.push(RaySegment {
                        p0: p2,
                        p1: p3,
                        s0_mm: leg1_s * 2.0,
                        s1_mm: leg1_s * 3.0,
                        is_center: false,
                        is_diffracted: false,
                    });
                }

                let sdhs = [
                    ([-25.0_f32, wt * 0.25], "1/4T SDH"),
                    ([0.0_f32, wt * 0.50], "1/2T SDH"),
                    ([25.0_f32, wt * 0.75], "3/4T SDH"),
                ];
                let legs = [
                    ([x0, 0.0], p1, 0.0_f32),
                    (p1, p2, leg1_s),
                    (p2, p3, leg1_s * 2.0),
                ];
                for &(hole, lbl) in &sdhs {
                    for &(la, lb, s_base) in &legs {
                        let (d, proj) = point_to_seg_dist(hole, la, lb);
                        let seg_dist =
                            ((proj[0] - la[0]).powi(2) + (proj[1] - la[1]).powi(2)).sqrt();
                        let s_true = (s_base + seg_dist - sdh_dia * 0.5).max(4.0);
                        let beam_w = 2.6 + s_true * half_spread.to_radians();
                        if d < beam_w {
                            let profile = (-2.1 * (d / beam_w).powi(2)).exp();
                            let amp = 92.0
                                * sdh_size_fac
                                * profile
                                * physical_distance_atten(state, s_true, 0.75)
                                * gf;
                            if amp > 1.2 {
                                echoes.push(make_material_echo(
                                    state, s_true, amp, hole, lbl, 1.0, false,
                                ));
                            }
                        }
                    }
                }

                // 2%T ID & OD EDM Corner-Trap Notches
                let id_err = (p1[0] - (-70.0)).abs();
                if id_err < 5.5 {
                    let amp = 84.0
                        * (-0.16 * id_err * id_err).exp()
                        * physical_distance_atten(state, leg1_s, 0.7)
                        * gf;
                    echoes.push(make_material_echo(
                        state,
                        leg1_s,
                        amp,
                        [-70.0, wt],
                        "ID 2%T Notch",
                        1.0,
                        false,
                    ));
                }
                let od_err = (p2[0] - 70.0).abs();
                if od_err < 6.0 {
                    let amp = 78.0
                        * (-0.14 * od_err * od_err).exp()
                        * physical_distance_atten(state, leg1_s * 2.0, 0.7)
                        * gf;
                    echoes.push(make_material_echo(
                        state,
                        leg1_s * 2.0,
                        amp,
                        [70.0, 0.0],
                        "OD 2%T Notch",
                        1.0,
                        false,
                    ));
                }
            }
        }

        // =========================================================================
        // 4. 5-STEP STEEL CALIBRATION WEDGE (5, 10, 15, 20, 25 mm)
        // =========================================================================
        CalBlock::StepWedge => {
            let x0 = state.tx_x_mm.clamp(-95.0, 95.0);
            let step_idx = (((x0 + 100.0) / 40.0).floor() as i32).clamp(0, 4);
            let thick = (step_idx + 1) as f32 * 5.0;
            if include_rays && gf > 0.0 {
                rays.push(RaySegment {
                    p0: [x0, 0.0],
                    p1: [x0, thick],
                    s0_mm: 0.0,
                    s1_mm: thick,
                    is_center: true,
                    is_diffracted: false,
                });
            }
            if gf > 0.0 {
                for m in 1..=8 {
                    let s_true = thick * m as f32;
                    let amp = 96.0
                        * physical_distance_atten(state, s_true, 0.42)
                        * 0.74_f32.powi(m - 1)
                        * gf;
                    if amp > 1.2 {
                        echoes.push(make_material_echo(
                            state,
                            s_true,
                            amp,
                            [x0, thick],
                            "Step Backwall",
                            1.0,
                            false,
                        ));
                    }
                }
            }
        }

        // =========================================================================
        // 5. CORROSION & PITTING STEP BLOCK (with Coating, Erosion Bowl, FBH & Pitting!)
        // =========================================================================
        CalBlock::CorrosionBlock => {
            let x0 = state.tx_x_mm.clamp(-105.0, 105.0);
            let (bw_mm, fbh_opt, is_pitted) = corrosion_block_profile_at(x0);
            if include_rays && gf > 0.0 {
                rays.push(RaySegment {
                    p0: [x0, 0.0],
                    p1: [x0, bw_mm],
                    s0_mm: 0.0,
                    s1_mm: bw_mm,
                    is_center: true,
                    is_diffracted: false,
                });
            }
            if gf > 0.0 {
                let mut bw_shadow = 1.0_f32;
                if let Some((fbh_d, fbh_dia, lbl)) = fbh_opt {
                    let cx = if x0 < 25.0 { 12.0 } else { 38.0 };
                    let dx = (x0 - cx).abs();
                    let beam_r = (state.crystal_dia_mm * 0.5).max(3.0);
                    let overlap = (-0.5 * (dx / (beam_r * 0.65)).powi(2)).exp();
                    // DGS FBH law: proportional to area (dia^2) and 1/S^2
                    let area_fac = (fbh_dia / 5.0).powi(2).clamp(0.18, 1.1);
                    let amp_fbh =
                        92.0 * area_fac * overlap * physical_distance_atten(state, fbh_d, 1.0) * gf;
                    if amp_fbh > 1.2 {
                        echoes.push(make_material_echo(
                            state,
                            fbh_d,
                            amp_fbh,
                            [cx, fbh_d],
                            lbl,
                            1.0,
                            true,
                        ));
                    }
                    bw_shadow = (1.0 - 0.65 * overlap).clamp(0.25, 1.0);
                }

                if is_pitted {
                    // Rough pitting scatters specular backwall (-10 dB) and produces split early pit echoes!
                    let pit_d = (bw_mm - 1.3).max(4.0);
                    let pit_amp = 46.0 * physical_distance_atten(state, pit_d, 0.85) * gf;
                    echoes.push(make_material_echo(
                        state,
                        pit_d,
                        pit_amp,
                        [x0, pit_d],
                        "ID Pit Scatter",
                        1.0,
                        true,
                    ));
                    echoes.push(make_material_echo(
                        state,
                        bw_mm,
                        38.0 * physical_distance_atten(state, bw_mm, 0.6) * gf,
                        [x0, bw_mm],
                        "Pitted BW",
                        1.0,
                        true,
                    ));
                } else {
                    for m in 1..=6 {
                        let s_true = bw_mm * m as f32;
                        let amp = 95.0
                            * bw_shadow
                            * physical_distance_atten(state, s_true, 0.45)
                            * 0.72_f32.powi(m - 1)
                            * gf;
                        if amp > 1.2 {
                            // CRITICAL PHYSICS: Every multiple B1, B2, B3 traverses the top coating ONLY ONCE (round-trip)
                            // while reverberating m times inside the steel wall -> so t(B2) - t(B1) = exact steel thickness!
                            echoes.push(make_material_echo(
                                state,
                                s_true,
                                amp,
                                [x0, bw_mm],
                                "Corr Backwall",
                                1.0,
                                true,
                            ));
                        }
                    }
                }
            }
        }
        CalBlock::None => {}
    }

    build_realistic_ut_frame(state, rays, echoes, false)
}

fn simulate_weld_or_pipe(state: &SimState, scan_pos_mm: f32, include_rays: bool) -> SimFrame {
    let wt = state.wall_thickness_mm.max(2.5);
    let circ = state.pipe_circumference_mm();
    let true_ang = state.true_beam_angle_deg();
    let dir_sign = if state.probe_dir_right {
        1.0_f32
    } else {
        -1.0_f32
    };
    let half_spread = state.beam_half_angle_deg();
    let gf = specimen_gain_and_coupling_factor(state);
    let max_skips = state.num_skips.clamp(1, 4) as usize;
    let has_weld = state.specimen_3d.has_weld();

    let mut rays = Vec::new();
    let mut echoes = Vec::new();
    add_internal_shoe_echoes(state, &mut echoes);

    let circ_footprint = (state.crystal_dia_mm * 0.85).max(4.0);
    let active_defects: Vec<&Defect> = state
        .defects
        .iter()
        .filter(|d| d.circumferential_weight(scan_pos_mm, circ, circ_footprint) > 0.001)
        .collect();

    if state.is_compression_probe() {
        let x0 = state.tx_x_mm;
        let elbow_wt_mod = match state.specimen_3d {
            Specimen3D::Elbow90 => 1.0 - 0.08 * (scan_pos_mm / circ * TAU).cos(),
            Specimen3D::Elbow45 => 1.0 - 0.05 * (scan_pos_mm / circ * TAU).cos(),
            _ => 1.0,
        };
        let age_loss = state.advanced.corrosion_years.max(0.0)
            * state.advanced.corrosion_rate_mm_year.max(0.0);
        let mut local_wt = (wt * elbow_wt_mod - age_loss).max(2.0);
        if state.root_corrosion && x0.abs() < 18.0 {
            local_wt -= (wt * 0.22) * (1.0 - (x0.abs() / 18.0));
        }

        let mut shadowed = false;
        let mut pit_scatter = false;
        let beam_r = (state.crystal_dia_mm * 0.5).max(3.0);

        for def in &active_defects {
            let circ_weight = def.circumferential_weight(scan_pos_mm, circ, circ_footprint);
            for &(a, b) in &def.segments {
                let min_x = a[0].min(b[0]) - beam_r * 0.75;
                let max_x = a[0].max(b[0]) + beam_r * 0.75;
                if x0 >= min_x && x0 <= max_x {
                    match def.kind {
                        DefectKind::GeneralWallLoss => {
                            let span = (a[0] - b[0]).abs().max(8.0) * 0.5;
                            let cx = 0.5 * (a[0] + b[0]);
                            let u = ((x0 - cx).abs() / span).clamp(0.0, 1.0);
                            local_wt = (local_wt - def.size_mm * (1.0 - u * u)).max(2.0);
                        }
                        DefectKind::CorrosionPitting => {
                            pit_scatter = true;
                            let pit_d = a[1].min(b[1]).clamp(2.0, local_wt - 0.5);
                            if gf > 0.0 {
                                echoes.push(make_material_echo(
                                    state,
                                    pit_d,
                                    48.0 * def.reflectivity
                                        * circ_weight
                                        * physical_distance_atten(state, pit_d, 0.85)
                                        * gf,
                                    [x0, pit_d],
                                    "Pitting",
                                    1.0,
                                    true,
                                ));
                            }
                        }
                        DefectKind::FlatBottomHole => {
                            let fbh_d = a[1].min(b[1]).clamp(2.0, local_wt - 0.5);
                            let area_fac = (def.size_mm / 4.5).powi(2).clamp(0.18, 1.2);
                            if gf > 0.0 {
                                echoes.push(make_material_echo(
                                    state,
                                    fbh_d,
                                    88.0 * area_fac
                                        * def.reflectivity
                                        * circ_weight
                                        * physical_distance_atten(state, fbh_d, 1.0)
                                        * gf,
                                    [x0, fbh_d],
                                    "FBH",
                                    1.0,
                                    true,
                                ));
                            }
                            shadowed = true;
                        }
                        DefectKind::Lamination => {
                            let depth = 0.5 * (a[1] + b[1]);
                            shadowed = true;
                            if gf > 0.0 {
                                let amp = 92.0
                                    * def.reflectivity
                                    * circ_weight
                                    * physical_distance_atten(state, depth, 0.48)
                                    * gf;
                                for k in 1..=4 {
                                    echoes.push(make_material_echo(
                                        state,
                                        depth * k as f32,
                                        amp * 0.65_f32.powi(k - 1),
                                        [x0, depth],
                                        "Lamination",
                                        1.0,
                                        true,
                                    ));
                                }
                            }
                        }
                        _ => {
                            let depth = 0.5 * (a[1] + b[1]);
                            if gf > 0.0 {
                                let amp = 68.0
                                    * def.reflectivity
                                    * circ_weight
                                    * physical_distance_atten(state, depth, 0.75)
                                    * gf;
                                echoes.push(make_material_echo(
                                    state,
                                    depth,
                                    amp,
                                    [x0, depth],
                                    def.kind.label(),
                                    1.0,
                                    true,
                                ));
                            }
                        }
                    }
                }
            }
        }

        if include_rays && gf > 0.0 {
            rays.push(RaySegment {
                p0: [x0, 0.0],
                p1: [x0, local_wt],
                s0_mm: 0.0,
                s1_mm: local_wt,
                is_center: true,
                is_diffracted: false,
            });
            let spread_dx = local_wt * half_spread.to_radians().tan();
            rays.push(RaySegment {
                p0: [x0 - beam_r * 0.6, 0.0],
                p1: [x0 - beam_r * 0.6 - spread_dx, local_wt],
                s0_mm: 0.0,
                s1_mm: local_wt,
                is_center: false,
                is_diffracted: false,
            });
            rays.push(RaySegment {
                p0: [x0 + beam_r * 0.6, 0.0],
                p1: [x0 + beam_r * 0.6 + spread_dx, local_wt],
                s0_mm: 0.0,
                s1_mm: local_wt,
                is_center: false,
                is_diffracted: false,
            });
        }

        if gf > 0.0 {
            let bw_atten = if shadowed {
                0.22
            } else if pit_scatter {
                0.38
            } else {
                1.0
            };
            for m in 1..=6 {
                let s_true = local_wt * m as f32;
                let amp = 96.0
                    * bw_atten
                    * physical_distance_atten(state, s_true, 0.45)
                    * 0.70_f32.powi(m - 1)
                    * gf;
                if amp > 1.2 {
                    echoes.push(make_material_echo(
                        state,
                        s_true,
                        amp,
                        [x0, local_wt],
                        "Backwall",
                        1.0,
                        true,
                    ));
                }
            }
        }
    } else if gf > 0.0 {
        let num_fan = 9_i32;
        for fi in -num_fan..=num_fan {
            let frac = fi as f32 / num_fan as f32;
            let ray_angle = (true_ang + frac * half_spread).clamp(12.0, 85.0);
            let beam_weight = (-2.2 * frac * frac).exp();
            let rad = ray_angle.to_radians();
            let vx = dir_sign * rad.sin();
            let mut vy = rad.cos();

            let mut cur = [state.tx_x_mm, 0.0_f32];
            let mut s_acc = 0.0_f32;
            let is_center = fi == 0;
            let show_this_ray = include_rays && (fi == 0 || fi == -num_fan || fi == num_fan);

            for skip in 0..max_skips {
                let target_y = if vy > 0.0 { wt } else { 0.0 };
                let leg_s = ((target_y - cur[1]) / vy).abs();
                let next = [cur[0] + vx * leg_s, target_y];

                if show_this_ray {
                    rays.push(RaySegment {
                        p0: cur,
                        p1: next,
                        s0_mm: s_acc,
                        s1_mm: s_acc + leg_s,
                        is_center,
                        is_diffracted: false,
                    });
                }

                let seg_vec = [next[0] - cur[0], next[1] - cur[1]];
                for def in &active_defects {
                    let circ_weight = def.circumferential_weight(scan_pos_mm, circ, circ_footprint);
                    if matches!(def.kind, DefectKind::SideDrilledHole) {
                        let c = def.center_xy();
                        let (d, proj) = point_to_seg_dist(c, cur, next);
                        let r_sdh = (def.size_mm * 0.5).max(0.8);
                        if d <= r_sdh + 1.2 {
                            let sp = s_acc
                                + ((proj[0] - cur[0]).powi(2) + (proj[1] - cur[1]).powi(2)).sqrt()
                                - r_sdh;
                            let size_fac = (def.size_mm / 2.4).sqrt();
                            let amp = 90.0
                                * size_fac
                                * circ_weight
                                * beam_weight
                                * (-0.8 * d * d).exp()
                                * physical_distance_atten(state, sp, 0.75)
                                * gf;
                            if amp > 1.5 {
                                echoes.push(make_material_echo(
                                    state,
                                    sp,
                                    amp,
                                    c,
                                    "Artificial SDH",
                                    1.0,
                                    false,
                                ));
                            }
                        }
                        continue;
                    }

                    for &(da, db) in &def.segments {
                        let dvec = [db[0] - da[0], db[1] - da[1]];
                        let interaction = if let Some((t, _u)) =
                            seg_intersect(cur, seg_vec, da, dvec)
                        {
                            Some((
                                t,
                                [cur[0] + t * seg_vec[0], cur[1] + t * seg_vec[1]],
                                1.0_f32,
                            ))
                        } else {
                            let center = [0.5 * (da[0] + db[0]), 0.5 * (da[1] + db[1])];
                            let (miss, projected) = point_to_seg_dist(center, cur, next);
                            let beam_radius = (state.crystal_dia_mm * 0.10
                                + leg_s * half_spread.to_radians().tan() * 0.20)
                                .max(0.8);
                            if miss <= beam_radius * 2.2 {
                                let denom = seg_vec[0] * seg_vec[0] + seg_vec[1] * seg_vec[1];
                                let t = if denom > 0.001 {
                                    (((projected[0] - cur[0]) * seg_vec[0]
                                        + (projected[1] - cur[1]) * seg_vec[1])
                                        / denom)
                                        .clamp(0.0, 1.0)
                                } else {
                                    0.0
                                };
                                let response = 0.45 * (-1.6 * (miss / beam_radius).powi(2)).exp();
                                Some((t, center, response))
                            } else {
                                None
                            }
                        };
                        if let Some((t, hit, axial_response)) = interaction {
                            let sp = s_acc + t * leg_s;
                            let dlen = (dvec[0] * dvec[0] + dvec[1] * dvec[1]).sqrt().max(0.1);
                            let nx = -dvec[1] / dlen;
                            let ny = dvec[0] / dlen;
                            let cos_inc = (vx * nx + vy * ny).abs();
                            // Corner-trap boost for surface-breaking RootCrack / ToeCrack / RootIncompletePen!
                            let corner_boost = match def.kind {
                                DefectKind::RootCrack
                                | DefectKind::RootIncompletePen
                                | DefectKind::ToeCrack => 1.25,
                                _ => 1.0,
                            };
                            let (ang_fac, exp_spread) = match def.kind {
                                DefectKind::VolumetricPorosity | DefectKind::CorrosionPitting => {
                                    (0.55 + 0.22 * cos_inc, 1.10)
                                }
                                DefectKind::SlagInclusion => (0.64 + 0.25 * cos_inc, 0.88),
                                _ => (0.16 + 0.90 * cos_inc.powf(3.0), 0.75),
                            };
                            let mut path_true = sp;
                            let mut mode_mult = 1.0_f32;
                            if state.probe_mode == ProbeMode::TandemPitchCatch {
                                let rx_dist = ((hit[0] - state.rx_x_mm).abs()
                                    - (wt - hit[1]) * rad.tan())
                                .abs();
                                mode_mult = (-0.012 * rx_dist * rx_dist).exp();
                                let leg_rx = ((state.rx_x_mm - hit[0]).powi(2)
                                    + (2.0 * wt - hit[1]).powi(2))
                                .sqrt();
                                path_true = 0.5 * (sp + leg_rx);
                            } else if state.probe_mode == ProbeMode::ThroughTransmission {
                                mode_mult = 0.25;
                            }
                            let amp = 96.0
                                * corner_boost
                                * def.reflectivity
                                * circ_weight
                                * ang_fac
                                * beam_weight
                                * axial_response
                                * physical_distance_atten(state, path_true, exp_spread)
                                * mode_mult
                                * gf;
                            if amp > 1.5 {
                                echoes.push(make_material_echo(
                                    state,
                                    path_true,
                                    amp,
                                    hit,
                                    def.kind.label(),
                                    1.0,
                                    false,
                                ));
                            }
                        }
                    }
                }

                if has_weld && vy > 0.0 && !state.flush_root {
                    let root_dist = (next[0] - state.misalignment_mm * 0.5).abs();
                    if root_dist < 4.2 && skip == 0 {
                        let root_shape = (1.0 - root_dist / 4.2).powf(1.5);
                        let corr_boost = if state.root_corrosion { 1.25 } else { 1.0 };
                        let sp = s_acc + leg_s;
                        let amp = 52.0
                            * root_shape
                            * corr_boost
                            * beam_weight
                            * physical_distance_atten(state, sp, 0.7)
                            * gf;
                        if amp > 2.0 {
                            echoes.push(make_material_echo(
                                state, sp, amp, next, "Root Geo", 1.0, false,
                            ));
                        }
                    }
                }

                if has_weld && vy < 0.0 && !state.flush_cap {
                    let cap_half = 6.0 + wt * 0.15;
                    let cap_toe_dist = (next[0].abs() - cap_half * 0.85).abs();
                    if cap_toe_dist < 3.5 {
                        let cap_shape = (1.0 - cap_toe_dist / 3.5).powf(1.4);
                        let damp_mult = if state.damp_cap {
                            10.0_f32.powf(-18.0 / 20.0)
                        } else {
                            1.0
                        };
                        let sp = s_acc + leg_s;
                        let amp = 48.0
                            * cap_shape
                            * damp_mult
                            * beam_weight
                            * physical_distance_atten(state, sp, 0.7)
                            * gf;
                        if amp > 2.0 {
                            echoes.push(make_material_echo(
                                state, sp, amp, next, "Cap Geo", 1.0, false,
                            ));
                        }
                    }
                }

                s_acc += leg_s;
                cur = next;
                vy = -vy;
                if cur[0].abs() > RULER_HALF_SPAN_MM + 45.0 {
                    break;
                }
            }
        }
    }

    add_advanced_material_echoes(state, &active_defects, &mut echoes, gf, scan_pos_mm);
    build_realistic_ut_frame(state, rays, echoes, false)
}

fn simulate_tofd(state: &SimState, scan_pos_mm: f32, include_rays: bool) -> SimFrame {
    let wt = state.wall_thickness_mm.max(5.0);
    let circ = state.pipe_circumference_mm();
    let x_tx = state.tx_x_mm.min(state.rx_x_mm);
    let x_rx = state.tx_x_mm.max(state.rx_x_mm);
    let pcs = (x_rx - x_tx).abs().max(4.0);
    let gf = specimen_gain_and_coupling_factor(state);
    let mat = state.active_material();

    let mut rays = Vec::new();
    let mut echoes = Vec::new();
    let circ_footprint = (state.crystal_dia_mm * 1.2).max(6.0);
    let active_defects: Vec<&Defect> = state
        .defects
        .iter()
        .filter(|d| d.circumferential_weight(scan_pos_mm, circ, circ_footprint) > 0.001)
        .collect();

    let make_tofd_echo =
        |path_total_mm: f32, v_ms: f32, amp: f32, pt: [f32; 2], lbl: &'static str, pol: f32| {
            let t_us = (1000.0 * path_total_mm) / v_ms;
            let disp_s = t_us * (mat.v_long_ms() / 2000.0);
            EchoHit {
                arrival_time_us: t_us,
                sound_path_mm: disp_s,
                amp_pct: amp.clamp(0.0, 110.0),
                depth_mm: pt[1],
                surface_dist_mm: pcs,
                hit_point: pt,
                label: lbl,
                polarity: pol,
            }
        };

    if gf > 0.0 {
        if include_rays {
            rays.push(RaySegment {
                p0: [x_tx, 0.5],
                p1: [x_rx, 0.5],
                s0_mm: 0.0,
                s1_mm: pcs,
                is_center: true,
                is_diffracted: false,
            });
        }
        echoes.push(make_tofd_echo(
            pcs,
            mat.v_long_ms(),
            48.0 * gf,
            [0.5 * (x_tx + x_rx), 0.0],
            "Lateral Wave",
            1.0,
        ));

        let bw_path = (pcs * pcs + (2.0 * wt).powi(2)).sqrt();
        let bw_mid = [0.5 * (x_tx + x_rx), wt];
        if include_rays {
            rays.push(RaySegment {
                p0: [x_tx, 0.0],
                p1: bw_mid,
                s0_mm: 0.0,
                s1_mm: bw_path * 0.5,
                is_center: false,
                is_diffracted: false,
            });
            rays.push(RaySegment {
                p0: bw_mid,
                p1: [x_rx, 0.0],
                s0_mm: bw_path * 0.5,
                s1_mm: bw_path,
                is_center: false,
                is_diffracted: false,
            });
        }
        echoes.push(make_tofd_echo(
            bw_path,
            mat.v_long_ms(),
            84.0 * gf,
            bw_mid,
            "Backwall (L)",
            -1.0,
        ));
        echoes.push(make_tofd_echo(
            bw_path,
            mat.v_shear_ms(),
            36.0 * gf,
            bw_mid,
            "Backwall (S)",
            1.0,
        ));

        for def in &active_defects {
            let circ_weight = def.circumferential_weight(scan_pos_mm, circ, circ_footprint);
            if let Some((top, bot)) = def.vertical_tips() {
                let p_top = ((top[0] - x_tx).powi(2) + top[1].powi(2)).sqrt()
                    + ((x_rx - top[0]).powi(2) + top[1].powi(2)).sqrt();
                if include_rays {
                    rays.push(RaySegment {
                        p0: [x_tx, 0.0],
                        p1: top,
                        s0_mm: 0.0,
                        s1_mm: p_top * 0.5,
                        is_center: true,
                        is_diffracted: true,
                    });
                    rays.push(RaySegment {
                        p0: top,
                        p1: [x_rx, 0.0],
                        s0_mm: p_top * 0.5,
                        s1_mm: p_top,
                        is_center: true,
                        is_diffracted: true,
                    });
                }
                echoes.push(make_tofd_echo(
                    p_top,
                    mat.v_long_ms(),
                    46.0 * def.reflectivity * circ_weight * gf,
                    top,
                    "Upper Tip",
                    -1.0,
                ));
                if (bot[1] - top[1]).abs() >= 1.8 {
                    let p_bot = ((bot[0] - x_tx).powi(2) + bot[1].powi(2)).sqrt()
                        + ((x_rx - bot[0]).powi(2) + bot[1].powi(2)).sqrt();
                    echoes.push(make_tofd_echo(
                        p_bot,
                        mat.v_long_ms(),
                        42.0 * def.reflectivity * circ_weight * gf,
                        bot,
                        "Lower Tip",
                        1.0,
                    ));
                }
            }
        }
    }

    build_realistic_ut_frame(state, rays, echoes, true)
}

fn simulate_tky(state: &SimState, include_rays: bool) -> SimFrame {
    let wt = state.wall_thickness_mm.max(10.0) * state.tky_scale;
    let rad = state.true_beam_angle_deg().max(35.0).to_radians();
    let gf = specimen_gain_and_coupling_factor(state);
    let mut rays = Vec::new();
    let mut echoes = Vec::new();
    add_internal_shoe_echoes(state, &mut echoes);

    if gf > 0.0 {
        let leg = wt / rad.cos().max(0.2);
        let root_dist_err = (state.tky_probe_t - 0.58).abs();
        let corner_amp = 92.0 * (-22.0 * root_dist_err * root_dist_err).exp() * gf;

        if include_rays {
            let dir = if state.probe_dir_right { 1.0 } else { -1.0 };
            let mut p = [0.0_f32, 0.0_f32];
            let mut vy = rad.cos();
            let vx = dir * rad.sin();
            let mut s = 0.0;
            for _ in 0..state.num_skips.clamp(1, 4) {
                let ny = if vy > 0.0 { wt } else { 0.0 };
                let dl = ((ny - p[1]) / vy).abs();
                let np = [p[0] + vx * dl, ny];
                rays.push(RaySegment {
                    p0: p,
                    p1: np,
                    s0_mm: s,
                    s1_mm: s + dl,
                    is_center: true,
                    is_diffracted: false,
                });
                s += dl;
                p = np;
                vy = -vy;
            }
        }

        echoes.push(make_material_echo(
            state,
            leg,
            corner_amp,
            [leg * rad.sin(), wt],
            "Brace Root",
            1.0,
            false,
        ));
        echoes.push(make_material_echo(
            state,
            leg * 2.0,
            corner_amp * 0.52,
            [leg * 2.0 * rad.sin(), 0.0],
            "Chord Bounce",
            1.0,
            false,
        ));
    }
    build_realistic_ut_frame(state, rays, echoes, false)
}

/// Fast deterministic pseudo-random hash in `[-1.0, 1.0]` for realistic live electronic & grain noise
#[inline]
fn fast_hash_signed(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x as f32 / (u32::MAX as f32)) * 2.0 - 1.0
}

/// 6x Sub-Pixel Supersampled Live RF Synthesizer!
/// Reproduces authentic EPOCH XT multi-peaked rectified RF wave packets, damping ringdown tails,
/// receiver filter band shaping, TCG, live PRF baseline grass, and hand-coupling shimmer!
fn build_realistic_ut_frame(
    state: &SimState,
    rays: Vec<RaySegment>,
    echoes: Vec<EchoHit>,
    force_rf: bool,
) -> SimFrame {
    let mut waveform = vec![0.0_f32; ASCAN_SAMPLES];
    let is_rf = force_rf || state.rectify_mode == RectifyMode::Rf;

    // Effective display window (supports EPOCH XT `ZOOM` on Gate 1!)
    let (delay_mm, range_mm) = if state.zoom_gate1 && state.amp_gate.enabled {
        (state.amp_gate.start_mm, state.amp_gate.width_mm.max(5.0))
    } else {
        (state.x_shift_mm, state.range_mm.max(5.0))
    };

    let freq_mhz = state.frequency_mhz.clamp(0.5, 15.0);
    // Number of ringing cycles determined by probe bandwidth AND EPOCH XT Pulser Damping (50..400 Ω)!
    let damp_mult = match state.damping_ohm {
        0..=55 => 0.72,
        56..=90 => 0.88,
        91..=220 => 1.15,
        _ => 1.65,
    };
    let bw_frac = (state.probe_bandwidth_pct / 100.0).clamp(0.30, 0.90);
    let ring_cycles = (1.6 / bw_frac) * damp_mult; // ~1.9 cycles crisp to ~5.0 cycles ringing!
    let tau_rise_us = (0.55 / freq_mhz).max(0.05);
    let tau_decay_us = (ring_cycles / (2.2 * freq_mhz)).max(0.11);

    let v_ref = state.active_material().v_long_ms();
    let t_start_us = if force_rf {
        delay_mm * (2000.0 / v_ref)
    } else {
        state.display_mm_to_time_us(delay_mm)
    };
    let t_end_us = if force_rf {
        (delay_mm + range_mm) * (2000.0 / v_ref)
    } else {
        state.display_mm_to_time_us(delay_mm + range_mm)
    };
    let dt_span_us = (t_end_us - t_start_us).max(0.5);

    // Live PRF frame tick & subtle hand-coupling micro-vibration!
    let prf = state.prf_hz.max(10) as f64;
    let prf_tick = (state.live_time_s * prf).floor() as u32;
    let hand_shimmer = if state.couplant == CouplantType::NoneAir {
        1.0
    } else {
        let lt = state.live_time_s as f32;
        1.0 + 0.018 * (lt * 5.7).sin()
            + 0.011 * (lt * 13.3 + 1.1).cos()
            + 0.008 * fast_hash_signed(prf_tick.wrapping_add(77))
    };
    let phase_jitter = 0.09 * (state.live_time_s as f32 * 9.1).sin();

    // Main Bang (Initial Pulse at t = 0 µs): Dual-element acoustic barrier suppresses Main Bang;
    // Dry/uncoupled single-crystal probe rings ~35% longer at t = 0!
    let main_bang_amp =
        if state.wedge_shoe.is_dual_tr() || state.probe_mode == ProbeMode::DualElement {
            7.5
        } else {
            112.0
        };
    let mb_decay = if state.couplant == CouplantType::NoneAir {
        tau_decay_us * 2.4
    } else {
        tau_decay_us * 1.45
    };

    // Microstructural grain grass + thermal electronic noise floor
    let mat = state.active_material();
    let (_, filter_grass_mult) = state.filter_band.response_at(freq_mhz);
    let gain_lin_noise = 10.0_f32.powf((state.gain_db - 44.0) / 20.0);
    let elec_noise_amp = (0.32 + 0.55 * gain_lin_noise).min(8.5) * filter_grass_mult;
    let grain_coupled = if state.couplant == CouplantType::NoneAir {
        0.0
    } else {
        1.0
    };
    let grain_grass_amp = (mat.grain_noise_factor()
        * (freq_mhz / 4.0).powf(1.5)
        * gain_lin_noise
        * 1.35
        * filter_grass_mult
        * grain_coupled)
        .min(26.0);

    // Pre-filter echoes within visible time window for ultra-fast inner loop
    let win_margin_us = (tau_decay_us * 8.0).max(2.0);
    let vis_echoes: Vec<&EchoHit> = echoes
        .iter()
        .filter(|e| {
            e.amp_pct > 0.25
                && e.arrival_time_us >= t_start_us - win_margin_us
                && e.arrival_time_us <= t_end_us + win_margin_us
        })
        .collect();

    // 6x supersampling per horizontal A-scan column captures real 100 MHz digitizer peak-detect behavior!
    let sub_steps = 6_usize;
    let pos_seed = ((state.tx_x_mm * 37.0) as i32 as u32)
        .wrapping_mul(2654435761)
        .wrapping_add(((state.scan_pos_mm * 19.0) as i32 as u32).wrapping_mul(3266489917));

    for (i, sample) in waveform.iter_mut().enumerate() {
        let f0 = i as f32 / ASCAN_SAMPLES as f32;
        let f1 = (i + 1) as f32 / ASCAN_SAMPLES as f32;
        let mut best_rect = 0.0_f32;
        let mut best_rf = 0.0_f32;

        for sub in 0..sub_steps {
            let frac = f0 + (sub as f32 + 0.5) / (sub_steps as f32) * (f1 - f0);
            let t_us = t_start_us + frac * dt_span_us;
            let s_disp = delay_mm + frac * range_mm;
            let mut rf_val = 0.0_f32;

            // 1. Main Bang excitation + ringdown at t >= -0.1 µs
            if !force_rf && t_us > -tau_rise_us && t_us < mb_decay * 7.5 {
                let u = (t_us + tau_rise_us).max(0.0);
                let env = (u / tau_rise_us).min(1.25) * (-t_us.max(0.0) / mb_decay).exp();
                rf_val += main_bang_amp * env * (TAU * freq_mhz * t_us).cos();
            }

            // 2. Superpose physical ultrasonic echoes as realistic asymmetric damped RF wavelets!
            for e in &vis_echoes {
                let dt = t_us - e.arrival_time_us + tau_rise_us * 0.85;
                if dt > 0.0 && dt < tau_decay_us * 7.2 {
                    let rise = (dt / tau_rise_us).min(1.0);
                    let env = rise
                        * rise
                        * (-(dt - tau_rise_us * 0.7).max(0.0) / tau_decay_us).exp()
                        * 1.16;
                    let carrier =
                        (TAU * freq_mhz * (t_us - e.arrival_time_us) + phase_jitter).cos();
                    rf_val += e.amp_pct * hand_shimmer * e.polarity * env * carrier;
                }
            }

            // 3. Stationary microstructural grain backscatter ("grass", tied to material position + time)
            //    PLUS live flickering receiver thermal noise (changes every PRF pulse!)
            if t_us > state.true_wedge_delay_us() + 0.3 && grain_grass_amp > 0.05 {
                let g_idx = (t_us * freq_mhz * 2.7) as i32 as u32;
                let g_raw = fast_hash_signed(pos_seed.wrapping_add(g_idx));
                let g_mod = (TAU * freq_mhz * t_us).sin();
                rf_val += grain_grass_amp * g_raw * g_mod * hand_shimmer;
            }
            let n_seed = prf_tick
                .wrapping_mul(747796405)
                .wrapping_add(((i * sub_steps + sub) as u32).wrapping_mul(2891336453));
            rf_val += elec_noise_amp * fast_hash_signed(n_seed);

            // 4. Optional Time-Corrected Gain (TCG): boosts echoes vs distance so DAC reference curve is flat at 80% FSH!
            if state.tcg_enabled && state.dac_points.len() >= 2 && s_disp > 1.0 {
                if let Some(dac_h) = state.dac_level_at(s_disp) {
                    let tcg_mult = (80.0 / dac_h.max(6.0)).clamp(0.5, 8.0);
                    rf_val *= tcg_mult;
                }
            }

            if rf_val.abs() > best_rf.abs() {
                best_rf = rf_val;
            }
            let rect = match state.rectify_mode {
                RectifyMode::FullWave => rf_val.abs(),
                RectifyMode::HalfPos => rf_val.max(0.0),
                RectifyMode::HalfNeg => (-rf_val).max(0.0),
                RectifyMode::Rf => rf_val.abs(),
            };
            if rect > best_rect {
                best_rect = rect;
            }
        }

        *sample = if is_rf {
            best_rf.clamp(-110.0, 110.0)
        } else if best_rect < state.suppression_pct {
            // Linear EPOCH XT Reject suppression
            0.0
        } else {
            best_rect.clamp(0.0, 110.0)
        };
    }

    evaluate_gates_and_pack(
        state, waveform, is_rf, rays, echoes, delay_mm, range_mm, t_start_us, dt_span_us,
    )
}

#[allow(clippy::too_many_arguments)]
fn evaluate_gates_and_pack(
    state: &SimState,
    waveform: Vec<f32>,
    is_rf: bool,
    rays: Vec<RaySegment>,
    echoes: Vec<EchoHit>,
    delay_mm: f32,
    range_mm: f32,
    t_start_us: f32,
    dt_span_us: f32,
) -> SimFrame {
    let wt = state.inst_thickness_mm.max(1.0);
    let inst_rad = state.effective_angle_deg().to_radians();

    let mut g1_peak = 0.0_f32;
    let mut g1_path = 0.0_f32;
    let mut g1_time = 0.0_f32;
    let mut g2_peak = 0.0_f32;
    let mut g2_path = 0.0_f32;
    let mut g2_time = 0.0_f32;

    for (i, &val) in waveform.iter().enumerate() {
        let frac = (i as f32 + 0.5) / ASCAN_SAMPLES as f32;
        let s_disp = delay_mm + frac * range_mm;
        let t_us = t_start_us + frac * dt_span_us;
        let a = val.abs();

        if state.amp_gate.enabled
            && s_disp >= state.amp_gate.start_mm
            && s_disp <= state.amp_gate.start_mm + state.amp_gate.width_mm
            && a >= state.amp_gate.level_pct
            && a > g1_peak
        {
            g1_peak = a;
            g1_path = s_disp;
            g1_time = t_us;
        }
        if state.transit_gate.enabled
            && s_disp >= state.transit_gate.start_mm
            && s_disp <= state.transit_gate.start_mm + state.transit_gate.width_mm
            && a >= state.transit_gate.level_pct
            && a > g2_peak
        {
            g2_peak = a;
            g2_path = s_disp;
            g2_time = t_us;
        }
    }

    // Refine gated arrival time to exact analytical echo peak for sub-0.01mm precision in CAL & E-to-E!
    let snap_tol = (range_mm * 0.035).max(1.8);
    if g1_peak > 1.0 {
        if let Some(best) = echoes
            .iter()
            .filter(|e| {
                e.sound_path_mm >= state.amp_gate.start_mm - 1.0
                    && e.sound_path_mm <= state.amp_gate.start_mm + state.amp_gate.width_mm + 1.0
                    && (e.sound_path_mm - g1_path).abs() < snap_tol
            })
            .max_by(|a, b| {
                a.amp_pct
                    .partial_cmp(&b.amp_pct)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            g1_time = best.arrival_time_us;
            g1_path = best.sound_path_mm;
        }
    }
    if g2_peak > 1.0 {
        if let Some(best) = echoes
            .iter()
            .filter(|e| {
                e.sound_path_mm >= state.transit_gate.start_mm - 1.0
                    && e.sound_path_mm
                        <= state.transit_gate.start_mm + state.transit_gate.width_mm + 1.0
                    && (e.sound_path_mm - g2_path).abs() < snap_tol
            })
            .max_by(|a, b| {
                a.amp_pct
                    .partial_cmp(&b.amp_pct)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        {
            g2_time = best.arrival_time_us;
            g2_path = best.sound_path_mm;
        }
    }

    let (amp_depth, amp_surf) = if g1_peak > 0.5 {
        if state.is_compression_probe() {
            (g1_path.max(0.0), 0.0)
        } else {
            let z_raw = g1_path.max(0.0) * inst_rad.cos();
            let leg = (z_raw / wt).floor() as i32;
            let d = if leg % 2 == 0 {
                z_raw - leg as f32 * wt
            } else {
                (leg + 1) as f32 * wt - z_raw
            };
            (d.clamp(0.0, wt), g1_path.max(0.0) * inst_rad.sin())
        }
    } else {
        (0.0, 0.0)
    };

    let (gate1_db_vs_dac, gate1_pct_dac) = if g1_peak > 0.5 {
        if let Some(dac_amp) = state.dac_level_at(g1_path) {
            let ratio = g1_peak.max(0.5) / dac_amp.max(0.5);
            (Some(20.0 * ratio.log10()), Some(ratio * 100.0))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    let echo_to_echo_mm =
        if state.echo_to_echo && g1_peak > 1.0 && g2_peak > 1.0 && g2_time > g1_time {
            Some((g2_time - g1_time) * (state.active_velocity_ms() / 2000.0))
        } else {
            None
        };

    let max_echo = echoes
        .iter()
        .filter(|e| e.sound_path_mm > 1.5)
        .max_by(|a, b| {
            a.amp_pct
                .partial_cmp(&b.amp_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned();

    SimFrame {
        waveform,
        is_rf,
        rays,
        echoes,
        amp_gate_peak_pct: g1_peak,
        amp_gate_path_mm: g1_path,
        amp_gate_time_us: g1_time,
        amp_gate_depth_mm: amp_depth,
        amp_gate_surf_mm: amp_surf,
        gate1_db_vs_dac,
        gate1_pct_dac,
        transit_gate_peak_pct: g2_peak,
        transit_gate_path_mm: g2_path,
        transit_gate_time_us: g2_time,
        echo_to_echo_mm,
        max_echo,
    }
}

pub fn compute_strip_scan(state: &SimState, rows: usize) -> Vec<StripRow> {
    let circ = state.pipe_circumference_mm();
    let mut out = Vec::with_capacity(rows);
    let range = state.range_mm.max(10.0);
    let x0 = state.x_shift_mm;
    let g_start = state.transit_gate.start_mm;
    let g_width = state.transit_gate.width_mm.max(1.0);

    for r in 0..rows {
        let pos = (r as f32 / rows.max(1) as f32) * circ;
        let frame = simulate_weld_or_pipe(state, pos, false);
        let mut bins = [0.0_f32; 32];
        for (bi, bin) in bins.iter_mut().enumerate() {
            let s = g_start + (bi as f32 / 31.0) * g_width;
            let idx = (((s - x0) / range) * (ASCAN_SAMPLES - 1) as f32).round() as isize;
            if idx >= 0 && (idx as usize) < ASCAN_SAMPLES {
                *bin = frame.waveform[idx as usize].abs();
            }
        }
        let tr_frac = if frame.transit_gate_peak_pct > 0.0 {
            ((frame.transit_gate_path_mm - g_start) / g_width).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push(StripRow {
            amp_pct: frame.amp_gate_peak_pct,
            transit_frac: tr_frac,
            transit_amp_pct: frame.transit_gate_peak_pct,
            map_bins: bins,
        });
    }
    out
}

pub fn compute_tofd_scan(state: &SimState, rows: usize, cols: usize) -> Vec<TofdColumn> {
    let circ = state.pipe_circumference_mm();
    let mut out = Vec::with_capacity(rows);
    for r in 0..rows {
        let pos = (r as f32 / rows.max(1) as f32) * circ;
        let frame = simulate_tofd(state, pos, false);
        let mut rf = Vec::with_capacity(cols);
        for c in 0..cols {
            let idx = (c * (ASCAN_SAMPLES - 1)) / cols.max(1);
            rf.push((frame.waveform[idx] / 100.0).clamp(-1.0, 1.0));
        }
        out.push(TofdColumn { rf_samples: rf });
    }
    out
}

pub fn map_amplitude_color(amp_pct: f32, scheme: ColorMapScheme) -> eframe::egui::Color32 {
    use eframe::egui::Color32;
    let a = amp_pct.clamp(0.0, 100.0);
    match scheme {
        ColorMapScheme::Classic => {
            if a < 10.0 {
                Color32::from_rgb(16, 28, 125)
            } else if a < 22.0 {
                Color32::from_rgb(0, 195, 245)
            } else if a < 35.0 {
                Color32::from_rgb(30, 210, 85)
            } else if a < 50.0 {
                Color32::from_rgb(245, 230, 35)
            } else if a < 70.0 {
                Color32::from_rgb(245, 130, 25)
            } else {
                Color32::from_rgb(235, 35, 35)
            }
        }
        ColorMapScheme::MultiColor => {
            if a < 15.0 {
                Color32::from_rgb(235, 238, 245)
            } else if a < 35.0 {
                Color32::from_rgb(45, 95, 235)
            } else if a < 55.0 {
                Color32::from_rgb(35, 205, 85)
            } else if a < 78.0 {
                Color32::from_rgb(245, 220, 35)
            } else {
                Color32::from_rgb(225, 35, 45)
            }
        }
        ColorMapScheme::Thermal => {
            if a < 15.0 {
                Color32::from_rgb(18, 22, 52)
            } else if a < 35.0 {
                Color32::from_rgb(72, 30, 150)
            } else if a < 55.0 {
                Color32::from_rgb(195, 38, 95)
            } else if a < 78.0 {
                Color32::from_rgb(245, 135, 25)
            } else {
                Color32::from_rgb(255, 248, 175)
            }
        }
        ColorMapScheme::HighContrast => {
            if a < 15.0 {
                Color32::from_rgb(32, 36, 44)
            } else if a < 40.0 {
                Color32::from_rgb(40, 190, 75)
            } else if a < 80.0 {
                Color32::from_rgb(235, 40, 45)
            } else {
                Color32::from_rgb(255, 225, 35)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defect_echo_amplitude(state: &SimState, scan_mm: f32) -> f32 {
        simulate_at(state, scan_mm, false)
            .echoes
            .iter()
            .filter(|echo| echo.label == DefectKind::PlanarLof.label())
            .map(|echo| echo.amp_pct)
            .fold(0.0_f32, f32::max)
    }

    #[test]
    fn conventional_ut_defect_echo_fades_during_scan() {
        let mut state = SimState::default();
        state.setup_training_stage(6);
        let inside = defect_echo_amplitude(&state, 70.0);
        let transition = defect_echo_amplitude(&state, 83.0);
        let outside = defect_echo_amplitude(&state, 100.0);

        assert!(
            inside > transition,
            "inside={inside}, transition={transition}"
        );
        assert!(
            transition > outside,
            "transition={transition}, outside={outside}"
        );
    }
}
