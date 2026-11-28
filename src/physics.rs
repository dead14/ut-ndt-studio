use crate::model::*;

pub const ASCAN_SAMPLES: usize = 460;

#[derive(Debug, Clone)]
pub struct RaySegment {
    pub p0: [f32; 2],
    pub p1: [f32; 2],
    pub s0_mm: f32,
    pub s1_mm: f32,
    pub is_center: bool,
    pub is_diffracted: bool,
}

#[derive(Debug, Clone)]
pub struct EchoHit {
    /// True physical round-trip arrival time in microseconds (includes wedge delay!)
    pub arrival_time_us: f32,
    /// Displayed sound path (mm) calculated by the instrument from arrival_time_us, Zero, and Velocity
    pub sound_path_mm: f32,
    pub amp_pct: f32,
    pub depth_mm: f32,
    pub surface_dist_mm: f32,
    pub hit_point: [f32; 2],
    pub label: &'static str,
    pub polarity: f32,
}

#[derive(Debug, Clone)]
pub struct SimFrame {
    pub waveform: Vec<f32>,
    pub is_rf: bool,
    pub rays: Vec<RaySegment>,
    pub echoes: Vec<EchoHit>,
    /// Gate 1 (Amplitude Gate) live digital telemetry
    pub amp_gate_peak_pct: f32,
    pub amp_gate_path_mm: f32,
    pub amp_gate_time_us: f32,
    pub amp_gate_depth_mm: f32,
    pub amp_gate_surf_mm: f32,
    pub gate1_db_vs_dac: Option<f32>,
    /// Gate 2 (Transit / TOF Gate)
    pub transit_gate_peak_pct: f32,
    pub transit_gate_dist_mm: f32,
    pub max_echo: Option<EchoHit>,
}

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

/// Ray-circle intersection returning smallest positive t for ray P + t*D against circle (C, R)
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
    let t = if t1 > 0.5 { t1 } else if t2 > 0.5 { t2 } else { return None };
    Some((t, [p[0] + t * d[0], p[1] + t * d[1]]))
}

fn gain_factor(state: &SimState) -> f32 {
    let volt_boost = (state.pulser_voltage_v / 200.0).sqrt().clamp(0.65, 1.5);
    10.0_f32.powf((state.gain_db - 28.0) / 20.0) * volt_boost
}

/// Physically based distance-amplitude law including Near-Field (Fresnel Zone N = D^2*f/(4V)),
/// beam divergence (power law depending on reflector geometry: SDH=0.75, planar=1.0, backwall=0.5),
/// and exponential material attenuation (alpha dB/mm round-trip).
fn physical_distance_atten(state: &SimState, true_path_mm: f32, spread_exp: f32) -> f32 {
    let n_mm = state.near_field_mm().max(8.0);
    let s = true_path_mm.max(4.0);
    let geom = if s < n_mm {
        // Gentle near-field plateau + slight Fresnel oscillation
        let u = s / n_mm;
        0.85 + 0.18 * (std::f32::consts::PI * u).sin().abs()
    } else {
        (n_mm / s).powf(spread_exp)
    };
    let freq_scale = (state.frequency_mhz / 4.0).clamp(0.4, 2.0);
    let mat = 10.0_f32.powf(-ATTENUATION_DB_PER_MM * freq_scale * 2.0 * s / 20.0);
    (geom * mat).clamp(0.02, 1.35)
}

/// Helper: convert true physical path (mm) in steel into an EchoHit with true arrival time (µs)
/// AND instrument-computed displayed sound path (mm) based on current Vel & Zero!
fn make_steel_echo(
    state: &SimState,
    true_path_mm: f32,
    amp_pct: f32,
    hit_point: [f32; 2],
    label: &'static str,
    polarity: f32,
) -> EchoHit {
    let v_true = state.probe_angle.true_material_vel_ms();
    let t_wedge = state.probe_angle.true_wedge_delay_us();
    let t_us = t_wedge + (2000.0 * true_path_mm) / v_true;
    let disp_s = state.time_us_to_display_mm(t_us);
    let inst_rad = state.effective_angle_deg().to_radians();
    let wt = state.wall_thickness_mm.max(1.0);
    let z_raw = disp_s.max(0.0) * inst_rad.cos();
    let leg = (z_raw / wt).floor() as i32;
    let d = if leg % 2 == 0 {
        z_raw - leg as f32 * wt
    } else {
        (leg + 1) as f32 * wt - z_raw
    };
    EchoHit {
        arrival_time_us: t_us,
        sound_path_mm: disp_s,
        amp_pct: amp_pct.clamp(0.0, 108.0),
        depth_mm: d.clamp(0.0, wt),
        surface_dist_mm: disp_s.max(0.0) * inst_rad.sin(),
        hit_point,
        label,
        polarity,
    }
}

pub fn simulate_at(state: &SimState, scan_pos_mm: f32, include_rays: bool) -> SimFrame {
    match state.mode {
        SimMode::Tofd => simulate_tofd(state, scan_pos_mm, include_rays),
        SimMode::Tky => simulate_tky(state, include_rays),
        _ => {
            if state.cal_block != CalBlock::None {
                simulate_cal_block(state, include_rays)
            } else {
                simulate_weld_pulse_echo(state, scan_pos_mm, include_rays)
            }
        }
    }
}

fn simulate_cal_block(state: &SimState, include_rays: bool) -> SimFrame {
    let true_ang = state.true_beam_angle_deg();
    let dir_sign = if state.probe_dir_right { 1.0_f32 } else { -1.0_f32 };
    let gf = gain_factor(state);
    let mut rays = Vec::new();
    let mut echoes = Vec::new();

    match state.cal_block {
        // =========================================================================
        // 1. ISO 2400 IIW TYPE 1 (V1) CALIBRATION BLOCK (300 x 100 x 25 mm)
        // Coordinate convention: block x_b = tx_x_mm + 150.0 (so x_b in [0..300],
        // R100 center is at x_b = 200 mm -> tx_x_mm = +50.0 mm!)
        // =========================================================================
        CalBlock::V1 => {
            let x_b = (state.tx_x_mm + 150.0).clamp(6.0, 294.0);
            if state.v1_flat_25mm {
                // Standing flat on 25 mm thickness for 0° straight-beam calibration (25, 50, 75, 100 mm!)
                let thick = 25.0_f32;
                if include_rays {
                    rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [state.tx_x_mm, thick], s0_mm: 0.0, s1_mm: thick, is_center: true, is_diffracted: false });
                }
                for m in 1..=8 {
                    let s_true = thick * m as f32;
                    let amp = 96.0 * physical_distance_atten(state, s_true, 0.45) * 0.78_f32.powi(m - 1) * gf;
                    if amp > 2.0 {
                        echoes.push(make_steel_echo(state, s_true, amp, [state.tx_x_mm, thick], "V1 25mm BW", 1.0));
                    }
                }
            } else if state.probe_angle.is_compression() {
                // 0° straight beam on 100 mm height face!
                // Feature A: Left Resolution Step Cut (x_b in [0..40]: 85mm step, 91mm slot, 100mm backwall!)
                let beam_r = state.probe_angle.crystal_dia_mm() * 0.5;
                if x_b - beam_r < 38.0 {
                    // Check overlap with 85mm step [0..22], 91mm slot [22..32], 100mm full [32..]
                    let ov85 = ((x_b + beam_r).min(22.0) - (x_b - beam_r).max(0.0)).max(0.0) / (2.0 * beam_r);
                    let ov91 = ((x_b + beam_r).min(32.0) - (x_b - beam_r).max(22.0)).max(0.0) / (2.0 * beam_r);
                    let ov100 = ((x_b + beam_r).min(200.0) - (x_b - beam_r).max(32.0)).max(0.0) / (2.0 * beam_r);
                    if ov85 > 0.05 {
                        echoes.push(make_steel_echo(state, 85.0, 92.0 * ov85 * physical_distance_atten(state, 85.0, 0.4) * gf, [state.tx_x_mm, 85.0], "V1 85mm Step", 1.0));
                    }
                    if ov91 > 0.05 {
                        echoes.push(make_steel_echo(state, 91.0, 88.0 * ov91 * physical_distance_atten(state, 91.0, 0.4) * gf, [state.tx_x_mm, 91.0], "V1 91mm Slot", 1.0));
                    }
                    if ov100 > 0.05 {
                        echoes.push(make_steel_echo(state, 100.0, 94.0 * ov100 * physical_distance_atten(state, 100.0, 0.4) * gf, [state.tx_x_mm, 100.0], "V1 100mm BW", 1.0));
                    }
                    if include_rays {
                        rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [state.tx_x_mm, 91.0], s0_mm: 0.0, s1_mm: 91.0, is_center: true, is_diffracted: false });
                    }
                } else if (x_b - 120.0).abs() < 26.0 {
                    // Feature B: Ø50 mm Perspex (Plexiglas) insert centered at (x_b=120, y=35), R=25mm!
                    let dx = x_b - 120.0;
                    let chord_half = (25.0_f32 * 25.0 - dx * dx).max(0.0).sqrt();
                    let top_p = 35.0 - chord_half;
                    let perspex_thick = 2.0 * chord_half;
                    // Steel-equivalent path through slower Perspex (V_steel/V_perspex = 5920/2730 = 2.168!)
                    let steel_equiv_perspex = perspex_thick * (TRUE_VEL_STEEL_L_MS / TRUE_VEL_PERSPEX_MS);
                    if include_rays {
                        rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [state.tx_x_mm, top_p + perspex_thick], s0_mm: 0.0, s1_mm: top_p + perspex_thick, is_center: true, is_diffracted: false });
                    }
                    // Echo from steel-to-perspex front interface
                    echoes.push(make_steel_echo(state, top_p, 68.0 * physical_distance_atten(state, top_p, 0.5) * gf, [state.tx_x_mm, top_p], "Perspex Top", 1.0));
                    // Echo from perspex-to-steel back interface (delayed by V_perspex!)
                    echoes.push(make_steel_echo(state, top_p + steel_equiv_perspex, 52.0 * physical_distance_atten(state, top_p + perspex_thick, 0.6) * gf, [state.tx_x_mm, top_p + perspex_thick], "Perspex Bot", 1.0));
                } else if x_b <= 200.0 {
                    // Plain 100 mm height steel section -> 100, 200, 300 mm echoes!
                    if include_rays {
                        rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [state.tx_x_mm, 100.0], s0_mm: 0.0, s1_mm: 100.0, is_center: true, is_diffracted: false });
                    }
                    for m in 1..=3 {
                        let s_true = 100.0 * m as f32;
                        echoes.push(make_steel_echo(state, s_true, 96.0 * physical_distance_atten(state, s_true, 0.45) * 0.72_f32.powi(m - 1) * gf, [state.tx_x_mm, 100.0], "V1 100mm BW", 1.0));
                    }
                } else {
                    // Over R100 curved quadrant (x_b > 200): depth = sqrt(100^2 - (x_b-200)^2)
                    let dx = x_b - 200.0;
                    let h = (100.0_f32 * 100.0 - dx * dx).max(4.0).sqrt();
                    if include_rays {
                        rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [state.tx_x_mm, h], s0_mm: 0.0, s1_mm: h, is_center: true, is_diffracted: false });
                    }
                    // Sloped backwall reflects off-axis so amplitude drops with curvature slope
                    let cos_slope = h / 100.0;
                    echoes.push(make_steel_echo(state, h, 88.0 * cos_slope.powi(3) * physical_distance_atten(state, h, 0.5) * gf, [state.tx_x_mm, h], "V1 Curve", 1.0));
                }
            } else {
                // ANGLE BEAM ON ISO 2400 V1 BLOCK!
                let rad = true_ang.to_radians();
                let vx = dir_sign * rad.sin();
                let vy = rad.cos();

                // 1) Aiming RIGHT toward R100 Quadrant (centered at x_b = 200, y = 0 -> x_local = +50)
                if state.probe_dir_right && x_b >= 130.0 {
                    // Real ray-circle intersection with R100 arc centered at (200, 0)
                    if let Some((t_hit, hit_b)) = ray_circle_hit([x_b, 0.0], [vx, vy], [200.0, 0.0], 100.0) {
                        if hit_b[0] >= 198.0 && hit_b[1] >= 0.0 {
                            if include_rays {
                                rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [hit_b[0] - 150.0, hit_b[1]], s0_mm: 0.0, s1_mm: t_hit, is_center: true, is_diffracted: false });
                                // Beam cone edges
                                for &d_ang in &[-state.beam_spread.half_angle_deg(), state.beam_spread.half_angle_deg()] {
                                    let ar = (true_ang + d_ang).clamp(15.0, 82.0).to_radians();
                                    if let Some((te, he)) = ray_circle_hit([x_b, 0.0], [dir_sign * ar.sin(), ar.cos()], [200.0, 0.0], 100.0) {
                                        rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [he[0] - 150.0, he[1]], s0_mm: 0.0, s1_mm: te, is_center: false, is_diffracted: false });
                                    }
                                }
                            }
                            // True physical index alignment: angle between ray and inward normal of R100 arc!
                            // At x_b == 200.0, normal == (-vx, -vy) -> incidence = 0° -> PEAK ECHO at S = 100.0 mm!
                            let n_arc = [(200.0 - hit_b[0]) / 100.0, (0.0 - hit_b[1]) / 100.0];
                            let cos_inc = (-(vx * n_arc[0] + vy * n_arc[1])).clamp(0.0, 1.0);
                            let dev_mm = x_b - 200.0;
                            let index_peak = (-0.012 * dev_mm * dev_mm).exp() * cos_inc.powf(4.0);
                            let amp100 = 96.0 * index_peak * physical_distance_atten(state, t_hit, 0.55) * gf;
                            if amp100 > 1.5 {
                                echoes.push(make_steel_echo(state, t_hit, amp100, [hit_b[0] - 150.0, hit_b[1]], "V1 R100 (1st)", 1.0));
                                // 2nd reflection at 200 mm (bounces back to top surface near x_b=200 then back to R100!)
                                let amp200 = amp100 * 0.56 * (-0.008 * dev_mm * dev_mm).exp();
                                if amp200 > 1.5 {
                                    echoes.push(make_steel_echo(state, t_hit * 2.0, amp200, [hit_b[0] - 150.0, hit_b[1]], "V1 R200 (2nd)", 1.0));
                                }
                            }
                        }
                    }
                }

                // 2) Aiming toward Ø50 mm Perspex Hole (centered at x_b = 120, y = 35, R = 25 mm) — BEAM ANGLE VERIFICATION!
                // Exact peak occurs when ray passes straight through center (120, 35): x_b = 120 - dir_sign * 35 * tan(true_ang)
                let hole_c = [120.0_f32, 35.0_f32];
                let ray_end = [x_b + vx * 180.0, vy * 180.0];
                let (d_center, proj) = point_to_seg_dist(hole_c, [x_b, 0.0], ray_end);
                if d_center < 28.0 {
                    let dist_to_c = ((proj[0] - x_b).powi(2) + proj[1].powi(2)).sqrt();
                    let s_surf = (dist_to_c - 25.0).max(5.0);
                    let hit_pt = [x_b + vx * s_surf, vy * s_surf];
                    if include_rays && rays.is_empty() {
                        rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [hit_pt[0] - 150.0, hit_pt[1]], s0_mm: 0.0, s1_mm: s_surf, is_center: true, is_diffracted: false });
                    }
                    let align = (-0.022 * d_center * d_center).exp();
                    let amp_h = 92.0 * align * physical_distance_atten(state, s_surf, 0.65) * gf;
                    if amp_h > 2.0 {
                        echoes.push(make_steel_echo(state, s_surf, amp_h, [hit_pt[0] - 150.0, hit_pt[1]], "V1 Ø50 Angle Hole", 1.0));
                    }
                }

                // 3) Ø1.5 mm Sensitivity SDH at (x_b = 35, y = 15)
                let sdh_c = [35.0_f32, 15.0_f32];
                let (d_sdh, _) = point_to_seg_dist(sdh_c, [x_b, 0.0], ray_end);
                if d_sdh < 6.0 {
                    let s_sdh = ((sdh_c[0] - x_b).powi(2) + sdh_c[1].powi(2)).sqrt();
                    if include_rays && rays.is_empty() {
                        rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [sdh_c[0] - 150.0, sdh_c[1]], s0_mm: 0.0, s1_mm: s_sdh, is_center: true, is_diffracted: false });
                    }
                    let amp_sdh = 68.0 * (-0.18 * d_sdh * d_sdh).exp() * physical_distance_atten(state, s_sdh, 0.75) * gf;
                    if amp_sdh > 2.0 {
                        echoes.push(make_steel_echo(state, s_sdh, amp_sdh, [sdh_c[0] - 150.0, sdh_c[1]], "V1 Ø1.5 SDH", 1.0));
                    }
                }

                // Fallback visual ray if aiming into flat bottom of V1
                if include_rays && rays.is_empty() {
                    let leg = (100.0 / vy.max(0.15)).min(160.0);
                    rays.push(RaySegment { p0: [state.tx_x_mm, 0.0], p1: [(x_b + vx * leg - 150.0).clamp(-150.0, 150.0), (vy * leg).min(100.0)], s0_mm: 0.0, s1_mm: leg, is_center: true, is_diffracted: false });
                }
            }
        }

        // =========================================================================
        // 2. ISO 7963 IIW TYPE 2 (V2) MINIATURE BLOCK (75 x 43 x 12.5/20 mm)
        // Concentric center of R25 (left) and R50 (right) arcs is at (x = 0, y = 0)!
        // Ø5.0 mm reference hole is at (x = 0, y = 15 mm)!
        // =========================================================================
        CalBlock::V2 => {
            let x0 = state.tx_x_mm.clamp(-24.0, 48.0);
            if state.probe_angle.is_compression() {
                // 0° straight beam on 43 mm height (or 25 mm near left arc)
                let h = if x0 < -15.0 { (25.0_f32 * 25.0 - x0 * x0).max(9.0).sqrt() } else { 43.0 };
                if include_rays {
                    rays.push(RaySegment { p0: [x0, 0.0], p1: [x0, h], s0_mm: 0.0, s1_mm: h, is_center: true, is_diffracted: false });
                }
                for m in 1..=4 {
                    let s_true = h * m as f32;
                    echoes.push(make_steel_echo(state, s_true, 92.0 * physical_distance_atten(state, s_true, 0.45) * 0.72_f32.powi(m - 1) * gf, [x0, h], "V2 Backwall", 1.0));
                }
            } else {
                let rad = true_ang.to_radians();
                let vx = dir_sign * rad.sin();
                let vy = rad.cos();

                // Primary arc: R50 when aiming RIGHT (+x), R25 when aiming LEFT (-x)!
                let r_pri = if state.probe_dir_right { 50.0_f32 } else { 25.0_f32 };
                let r_opp = if state.probe_dir_right { 25.0_f32 } else { 50.0_f32 };

                if let Some((t_arc, hit_arc)) = ray_circle_hit([x0, 0.0], [vx, vy], [0.0, 0.0], r_pri) {
                    if hit_arc[1] <= 43.5 {
                        if include_rays {
                            rays.push(RaySegment { p0: [x0, 0.0], p1: hit_arc, s0_mm: 0.0, s1_mm: t_arc, is_center: true, is_diffracted: false });
                            // Show return bounce across concentric center to opposite arc!
                            let opp_pt = [-hit_arc[0] * (r_opp / r_pri), hit_arc[1] * (r_opp / r_pri)];
                            rays.push(RaySegment { p0: [0.0, 0.0], p1: opp_pt, s0_mm: t_arc, s1_mm: t_arc + r_opp, is_center: false, is_diffracted: false });
                        }
                        // Peak echo occurs when probe index is at x0 == 0.0 (concentric center!)
                        let align = (-0.018 * x0 * x0).exp();
                        // True ISO 7963 V2 echo train:
                        // Aiming RIGHT (R50): 50 mm, 125 mm, 200 mm (+75 mm per round trip!)
                        // Aiming LEFT  (R25): 25 mm, 100 mm, 175 mm (+75 mm per round trip!)
                        for k in 0..3 {
                            let s_true = t_arc + (r_pri + r_opp) * k as f32;
                            let amp = 96.0 * align * 0.62_f32.powi(k) * physical_distance_atten(state, s_true, 0.5) * gf;
                            if amp > 2.0 {
                                echoes.push(make_steel_echo(
                                    state,
                                    s_true,
                                    amp,
                                    hit_arc,
                                    if state.probe_dir_right { "V2 R50 Series" } else { "V2 R25 Series" },
                                    1.0,
                                ));
                            }
                        }
                    }
                }

                // Ø5.0 mm Angle Verification Hole at (x = 0, y = 15 mm)
                let hole = [0.0_f32, 15.0_f32];
                let (d_h, proj) = point_to_seg_dist(hole, [x0, 0.0], [x0 + vx * 80.0, vy * 80.0]);
                if d_h < 5.5 && x0 * dir_sign < -2.0 {
                    let s_hole = (((proj[0] - x0).powi(2) + proj[1].powi(2)).sqrt() - 2.5).max(6.0);
                    let amp_h = 84.0 * (-0.22 * d_h * d_h).exp() * physical_distance_atten(state, s_hole, 0.7) * gf;
                    if amp_h > 2.0 {
                        echoes.push(make_steel_echo(state, s_hole, amp_h, hole, "V2 Ø5mm Hole", 1.0));
                    }
                }
            }
        }

        // =========================================================================
        // 3. ASME SECTION V ART 4 BASIC CALIBRATION BLOCK (T-434.2.1)
        // Staggered 1/4T, 1/2T, 3/4T Side-Drilled Holes (Ø2.5mm) + 2%T OD/ID Notches!
        // =========================================================================
        CalBlock::Asme => {
            let wt = state.wall_thickness_mm.max(12.0);
            let x0 = state.tx_x_mm.clamp(-115.0, 115.0);
            let rad = true_ang.to_radians();
            let vx = dir_sign * rad.sin();
            let vy = rad.cos().max(0.18);
            let leg1_s = wt / vy;
            let p1 = [x0 + vx * leg1_s, wt];
            let p2 = [p1[0] + vx * leg1_s, 0.0];
            let p3 = [p2[0] + vx * leg1_s, wt];

            if include_rays {
                rays.push(RaySegment { p0: [x0, 0.0], p1, s0_mm: 0.0, s1_mm: leg1_s, is_center: true, is_diffracted: false });
                rays.push(RaySegment { p0: p1, p1: p2, s0_mm: leg1_s, s1_mm: leg1_s * 2.0, is_center: true, is_diffracted: false });
                rays.push(RaySegment { p0: p2, p1: p3, s0_mm: leg1_s * 2.0, s1_mm: leg1_s * 3.0, is_center: false, is_diffracted: false });
            }

            // Staggered SDHs so each reflector is cleanly isolated for DAC building!
            let sdhs = [
                ([-20.0_f32, wt * 0.25], "1/4T SDH"),
                ([0.0_f32, wt * 0.50], "1/2T SDH"),
                ([20.0_f32, wt * 0.75], "3/4T SDH"),
            ];
            let legs = [
                ([x0, 0.0], p1, 0.0_f32),
                (p1, p2, leg1_s),
                (p2, p3, leg1_s * 2.0),
            ];
            for &(hole, lbl) in &sdhs {
                for &(la, lb, s_base) in &legs {
                    let (d, proj) = point_to_seg_dist(hole, la, lb);
                    // Beam width widens naturally with sound path!
                    let seg_dist = ((proj[0] - la[0]).powi(2) + (proj[1] - la[1]).powi(2)).sqrt();
                    let s_true = (s_base + seg_dist).max(5.0);
                    let beam_w = 2.8 + s_true * state.beam_spread.half_angle_deg().to_radians();
                    if d < beam_w {
                        let profile = (-2.2 * (d / beam_w).powi(2)).exp();
                        // Real cylindrical SDH amplitude decay (~1/S^0.75 * exp(-2*alpha*S))
                        let amp = 95.0 * profile * physical_distance_atten(state, s_true, 0.75) * gf;
                        if amp > 2.0 {
                            echoes.push(make_steel_echo(state, s_true, amp, hole, lbl, 1.0));
                        }
                    }
                }
            }

            // 2% T EDM Surface Notches (ID notch at x = -65, y = T; OD notch at x = +65, y = 0)
            let id_err = (p1[0] - (-65.0)).abs();
            if id_err < 5.0 {
                let amp = 82.0 * (-0.18 * id_err * id_err).exp() * physical_distance_atten(state, leg1_s, 0.7) * gf;
                echoes.push(make_steel_echo(state, leg1_s, amp, [-65.0, wt], "ID 2%T Notch", 1.0));
            }
            let od_err = (p2[0] - 65.0).abs();
            if od_err < 6.0 {
                let amp = 78.0 * (-0.14 * od_err * od_err).exp() * physical_distance_atten(state, leg1_s * 2.0, 0.7) * gf;
                echoes.push(make_steel_echo(state, leg1_s * 2.0, amp, [65.0, 0.0], "OD 2%T Notch", 1.0));
            }
        }

        // =========================================================================
        // 4. 5-STEP STEEL CALIBRATION WEDGE (5, 10, 15, 20, 25 mm) for 0° Probe Cal
        // =========================================================================
        CalBlock::StepWedge => {
            let x0 = state.tx_x_mm.clamp(-95.0, 95.0);
            let step_idx = (((x0 + 100.0) / 40.0).floor() as i32).clamp(0, 4);
            let thick = (step_idx + 1) as f32 * 5.0;
            if include_rays {
                rays.push(RaySegment { p0: [x0, 0.0], p1: [x0, thick], s0_mm: 0.0, s1_mm: thick, is_center: true, is_diffracted: false });
            }
            for m in 1..=8 {
                let s_true = thick * m as f32;
                let amp = 96.0 * physical_distance_atten(state, s_true, 0.4) * 0.72_f32.powi(m - 1) * gf;
                if amp > 2.0 {
                    echoes.push(make_steel_echo(state, s_true, amp, [x0, thick], "Step Backwall", 1.0));
                }
            }
        }
        CalBlock::None => {}
    }

    build_realistic_ut_frame(state, rays, echoes, false)
}

fn simulate_weld_pulse_echo(state: &SimState, scan_pos_mm: f32, include_rays: bool) -> SimFrame {
    let wt = state.wall_thickness_mm.max(5.0);
    let circ = state.pipe_circumference_mm();
    let true_ang = state.true_beam_angle_deg();
    let dir_sign = if state.probe_dir_right { 1.0_f32 } else { -1.0_f32 };
    let half_spread = state.beam_spread.half_angle_deg();
    let gf = gain_factor(state);
    let max_skips = state.num_skips.clamp(1, 4) as usize;
    let has_weld = state.specimen_3d.has_weld();

    let mut rays = Vec::new();
    let mut echoes = Vec::new();

    let active_defects: Vec<&Defect> = state
        .defects
        .iter()
        .filter(|d| d.covers_circ(scan_pos_mm, circ))
        .collect();

    if state.probe_angle.is_compression() {
        let x0 = state.tx_x_mm;
        let elbow_wt_mod = match state.specimen_3d {
            Specimen3D::Elbow90 => 1.0 - 0.08 * (scan_pos_mm / circ * std::f32::consts::TAU).cos(),
            Specimen3D::Elbow45 => 1.0 - 0.05 * (scan_pos_mm / circ * std::f32::consts::TAU).cos(),
            _ => 1.0,
        };
        let base_wt = wt * elbow_wt_mod;
        let local_wt = if state.root_corrosion && x0.abs() < 18.0 {
            base_wt - 3.2 * (1.0 - (x0.abs() / 18.0))
        } else {
            base_wt
        };

        if include_rays {
            rays.push(RaySegment { p0: [x0, 0.0], p1: [x0, local_wt], s0_mm: 0.0, s1_mm: local_wt, is_center: true, is_diffracted: false });
            rays.push(RaySegment { p0: [x0 - 3.5, 0.0], p1: [x0 - 5.0, local_wt], s0_mm: 0.0, s1_mm: local_wt, is_center: false, is_diffracted: false });
            rays.push(RaySegment { p0: [x0 + 3.5, 0.0], p1: [x0 + 5.0, local_wt], s0_mm: 0.0, s1_mm: local_wt, is_center: false, is_diffracted: false });
        }

        let mut shadowed = false;
        for def in &active_defects {
            for &(a, b) in &def.segments {
                let min_x = a[0].min(b[0]) - 3.5;
                let max_x = a[0].max(b[0]) + 3.5;
                if x0 >= min_x && x0 <= max_x {
                    let depth = 0.5 * (a[1] + b[1]);
                    let amp = 88.0 * def.reflectivity * physical_distance_atten(state, depth, 0.55) * gf;
                    echoes.push(make_steel_echo(state, depth, amp, [x0, depth], def.kind.label(), 1.0));
                    if def.kind == DefectKind::Lamination {
                        shadowed = true;
                        for k in 2..=4 {
                            let s_true = depth * k as f32;
                            echoes.push(make_steel_echo(state, s_true, amp * 0.6_f32.powi(k - 1), [x0, depth], "Lam Mult", 1.0));
                        }
                    }
                }
            }
        }
        let bw_atten = if shadowed { 0.16 } else { 1.0 };
        for m in 1..=6 {
            let s_true = local_wt * m as f32;
            let amp = 96.0 * bw_atten * physical_distance_atten(state, s_true, 0.45) * 0.68_f32.powi(m - 1) * gf;
            if amp > 2.0 {
                echoes.push(make_steel_echo(state, s_true, amp, [x0, local_wt], "Backwall", 1.0));
            }
        }
    } else {
        let num_fan = 9_i32;
        for fi in -num_fan..=num_fan {
            let frac = fi as f32 / num_fan as f32;
            let ray_angle = (true_ang + frac * half_spread).clamp(15.0, 84.0);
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
                    rays.push(RaySegment { p0: cur, p1: next, s0_mm: s_acc, s1_mm: s_acc + leg_s, is_center, is_diffracted: false });
                }

                let seg_vec = [next[0] - cur[0], next[1] - cur[1]];
                for def in &active_defects {
                    for &(da, db) in &def.segments {
                        let dvec = [db[0] - da[0], db[1] - da[1]];
                        if let Some((t, _u)) = seg_intersect(cur, seg_vec, da, dvec) {
                            let hit = [cur[0] + t * seg_vec[0], cur[1] + t * seg_vec[1]];
                            let sp = s_acc + t * leg_s;
                            let dlen = (dvec[0] * dvec[0] + dvec[1] * dvec[1]).sqrt().max(0.1);
                            let nx = -dvec[1] / dlen;
                            let ny = dvec[0] / dlen;
                            let cos_inc = (vx * nx + vy * ny).abs();
                            let (ang_fac, exp_spread) = match def.kind {
                                DefectKind::VolumetricPorosity => (0.55 + 0.20 * cos_inc, 1.15),
                                DefectKind::SlagInclusion => (0.62 + 0.25 * cos_inc, 0.90),
                                _ => (0.18 + 0.88 * cos_inc.powf(2.8), 0.78),
                            };
                            let mut path_true = sp;
                            let mut mode_mult = 1.0_f32;
                            if state.probe_mode == ProbeMode::TandemPitchCatch {
                                let rx_dist = ((hit[0] - state.rx_x_mm).abs() - (wt - hit[1]) * rad.tan()).abs();
                                mode_mult = (-0.012 * rx_dist * rx_dist).exp();
                                let leg_rx = ((state.rx_x_mm - hit[0]).powi(2) + (2.0 * wt - hit[1]).powi(2)).sqrt();
                                path_true = 0.5 * (sp + leg_rx);
                            } else if state.probe_mode == ProbeMode::ThroughTransmission {
                                mode_mult = 0.25;
                            }
                            let amp = 98.0 * def.reflectivity * ang_fac * beam_weight * physical_distance_atten(state, path_true, exp_spread) * mode_mult * gf;
                            if amp > 2.0 {
                                echoes.push(make_steel_echo(state, path_true, amp, hit, def.kind.label(), 1.0));
                            }
                        }
                    }
                }

                if has_weld && vy > 0.0 && !state.flush_root {
                    let root_dist = (next[0] - state.misalignment_mm * 0.5).abs();
                    if root_dist < 4.5 && skip == 0 {
                        let root_shape = (1.0 - root_dist / 4.5).powf(1.5);
                        let corr_boost = if state.root_corrosion { 1.25 } else { 1.0 };
                        let sp = s_acc + leg_s;
                        let amp = 56.0 * root_shape * corr_boost * beam_weight * physical_distance_atten(state, sp, 0.7) * gf;
                        if amp > 3.0 {
                            echoes.push(make_steel_echo(state, sp, amp, next, "Root Geo", 1.0));
                        }
                    }
                }

                if has_weld && vy < 0.0 && !state.flush_cap {
                    let cap_half = 6.0 + wt * 0.15;
                    let cap_toe_dist = (next[0].abs() - cap_half * 0.85).abs();
                    if cap_toe_dist < 3.5 {
                        let cap_shape = (1.0 - cap_toe_dist / 3.5).powf(1.4);
                        let damp_mult = if state.damp_cap { 10.0_f32.powf(-18.0 / 20.0) } else { 1.0 };
                        let sp = s_acc + leg_s;
                        let amp = 52.0 * cap_shape * damp_mult * beam_weight * physical_distance_atten(state, sp, 0.7) * gf;
                        if amp > 3.0 {
                            echoes.push(make_steel_echo(state, sp, amp, next, "Cap Geo", 1.0));
                        }
                    }
                }

                s_acc += leg_s;
                cur = next;
                vy = -vy;
                if cur[0].abs() > RULER_HALF_SPAN_MM + 40.0 {
                    break;
                }
            }
        }
    }

    build_realistic_ut_frame(state, rays, echoes, false)
}

fn simulate_tofd(state: &SimState, scan_pos_mm: f32, include_rays: bool) -> SimFrame {
    let wt = state.wall_thickness_mm.max(5.0);
    let circ = state.pipe_circumference_mm();
    let x_tx = state.tx_x_mm.min(state.rx_x_mm);
    let x_rx = state.tx_x_mm.max(state.rx_x_mm);
    let pcs = (x_rx - x_tx).abs().max(4.0);
    let gf = gain_factor(state);

    let mut rays = Vec::new();
    let mut echoes = Vec::new();

    let active_defects: Vec<&Defect> = state.defects.iter().filter(|d| d.covers_circ(scan_pos_mm, circ)).collect();
    let make_tofd_echo = |path_total_mm: f32, v_ms: f32, amp: f32, pt: [f32; 2], lbl: &'static str, pol: f32| -> EchoHit {
        let t_us = (1000.0 * path_total_mm) / v_ms;
        let disp_s = t_us * (TRUE_VEL_STEEL_L_MS / 2000.0);
        EchoHit {
            arrival_time_us: t_us,
            sound_path_mm: disp_s,
            amp_pct: amp.clamp(0.0, 100.0),
            depth_mm: pt[1],
            surface_dist_mm: pcs,
            hit_point: pt,
            label: lbl,
            polarity: pol,
        }
    };

    if include_rays {
        rays.push(RaySegment { p0: [x_tx, 0.5], p1: [x_rx, 0.5], s0_mm: 0.0, s1_mm: pcs, is_center: true, is_diffracted: false });
    }
    echoes.push(make_tofd_echo(pcs, TRUE_VEL_STEEL_L_MS, 48.0 * gf, [0.5 * (x_tx + x_rx), 0.0], "Lateral Wave", 1.0));

    let bw_path = (pcs * pcs + (2.0 * wt).powi(2)).sqrt();
    let bw_mid = [0.5 * (x_tx + x_rx), wt];
    if include_rays {
        rays.push(RaySegment { p0: [x_tx, 0.0], p1: bw_mid, s0_mm: 0.0, s1_mm: bw_path * 0.5, is_center: false, is_diffracted: false });
        rays.push(RaySegment { p0: bw_mid, p1: [x_rx, 0.0], s0_mm: bw_path * 0.5, s1_mm: bw_path, is_center: false, is_diffracted: false });
    }
    echoes.push(make_tofd_echo(bw_path, TRUE_VEL_STEEL_L_MS, 82.0 * gf, bw_mid, "Backwall (L)", -1.0));
    echoes.push(make_tofd_echo(bw_path, TRUE_VEL_STEEL_S_MS, 38.0 * gf, bw_mid, "Backwall (S)", 1.0));

    for def in &active_defects {
        if let Some((top, bot)) = def.vertical_tips() {
            let p_top = ((top[0] - x_tx).powi(2) + top[1].powi(2)).sqrt() + ((x_rx - top[0]).powi(2) + top[1].powi(2)).sqrt();
            if include_rays {
                rays.push(RaySegment { p0: [x_tx, 0.0], p1: top, s0_mm: 0.0, s1_mm: p_top * 0.5, is_center: true, is_diffracted: true });
                rays.push(RaySegment { p0: top, p1: [x_rx, 0.0], s0_mm: p_top * 0.5, s1_mm: p_top, is_center: true, is_diffracted: true });
            }
            echoes.push(make_tofd_echo(p_top, TRUE_VEL_STEEL_L_MS, 46.0 * def.reflectivity * gf, top, "Upper Tip", -1.0));
            if (bot[1] - top[1]).abs() >= 2.0 {
                let p_bot = ((bot[0] - x_tx).powi(2) + bot[1].powi(2)).sqrt() + ((x_rx - bot[0]).powi(2) + bot[1].powi(2)).sqrt();
                echoes.push(make_tofd_echo(p_bot, TRUE_VEL_STEEL_L_MS, 42.0 * def.reflectivity * gf, bot, "Lower Tip", 1.0));
            }
        }
    }

    build_realistic_ut_frame(state, rays, echoes, true)
}

fn simulate_tky(state: &SimState, include_rays: bool) -> SimFrame {
    let wt = state.wall_thickness_mm.max(10.0) * state.tky_scale;
    let rad = state.true_beam_angle_deg().to_radians();
    let gf = gain_factor(state);
    let mut rays = Vec::new();
    let mut echoes = Vec::new();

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
            rays.push(RaySegment { p0: p, p1: np, s0_mm: s, s1_mm: s + dl, is_center: true, is_diffracted: false });
            s += dl;
            p = np;
            vy = -vy;
        }
    }

    echoes.push(make_steel_echo(state, leg, corner_amp, [leg * rad.sin(), wt], "Brace Root", 1.0));
    echoes.push(make_steel_echo(state, leg * 2.0, corner_amp * 0.52, [leg * 2.0 * rad.sin(), 0.0], "Chord Bounce", 1.0));
    build_realistic_ut_frame(state, rays, echoes, false)
}

/// True time-domain physical RF Gabor wavelet synthesizer!
/// Evaluates every sample at physical time t (µs) derived from instrument Display Delay, Zero Offset, Velocity, and Range.
fn build_realistic_ut_frame(
    state: &SimState,
    rays: Vec<RaySegment>,
    echoes: Vec<EchoHit>,
    force_rf: bool,
) -> SimFrame {
    let mut waveform = vec![0.0_f32; ASCAN_SAMPLES];
    let range_mm = state.range_mm.max(10.0);
    let delay_mm = state.x_shift_mm;
    let is_rf = force_rf || state.rectify_mode == RectifyMode::Rf;

    // Physical pulse parameters in microseconds (µs)!
    let freq_mhz = state.frequency_mhz.clamp(1.0, 10.0); // cycles per µs!
    let cycles_env = match state.damping_ohm {
        0..=80 => 1.35_f32,
        81..=220 => 2.1_f32,
        _ => 3.2_f32,
    };
    let sigma_us = (cycles_env / (2.0 * freq_mhz)).max(0.16);
    // Keep pulse visually resolvable on wide 250mm screens while staying realistic on 25mm screens
    let t_start_us = if force_rf {
        delay_mm * (2000.0 / TRUE_VEL_STEEL_L_MS)
    } else {
        state.display_mm_to_time_us(delay_mm)
    };
    let t_end_us = if force_rf {
        (delay_mm + range_mm) * (2000.0 / TRUE_VEL_STEEL_L_MS)
    } else {
        state.display_mm_to_time_us(delay_mm + range_mm)
    };
    let dt_span_us = (t_end_us - t_start_us).max(1.0);
    let min_vis_sigma_us = dt_span_us * 0.0085;
    let eff_sigma_us = sigma_us.max(min_vis_sigma_us);
    // Effective visual carrier frequency so lobes are never aliased on 460-sample LCD
    let nyquist_mhz = (ASCAN_SAMPLES as f32 / dt_span_us) * 0.24;
    let eff_freq_mhz = freq_mhz.min(nyquist_mhz).max(0.4);

    let main_bang_amp = if state.probe_angle.is_compression() && state.zero_crystal == ZeroCrystal::Twin {
        24.0
    } else {
        106.0
    };

    for (i, sample) in waveform.iter_mut().enumerate() {
        let frac = i as f32 / (ASCAN_SAMPLES - 1) as f32;
        let t_us = t_start_us + frac * dt_span_us;
        let mut rf_sum = 0.0_f32;

        // 1. Main Bang (Initial Excitation Pulse at true physical t = 0 µs!)
        // Note: When angle-beam Zero Offset (~7.85 µs) is calibrated, t_start_us > 0, so Main Bang naturally moves LEFT off-screen!
        if !force_rf {
            let dt_mb = t_us - 0.15;
            if dt_mb.abs() < eff_sigma_us * 4.5 {
                let w = if dt_mb < 0.0 { eff_sigma_us * 0.5 } else { eff_sigma_us * 1.4 };
                let env = (-0.5 * (dt_mb / w).powi(2)).exp();
                rf_sum += main_bang_amp * env * (std::f32::consts::TAU * eff_freq_mhz * dt_mb).cos();
            }
        }

        // 2. Superpose all physical ultrasonic echoes in RF time domain!
        for e in &echoes {
            let dt = t_us - e.arrival_time_us;
            if dt.abs() < eff_sigma_us * 4.2 {
                let w = if dt < 0.0 { eff_sigma_us * 0.72 } else { eff_sigma_us * 1.18 };
                let env = (-0.5 * (dt / w).powi(2)).exp();
                let carrier = if force_rf {
                    e.polarity * (dt / (eff_sigma_us * 0.7) * 2.2).sin() * 1.3
                } else {
                    e.polarity * (std::f32::consts::TAU * eff_freq_mhz * dt).cos()
                };
                rf_sum += e.amp_pct * env * carrier;
            }
        }

        // 3. Realistic steel grain backscatter ("grass") & receiver thermal noise scaling with Gain & Freq
        let noise_lvl = (0.45 + (state.gain_db - 22.0).max(0.0) * 0.08 * (freq_mhz / 4.0).sqrt()).min(7.0);
        let grass = ((i as f32 * 2.37 + state.tx_x_mm * 0.41 + state.scan_pos_mm * 0.19).sin()
            * (i as f32 * 5.71 + 0.4).cos())
            * noise_lvl;
        rf_sum += grass;

        *sample = if is_rf {
            rf_sum.clamp(-105.0, 105.0)
        } else {
            let rect = match state.rectify_mode {
                RectifyMode::FullWave => rf_sum.abs(),
                RectifyMode::HalfPos => rf_sum.max(0.0),
                RectifyMode::HalfNeg => (-rf_sum).max(0.0),
                RectifyMode::Rf => rf_sum,
            };
            if rect < state.suppression_pct {
                0.0
            } else {
                rect.clamp(0.0, 106.0)
            }
        };
    }

    evaluate_gates_and_pack(state, waveform, is_rf, rays, echoes, t_start_us, dt_span_us)
}

fn evaluate_gates_and_pack(
    state: &SimState,
    waveform: Vec<f32>,
    is_rf: bool,
    rays: Vec<RaySegment>,
    echoes: Vec<EchoHit>,
    t_start_us: f32,
    dt_span_us: f32,
) -> SimFrame {
    let range_mm = state.range_mm.max(10.0);
    let delay_mm = state.x_shift_mm;
    let wt = state.wall_thickness_mm.max(1.0);
    let inst_rad = state.effective_angle_deg().to_radians();

    let mut amp_peak = 0.0_f32;
    let mut amp_path = 0.0_f32;
    let mut amp_time_us = 0.0_f32;
    let mut tr_peak = 0.0_f32;
    let mut tr_dist = 0.0_f32;

    for (i, &val) in waveform.iter().enumerate() {
        let frac = i as f32 / (ASCAN_SAMPLES - 1) as f32;
        let s_disp = delay_mm + frac * range_mm;
        let t_us = t_start_us + frac * dt_span_us;
        let a = val.abs();

        if state.amp_gate.enabled
            && s_disp >= state.amp_gate.start_mm
            && s_disp <= state.amp_gate.start_mm + state.amp_gate.width_mm
            && a >= state.amp_gate.level_pct
            && a > amp_peak
        {
            amp_peak = a;
            amp_path = s_disp;
            amp_time_us = t_us;
        }
        if state.transit_gate.enabled
            && s_disp >= state.transit_gate.start_mm
            && s_disp <= state.transit_gate.start_mm + state.transit_gate.width_mm
            && a >= state.transit_gate.level_pct
            && a > tr_peak
        {
            tr_peak = a;
            tr_dist = s_disp - state.transit_gate.start_mm;
        }
    }

    // Refine Gate 1 arrival time to exact echo peak if an echo lies right at amp_path (sub-sample accuracy for 2-point CAL!)
    if amp_peak > 1.0 {
        if let Some(best) = echoes
            .iter()
            .filter(|e| (e.sound_path_mm - amp_path).abs() < (range_mm * 0.03).max(2.5))
            .max_by(|a, b| a.amp_pct.partial_cmp(&b.amp_pct).unwrap_or(std::cmp::Ordering::Equal))
        {
            amp_time_us = best.arrival_time_us;
            amp_path = best.sound_path_mm;
        }
    }

    let (amp_depth, amp_surf) = if amp_peak > 0.5 {
        let z_raw = amp_path.max(0.0) * inst_rad.cos();
        let leg = (z_raw / wt).floor() as i32;
        let d = if leg % 2 == 0 {
            z_raw - leg as f32 * wt
        } else {
            (leg + 1) as f32 * wt - z_raw
        };
        (d.clamp(0.0, wt), amp_path.max(0.0) * inst_rad.sin())
    } else {
        (0.0, 0.0)
    };

    let gate1_db_vs_dac = if amp_peak > 0.5 {
        state.dac_level_at(amp_path).map(|dac_amp| 20.0 * (amp_peak.max(0.5) / dac_amp.max(0.5)).log10())
    } else {
        None
    };

    let max_echo = echoes
        .iter()
        .filter(|e| e.sound_path_mm > 2.0)
        .max_by(|a, b| a.amp_pct.partial_cmp(&b.amp_pct).unwrap_or(std::cmp::Ordering::Equal))
        .cloned();

    SimFrame {
        waveform,
        is_rf,
        rays,
        echoes,
        amp_gate_peak_pct: amp_peak,
        amp_gate_path_mm: amp_path,
        amp_gate_time_us: amp_time_us,
        amp_gate_depth_mm: amp_depth,
        amp_gate_surf_mm: amp_surf,
        gate1_db_vs_dac,
        transit_gate_peak_pct: tr_peak,
        transit_gate_dist_mm: tr_dist,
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
        let frame = simulate_weld_pulse_echo(state, pos, false);
        let mut bins = [0.0_f32; 32];
        for (bi, bin) in bins.iter_mut().enumerate() {
            let s = g_start + (bi as f32 / 31.0) * g_width;
            let idx = (((s - x0) / range) * (ASCAN_SAMPLES - 1) as f32).round() as isize;
            if idx >= 0 && (idx as usize) < ASCAN_SAMPLES {
                *bin = frame.waveform[idx as usize].abs();
            }
        }
        let tr_frac = if frame.transit_gate_peak_pct > 0.0 {
            (frame.transit_gate_dist_mm / g_width).clamp(0.0, 1.0)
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
            if a < 10.0 { Color32::from_rgb(0, 0, 235) }
            else if a < 22.0 { Color32::from_rgb(0, 225, 255) }
            else if a < 35.0 { Color32::from_rgb(0, 220, 0) }
            else if a < 48.0 { Color32::from_rgb(255, 245, 0) }
            else if a < 62.0 { Color32::from_rgb(245, 0, 245) }
            else if a < 76.0 { Color32::from_rgb(220, 15, 15) }
            else { Color32::from_rgb(245, 245, 245) }
        }
        ColorMapScheme::MultiColor => {
            if a < 12.0 { Color32::from_rgb(238, 238, 248) }
            else if a < 24.0 { Color32::from_rgb(190, 195, 240) }
            else if a < 38.0 { Color32::from_rgb(20, 35, 235) }
            else if a < 52.0 { Color32::from_rgb(250, 240, 20) }
            else if a < 66.0 { Color32::from_rgb(20, 220, 20) }
            else if a < 80.0 { Color32::from_rgb(250, 140, 145) }
            else if a < 90.0 { Color32::from_rgb(240, 85, 85) }
            else { Color32::from_rgb(185, 0, 0) }
        }
        ColorMapScheme::Thermal => {
            if a < 15.0 { Color32::from_rgb(18, 24, 60) }
            else if a < 35.0 { Color32::from_rgb(65, 30, 150) }
            else if a < 55.0 { Color32::from_rgb(190, 35, 95) }
            else if a < 75.0 { Color32::from_rgb(245, 130, 20) }
            else { Color32::from_rgb(255, 250, 180) }
        }
        ColorMapScheme::HighContrast => {
            if a < 15.0 { Color32::from_rgb(248, 248, 248) }
            else if a < 40.0 { Color32::from_rgb(40, 185, 40) }
            else if a < 80.0 { Color32::from_rgb(235, 25, 25) }
            else { Color32::from_rgb(255, 225, 0) }
        }
    }
}
