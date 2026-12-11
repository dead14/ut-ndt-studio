// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)

use crate::model::*;
use crate::physics::{simulate_at, ASCAN_SAMPLES};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

const IMAGE_SAMPLES: usize = 128;
const BSCAN_LINES: usize = 72;
const CSCAN_SCAN: usize = 72;
const CSCAN_INDEX: usize = 36;
const TFM_X: usize = 96;
const TFM_Z: usize = 72;

#[derive(Debug, Clone)]
pub struct PautFrame {
    pub ascan: Vec<f32>,
    pub law_angles: Vec<f32>,
    pub sscan: Vec<Vec<f32>>,
    pub bscan: Vec<Vec<f32>>,
    pub cscan: Vec<Vec<f32>>,
    pub tfm: Vec<Vec<f32>>,
    pub max_amp_pct: f32,
    pub max_depth_mm: f32,
    pub max_sound_path_mm: f32,
    pub max_surface_mm: f32,
    pub selected_angle_deg: f32,
    pub coverage_pct: f32,
    pub missed_pulse_warning: bool,
}

impl Default for PautFrame {
    fn default() -> Self {
        Self {
            ascan: vec![0.0; ASCAN_SAMPLES],
            law_angles: Vec::new(),
            sscan: Vec::new(),
            bscan: Vec::new(),
            cscan: Vec::new(),
            tfm: Vec::new(),
            max_amp_pct: 0.0,
            max_depth_mm: 0.0,
            max_sound_path_mm: 0.0,
            max_surface_mm: 0.0,
            selected_angle_deg: 60.0,
            coverage_pct: 0.0,
            missed_pulse_warning: false,
        }
    }
}

fn sample_waveform(src: &[f32], count: usize) -> Vec<f32> {
    if src.is_empty() || count == 0 {
        return vec![0.0; count];
    }
    (0..count)
        .map(|i| {
            let f = i as f32 * (src.len() - 1) as f32 / (count - 1).max(1) as f32;
            let lo = f.floor() as usize;
            let hi = (lo + 1).min(src.len() - 1);
            let t = f - lo as f32;
            src[lo] * (1.0 - t) + src[hi] * t
        })
        .collect()
}

fn law_state(state: &SimState, angle: f32, scan_pos: f32, index_pos: f32) -> SimState {
    let mut s = state.clone();
    s.mode = SimMode::Manual;
    s.cal_block = CalBlock::None;
    s.scan_pos_mm = scan_pos.rem_euclid(s.pipe_circumference_mm());
    s.tx_x_mm = index_pos;
    let base = {
        let mut b = s.clone();
        b.fine_angle_offset_deg = 0.0;
        b.advanced.probe_tilt_deg = 0.0;
        b.true_beam_angle_deg()
    };
    s.fine_angle_offset_deg = angle - base - s.advanced.probe_tilt_deg;
    s.inst_angle_deg = angle;
    s
}

fn deterministic_noise(a: usize, b: usize, seed: f32) -> f32 {
    let x = (a as f32 * 12.9898 + b as f32 * 78.233 + seed * 0.173).sin() * 43_758.547;
    x.fract().abs()
}

fn inject_paut_defect_echoes(
    state: &SimState,
    scan_pos: f32,
    index_pos: f32,
    angle_deg: f32,
    waveform: &mut [f32],
) {
    if waveform.is_empty() {
        return;
    }
    let circ = state.pipe_circumference_mm();
    let angle = angle_deg.to_radians();
    let dir = if state.probe_dir_right { 1.0 } else { -1.0 };
    let aperture_gain = (state.paut.aperture as f32 / 16.0).sqrt().clamp(0.55, 2.0);
    let coupling = state.advanced.couplant_uniformity.clamp(0.05, 1.0)
        * (-2.8 * state.advanced.probe_lift_mm.max(0.0)).exp()
        * state
            .advanced
            .probe_skew_deg
            .to_radians()
            .cos()
            .abs()
            .powf(0.8);
    for d in state
        .defects
        .iter()
        .filter(|d| d.circumferential_weight(scan_pos, circ, state.crystal_dia_mm.max(4.0)) > 0.001)
    {
        let circ_weight = d.circumferential_weight(scan_pos, circ, state.crystal_dia_mm.max(4.0));
        for &(a, b) in &d.segments {
            let cx = 0.5 * (a[0] + b[0]);
            let cz = (0.5 * (a[1] + b[1])).clamp(0.2, state.wall_thickness_mm);
            let beam_x = index_pos + dir * cz * angle.tan();
            let beam_sigma = (1.2 + cz * 0.045 + state.paut.aperture as f32 * 0.035).max(1.4);
            let lateral = (cx - beam_x).abs();
            let intercept = (-0.5 * (lateral / beam_sigma).powi(2)).exp();
            let dv = [b[0] - a[0], b[1] - a[1]];
            let dl = (dv[0] * dv[0] + dv[1] * dv[1]).sqrt().max(0.2);
            let normal = [-dv[1] / dl, dv[0] / dl];
            let ray = [dir * angle.sin(), angle.cos()];
            let specular = (normal[0] * ray[0] + normal[1] * ray[1]).abs();
            let orient = match d.kind {
                DefectKind::VolumetricPorosity | DefectKind::CorrosionPitting => 0.72,
                _ => 0.20 + 0.95 * specular.powf(2.5),
            };
            let focus = (1.0 - (cz - state.paut.focus_depth_mm).abs() / 80.0).clamp(0.45, 1.0);
            let amp = 88.0
                * d.reflectivity
                * circ_weight
                * intercept
                * orient
                * focus
                * aperture_gain
                * coupling;
            if amp < 1.0 {
                continue;
            }
            let path = cz / angle.cos().abs().max(0.12);
            let center = (path / state.range_mm.max(1.0) * (waveform.len() - 1) as f32) as isize;
            let half = (4.0 + state.frequency_mhz * 0.8) as isize;
            for k in -half..=half {
                let idx = center + k;
                if idx < 0 || idx >= waveform.len() as isize {
                    continue;
                }
                let u = k as f32 / half.max(1) as f32;
                let env = (-4.5 * u * u).exp();
                let carrier = (u * state.frequency_mhz * std::f32::consts::TAU).cos();
                waveform[idx as usize] += amp * env * carrier;
            }
        }
    }
}

pub fn compute_paut_frame(state: &SimState) -> PautFrame {
    let p = &state.paut;
    let start = p.start_angle_deg.min(p.end_angle_deg).clamp(0.0, 85.0);
    let end = p
        .start_angle_deg
        .max(p.end_angle_deg)
        .clamp(start + 1.0, 89.0);
    let step = p.angle_step_deg.clamp(0.5, 5.0);
    let law_count = (((end - start) / step).floor() as usize + 1).clamp(2, 64);
    let law_angles: Vec<f32> = (0..law_count)
        .map(|i| {
            if p.scan_type == PautScanType::Linear {
                p.selected_angle_deg.clamp(start, end)
            } else {
                (start + i as f32 * step).min(end)
            }
        })
        .collect();
    let selected_angle = p.selected_angle_deg.clamp(start, end);

    let selected_state = law_state(state, selected_angle, p.scan_cursor_mm, p.index_cursor_mm);
    let selected = simulate_at(&selected_state, selected_state.scan_pos_mm, false);
    let mut selected_waveform = selected.waveform.clone();
    inject_paut_defect_echoes(
        state,
        p.scan_cursor_mm,
        p.index_cursor_mm,
        selected_angle,
        &mut selected_waveform,
    );
    let mut max_amp = selected.amp_gate_peak_pct;
    let mut max_depth = selected.amp_gate_depth_mm;
    let mut max_path = selected.amp_gate_path_mm;
    let mut max_surface = selected.amp_gate_surf_mm;

    let mut sscan = Vec::with_capacity(law_count);
    for (law_index, &angle) in law_angles.iter().enumerate() {
        let shift = match p.scan_type {
            PautScanType::Linear | PautScanType::Compound => {
                let available = p.elements.saturating_sub(p.aperture) as f32;
                let first = p.first_element.saturating_sub(1) as f32;
                let element = first + available * law_index as f32 / (law_count - 1) as f32;
                (element - p.elements as f32 * 0.5) * 0.6
            }
            _ => 0.0,
        };
        let index = p.index_cursor_mm + shift;
        let ls = law_state(state, angle, p.scan_cursor_mm, index);
        let frame = simulate_at(&ls, ls.scan_pos_mm, false);
        let mut wave = sample_waveform(&frame.waveform, IMAGE_SAMPLES);
        inject_paut_defect_echoes(state, p.scan_cursor_mm, index, angle, &mut wave);
        sscan.push(wave);
    }

    let mut bscan = Vec::with_capacity(BSCAN_LINES);
    let acquired_until = p.acquired_until_mm.unwrap_or(if p.data_complete {
        p.scan_end_mm
    } else {
        p.scan_cursor_mm
    });
    for i in 0..BSCAN_LINES {
        let scan = p.scan_start_mm
            + (p.scan_end_mm - p.scan_start_mm) * i as f32 / (BSCAN_LINES - 1) as f32;
        if !p.data_complete && scan > acquired_until {
            bscan.push(vec![0.0; IMAGE_SAMPLES]);
            continue;
        }
        let bs = law_state(state, selected_angle, scan, p.index_cursor_mm);
        let frame = simulate_at(&bs, bs.scan_pos_mm, false);
        let mut wave = sample_waveform(&frame.waveform, IMAGE_SAMPLES);
        inject_paut_defect_echoes(state, scan, p.index_cursor_mm, selected_angle, &mut wave);
        bscan.push(wave);
    }

    let circ = state.pipe_circumference_mm();
    let mut cscan = vec![vec![0.0; CSCAN_SCAN]; CSCAN_INDEX];
    let coupling = state.advanced.couplant_uniformity.clamp(0.05, 1.0)
        * (-2.4 * state.advanced.probe_lift_mm.max(0.0)).exp();
    let age_loss =
        state.advanced.corrosion_years.max(0.0) * state.advanced.corrosion_rate_mm_year.max(0.0);
    for (iy, row) in cscan.iter_mut().enumerate() {
        let index =
            -0.5 * p.index_length_mm + p.index_length_mm * iy as f32 / (CSCAN_INDEX - 1) as f32;
        for (ix, cell) in row.iter_mut().enumerate() {
            let scan = p.scan_start_mm
                + (p.scan_end_mm - p.scan_start_mm) * ix as f32 / (CSCAN_SCAN - 1) as f32;
            // During encoded acquisition, only reveal columns already crossed by the
            // scanner. This makes Clear / Replay build the C-scan from real motion
            // instead of showing a precomputed finished map.
            if !p.data_complete && scan > acquired_until {
                continue;
            }
            let mut amp = 1.5 + 4.0 * deterministic_noise(ix, iy, state.live_time_s as f32);
            for d in state.defects.iter().filter(|d| d.enabled) {
                let c = d.center_xy();
                let s = scan.rem_euclid(circ);
                let ds0 = (s - d.circ_start_mm.rem_euclid(circ)).rem_euclid(circ);
                let in_scan = ds0 <= d.circ_length_mm.max(1.0);
                let path = c[1].abs() / p.selected_angle_deg.to_radians().cos().abs().max(0.12);
                let in_gate = !state.amp_gate.enabled
                    || (path >= state.amp_gate.start_mm
                        && path <= state.amp_gate.start_mm + state.amp_gate.width_mm);
                let index_sigma = (d.size_mm.max(2.0) + d.segments.len() as f32 * 2.0).max(5.0);
                let index_factor = (-(index - c[0]).powi(2) / (2.0 * index_sigma.powi(2))).exp();
                if in_scan && in_gate {
                    let orientation = state
                        .advanced
                        .probe_skew_deg
                        .to_radians()
                        .cos()
                        .abs()
                        .powf(1.4);
                    amp += 92.0 * d.reflectivity * index_factor * orientation * coupling;
                }
            }
            if state.root_corrosion || age_loss > 0.1 {
                amp += (age_loss * 8.0).clamp(0.0, 35.0)
                    * (1.0 - (index / 40.0).abs()).clamp(0.0, 1.0);
            }
            *cell = amp.clamp(0.0, 100.0);
        }
    }

    let mut tfm = vec![vec![0.0; TFM_X]; TFM_Z];
    let x_min = -55.0_f32;
    let x_max = 55.0_f32;
    let z_max = state.wall_thickness_mm.max(5.0);
    for (iz, row) in tfm.iter_mut().enumerate() {
        let z = z_max * iz as f32 / (TFM_Z - 1) as f32;
        for (ix, cell) in row.iter_mut().enumerate() {
            let x = x_min + (x_max - x_min) * ix as f32 / (TFM_X - 1) as f32;
            let mut amp = deterministic_noise(ix, iz, 17.0) * 2.5;
            for d in state.defects.iter().filter(|d| d.enabled) {
                let circ_weight =
                    d.circumferential_weight(p.scan_cursor_mm, circ, state.crystal_dia_mm.max(4.0));
                if circ_weight <= 0.001 {
                    continue;
                }
                for &(a, b) in &d.segments {
                    let cx = 0.5 * (a[0] + b[0]);
                    let cz = 0.5 * (a[1] + b[1]);
                    let sx = (d.size_mm * 0.45 + 1.1).max(1.4);
                    let sz = (d.size_mm * 0.30 + 0.8).max(1.0);
                    let g = (-(x - cx).powi(2) / (2.0 * sx * sx)
                        - (z - cz).powi(2) / (2.0 * sz * sz))
                        .exp();
                    amp += 105.0 * d.reflectivity * circ_weight * g * coupling;
                    if state.advanced.crack_tip_diffraction {
                        for tip in [a, b] {
                            let tip_g =
                                (-(x - tip[0]).powi(2) / 1.8 - (z - tip[1]).powi(2) / 1.2).exp();
                            amp += 48.0 * tip_g;
                        }
                    }
                }
            }
            if state.paut.tfm_envelope {
                amp = amp.abs().sqrt() * 10.0;
            }
            *cell = amp.clamp(0.0, 100.0);
        }
    }

    let spacing = state.advanced.scan_speed_mm_s / state.prf_hz.max(1) as f32;
    let beam_width = (state.crystal_dia_mm * 0.7 + p.aperture as f32 * 0.22).max(2.0);
    let angular_coverage = ((end - start) / 45.0).clamp(0.1, 1.0);
    let coverage = (100.0
        * angular_coverage
        * (beam_width / 8.0).clamp(0.45, 1.0)
        * (1.0 - spacing / 8.0).clamp(0.25, 1.0))
    .clamp(0.0, 100.0);

    let gate_lo = ((state.amp_gate.start_mm / state.range_mm.max(1.0)
        * (selected_waveform.len() - 1).max(1) as f32) as usize)
        .min(selected_waveform.len() - 1);
    let gate_hi = ((state.amp_gate.start_mm + state.amp_gate.width_mm) / state.range_mm.max(1.0)
        * (selected_waveform.len() - 1).max(1) as f32) as usize;
    let gate_hi = gate_hi.clamp(gate_lo.saturating_add(1), selected_waveform.len());
    let (wave_peak_idx, wave_peak) = selected_waveform
        [gate_lo.min(selected_waveform.len() - 1)..gate_hi]
        .iter()
        .enumerate()
        .map(|(i, v)| (i + gate_lo, v.abs()))
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((0, 0.0));
    if wave_peak > max_amp {
        max_amp = wave_peak.clamp(0.0, 800.0);
        max_path =
            state.range_mm * wave_peak_idx as f32 / (selected_waveform.len() - 1).max(1) as f32;
        max_depth = max_path * selected_angle.to_radians().cos();
        max_surface = max_path * selected_angle.to_radians().sin();
    }

    PautFrame {
        ascan: selected_waveform,
        law_angles,
        sscan,
        bscan,
        cscan,
        tfm,
        max_amp_pct: max_amp,
        max_depth_mm: max_depth,
        max_sound_path_mm: max_path,
        max_surface_mm: max_surface,
        selected_angle_deg: selected_angle,
        coverage_pct: coverage,
        missed_pulse_warning: spacing > p.scan_resolution_mm.max(0.2),
    }
}

pub fn run_pod_experiment(state: &mut SimState) {
    let trials = state.advanced.pod_trials.clamp(10, 1000) as usize;
    let threshold = state.amp_gate.level_pct.max(5.0);
    let mut detected = 0usize;
    for i in 0..trials {
        let coupling =
            0.68 + 0.32 * deterministic_noise(i, 13, state.advanced.couplant_uniformity * 100.0);
        let position_error = (deterministic_noise(i, 41, 3.0) - 0.5) * 8.0;
        let size = state
            .defects
            .iter()
            .filter(|d| d.enabled)
            .map(|d| d.size_mm)
            .fold(0.0_f32, f32::max);
        let orientation = (state.advanced.probe_skew_deg + position_error)
            .to_radians()
            .cos()
            .abs()
            .powf(1.3);
        let snr = 13.0
            * size
            * coupling
            * orientation
            * state.advanced.couplant_uniformity
            * (1.0 - state.advanced.couplant_bubbles * 0.7);
        if snr >= threshold {
            detected += 1;
        }
    }
    state.advanced.pod_detection_pct = 100.0 * detected as f32 / trials as f32;
    state.status_notice = format!(
        "POD Monte Carlo: {detected}/{trials} detections ({:.1}%) at {:.0}% threshold",
        state.advanced.pod_detection_pct, threshold
    );
}

fn palette(amp: f32, state: &SimState) -> Color32 {
    let start = state.paut.palette_start_pct;
    let range = state.paut.palette_range_pct.max(1.0);
    let normalized = ((amp - start) / range * 100.0).clamp(0.0, 100.0);
    let t = normalized / 100.0;
    if t < 0.03 {
        Color32::from_rgb(4, 14, 31)
    } else if t < 0.18 {
        let u = (t - 0.03) / 0.15;
        Color32::from_rgb(8, (35.0 + 70.0 * u) as u8, (90.0 + 150.0 * u) as u8)
    } else if t < 0.38 {
        let u = (t - 0.18) / 0.20;
        Color32::from_rgb(0, (120.0 + 100.0 * u) as u8, (245.0 - 100.0 * u) as u8)
    } else if t < 0.62 {
        let u = (t - 0.38) / 0.24;
        Color32::from_rgb((30.0 + 225.0 * u) as u8, (220.0 + 30.0 * u) as u8, 35)
    } else if t < 0.86 {
        let u = (t - 0.62) / 0.24;
        Color32::from_rgb(255, (245.0 - 205.0 * u) as u8, 20)
    } else {
        let u = ((t - 0.86) / 0.14).clamp(0.0, 1.0);
        Color32::from_rgb(255, (45.0 + 210.0 * u) as u8, (30.0 + 225.0 * u) as u8)
    }
}

fn panel(p: &egui::Painter, rect: Rect, title: &str, light: bool) -> Rect {
    let bg = if light {
        Color32::from_rgb(246, 248, 251)
    } else {
        Color32::from_rgb(7, 15, 24)
    };
    let border = if light {
        Color32::from_rgb(183, 193, 207)
    } else {
        Color32::from_rgb(61, 82, 104)
    };
    let text = if light {
        Color32::from_rgb(33, 45, 61)
    } else {
        Color32::from_rgb(211, 226, 240)
    };
    p.rect(
        rect,
        CornerRadius::same(4),
        bg,
        Stroke::new(1.0_f32, border),
        StrokeKind::Inside,
    );
    p.text(
        Pos2::new(rect.left() + 7.0, rect.top() + 6.0),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(10.0),
        text,
    );
    Rect::from_min_max(
        Pos2::new(rect.left() + 5.0, rect.top() + 22.0),
        Pos2::new(rect.right() - 5.0, rect.bottom() - 5.0),
    )
}

fn draw_grid(p: &egui::Painter, rect: Rect, light: bool) {
    let c = if light {
        Color32::from_gray(215)
    } else {
        Color32::from_rgb(31, 54, 73)
    };
    for i in 1..10 {
        let x = egui::lerp(rect.left()..=rect.right(), i as f32 / 10.0);
        p.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(0.5_f32, c),
        );
    }
    for i in 1..5 {
        let y = egui::lerp(rect.top()..=rect.bottom(), i as f32 / 5.0);
        p.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(0.5_f32, c),
        );
    }
}

fn draw_ascan(p: &egui::Painter, rect: Rect, state: &SimState, frame: &PautFrame, light: bool) {
    let plot = panel(
        p,
        rect,
        &format!("A-SCAN  •  {:.1}°  •  Gate A", frame.selected_angle_deg),
        light,
    );
    draw_grid(p, plot, light);
    let gate_start = (state.amp_gate.start_mm / state.range_mm.max(1.0)).clamp(0.0, 1.0);
    let gate_end = ((state.amp_gate.start_mm + state.amp_gate.width_mm) / state.range_mm.max(1.0))
        .clamp(0.0, 1.0);
    let gy = egui::lerp(plot.bottom()..=plot.top(), state.amp_gate.level_pct / 100.0);
    p.line_segment(
        [
            Pos2::new(egui::lerp(plot.left()..=plot.right(), gate_start), gy),
            Pos2::new(egui::lerp(plot.left()..=plot.right(), gate_end), gy),
        ],
        Stroke::new(1.5_f32, Color32::from_rgb(235, 55, 52)),
    );
    let max = frame.ascan.iter().fold(1.0_f32, |m, v| m.max(v.abs()));
    let pts: Vec<Pos2> = frame
        .ascan
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = egui::lerp(
                plot.left()..=plot.right(),
                i as f32 / (frame.ascan.len() - 1).max(1) as f32,
            );
            let y = egui::lerp(plot.bottom()..=plot.top(), (v.abs() / max).clamp(0.0, 1.0));
            Pos2::new(x, y)
        })
        .collect();
    p.add(egui::Shape::line(
        pts,
        Stroke::new(1.4_f32, Color32::from_rgb(255, 214, 51)),
    ));
}

fn draw_matrix(
    p: &egui::Painter,
    rect: Rect,
    data: &[Vec<f32>],
    state: &SimState,
    title: &str,
    light: bool,
) {
    let plot = panel(p, rect, title, light);
    if data.is_empty() || data[0].is_empty() {
        return;
    }
    let rows = data.len();
    let cols = data[0].len();
    let cw = plot.width() / cols as f32;
    let ch = plot.height() / rows as f32;
    for (iy, row) in data.iter().enumerate() {
        for (ix, &amp) in row.iter().enumerate() {
            let cell = Rect::from_min_size(
                Pos2::new(plot.left() + ix as f32 * cw, plot.top() + iy as f32 * ch),
                Vec2::new(cw + 0.5, ch + 0.5),
            );
            p.rect_filled(cell, CornerRadius::ZERO, palette(amp.abs(), state));
        }
    }
}

fn draw_sscan(p: &egui::Painter, rect: Rect, state: &SimState, frame: &PautFrame, light: bool) {
    let plot = panel(
        p,
        rect,
        "S-SCAN  •  True Depth  •  Sectorial focal laws",
        light,
    );
    if frame.sscan.is_empty() {
        return;
    }
    let origin = Pos2::new(plot.center().x, plot.top() + 3.0);
    let radius = plot.height().min(plot.width() * 0.58);
    let depth_stride = 3usize;
    for (li, law) in frame.sscan.iter().enumerate() {
        let a = frame.law_angles[li].to_radians();
        let next_a = if li + 1 < frame.law_angles.len() {
            frame.law_angles[li + 1].to_radians()
        } else {
            a + state.paut.angle_step_deg.to_radians()
        };
        for si in (0..law.len().saturating_sub(depth_stride)).step_by(depth_stride) {
            let r0 = radius * si as f32 / law.len() as f32;
            let r1 = radius * (si + depth_stride) as f32 / law.len() as f32;
            let pt =
                |ang: f32, r: f32| Pos2::new(origin.x + r * ang.sin(), origin.y + r * ang.cos());
            let cell_amp = law[si..(si + depth_stride).min(law.len())]
                .iter()
                .fold(0.0_f32, |m, v| m.max(v.abs()));
            p.add(egui::Shape::convex_polygon(
                vec![pt(a, r0), pt(next_a, r0), pt(next_a, r1), pt(a, r1)],
                palette(cell_amp, state),
                Stroke::NONE,
            ));
        }
    }
    let selected = frame.selected_angle_deg.to_radians();
    p.line_segment(
        [
            origin,
            Pos2::new(
                origin.x + radius * selected.sin(),
                origin.y + radius * selected.cos(),
            ),
        ],
        Stroke::new(1.2_f32, Color32::WHITE),
    );
}

fn draw_readings(ui: &mut egui::Ui, state: &SimState, frame: &PautFrame) {
    let indication_detected = frame.max_amp_pct >= state.amp_gate.level_pct;
    let reading = |value: f32| {
        if indication_detected {
            format!("{value:.2} mm")
        } else {
            "—".to_owned()
        }
    };
    let acquired_until = state
        .paut
        .acquired_until_mm
        .unwrap_or(if state.paut.data_complete {
            state.paut.scan_end_mm
        } else {
            state.paut.scan_cursor_mm
        });
    let recorded_pct = if state.paut.data_complete {
        100.0
    } else {
        100.0
            * ((acquired_until - state.paut.scan_start_mm)
                / (state.paut.scan_end_mm - state.paut.scan_start_mm).max(1.0))
            .clamp(0.0, 1.0)
    };
    ui.heading("READINGS");
    ui.separator();
    for (key, value, color) in [
        (
            "A%",
            format!("{:.1}%", frame.max_amp_pct),
            Color32::from_rgb(255, 204, 45),
        ),
        (
            "DA",
            reading(frame.max_depth_mm),
            Color32::from_rgb(93, 208, 255),
        ),
        (
            "PA",
            reading(frame.max_sound_path_mm),
            Color32::from_rgb(93, 208, 255),
        ),
        (
            "SA",
            reading(frame.max_surface_mm),
            Color32::from_rgb(93, 208, 255),
        ),
        (
            "Angle",
            format!("{:.1}°", frame.selected_angle_deg),
            Color32::from_rgb(135, 239, 155),
        ),
        (
            "Recorded",
            format!("{recorded_pct:.0}%"),
            Color32::from_rgb(135, 239, 155),
        ),
        (
            "Est. beam",
            format!("{:.0}%", frame.coverage_pct),
            Color32::from_rgb(135, 239, 155),
        ),
    ] {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(key).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(value).color(color).strong());
            });
        });
    }
    ui.separator();
    ui.label(format!("Scan  {:.2} mm", state.paut.scan_cursor_mm));
    ui.label(format!("Index {:.2} mm", state.paut.index_cursor_mm));
    ui.label(format!(
        "Aperture {} / {}",
        state.paut.aperture, state.paut.elements
    ));
    if frame.missed_pulse_warning {
        ui.add_space(8.0);
        ui.colored_label(
            Color32::from_rgb(255, 95, 72),
            "⚠ Scan speed exceeds acquisition resolution",
        );
    }
}

pub fn draw_omniscan_workspace(ui: &mut egui::Ui, state: &mut SimState, frame: &PautFrame) -> bool {
    let light = state.theme == ThemeMode::Light;
    let mut changed = false;
    let rect = ui.available_rect_before_wrap();
    let p = ui.painter_at(rect);
    let housing = if light {
        Color32::from_rgb(214, 220, 228)
    } else {
        Color32::from_rgb(31, 38, 46)
    };
    let screen = if light {
        Color32::from_rgb(235, 239, 244)
    } else {
        Color32::from_rgb(5, 10, 16)
    };
    p.rect(
        rect,
        CornerRadius::same(9),
        housing,
        Stroke::new(1.0_f32, Color32::from_gray(90)),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(7.0);
    p.rect_filled(inner, CornerRadius::same(5), screen);

    let toolbar = Rect::from_min_max(inner.min, Pos2::new(inner.right(), inner.top() + 38.0));
    let bottom = Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() - 37.0), inner.max);
    let body = Rect::from_min_max(
        Pos2::new(inner.left(), toolbar.bottom()),
        Pos2::new(inner.right(), bottom.top()),
    );
    let top_bg = if light {
        Color32::from_rgb(249, 250, 252)
    } else {
        Color32::from_rgb(20, 31, 43)
    };
    p.rect_filled(toolbar, CornerRadius::ZERO, top_bg);
    p.rect_filled(bottom, CornerRadius::ZERO, top_bg);
    let fg = if light {
        Color32::from_rgb(27, 40, 56)
    } else {
        Color32::from_rgb(224, 235, 245)
    };
    p.text(
        Pos2::new(toolbar.left() + 11.0, toolbar.center().y),
        Align2::LEFT_CENTER,
        "OMNISCAN X3  •  MXU PA/UT",
        FontId::proportional(12.5),
        fg,
    );
    p.text(
        Pos2::new(toolbar.left() + 205.0, toolbar.center().y),
        Align2::LEFT_CENTER,
        format!(
            "Gain {:.1} dB   Angle {:.1}°   {}",
            state.gain_db,
            frame.selected_angle_deg,
            state.paut.scan_type.label()
        ),
        FontId::proportional(10.5),
        fg,
    );
    p.text(
        Pos2::new(toolbar.right() - 10.0, toolbar.center().y),
        Align2::RIGHT_CENTER,
        format!(
            "{}   {:.0}°C   GR-1",
            state.paut.layout.label(),
            state.advanced.temperature_c
        ),
        FontId::proportional(10.5),
        Color32::from_rgb(92, 205, 255),
    );

    let readings_w = 154.0_f32.min(body.width() * 0.23);
    let readings_rect =
        Rect::from_min_max(Pos2::new(body.right() - readings_w, body.top()), body.max);
    let display = Rect::from_min_max(
        body.min,
        Pos2::new(readings_rect.left() - 3.0, body.bottom()),
    );

    ui.scope_builder(
        egui::UiBuilder::new().max_rect(readings_rect.shrink(7.0)),
        |ui| {
            draw_readings(ui, state, frame);
        },
    );

    match state.paut.layout {
        PautLayout::Abcs => {
            let mid_x = display.center().x;
            let mid_y = display.center().y;
            draw_ascan(
                &p,
                Rect::from_min_max(display.min, Pos2::new(mid_x, mid_y)),
                state,
                frame,
                light,
            );
            draw_matrix(
                &p,
                Rect::from_min_max(
                    Pos2::new(mid_x, display.top()),
                    Pos2::new(display.right(), mid_y),
                ),
                &frame.cscan,
                state,
                "C-SCAN  •  Gate A amplitude",
                light,
            );
            draw_matrix(
                &p,
                Rect::from_min_max(
                    Pos2::new(display.left(), mid_y),
                    Pos2::new(mid_x, display.bottom()),
                ),
                &frame.bscan,
                state,
                "B-SCAN  •  Scan vs sound path",
                light,
            );
            draw_sscan(
                &p,
                Rect::from_min_max(Pos2::new(mid_x, mid_y), display.max),
                state,
                frame,
                light,
            );
        }
        PautLayout::Acs => {
            let top_h = display.height() * 0.36;
            let mid_x = display.center().x;
            draw_ascan(
                &p,
                Rect::from_min_max(display.min, Pos2::new(mid_x, display.top() + top_h)),
                state,
                frame,
                light,
            );
            draw_matrix(
                &p,
                Rect::from_min_max(
                    Pos2::new(mid_x, display.top()),
                    Pos2::new(display.right(), display.top() + top_h),
                ),
                &frame.cscan,
                state,
                "C-SCAN  •  Gate A amplitude",
                light,
            );
            draw_sscan(
                &p,
                Rect::from_min_max(
                    Pos2::new(display.left(), display.top() + top_h),
                    display.max,
                ),
                state,
                frame,
                light,
            );
        }
        PautLayout::As => {
            let split = display.left() + display.width() * 0.34;
            draw_ascan(
                &p,
                Rect::from_min_max(display.min, Pos2::new(split, display.bottom())),
                state,
                frame,
                light,
            );
            draw_sscan(
                &p,
                Rect::from_min_max(Pos2::new(split, display.top()), display.max),
                state,
                frame,
                light,
            );
        }
        PautLayout::Tfm => {
            let split = display.left() + display.width() * 0.30;
            draw_ascan(
                &p,
                Rect::from_min_max(display.min, Pos2::new(split, display.bottom())),
                state,
                frame,
                light,
            );
            draw_matrix(
                &p,
                Rect::from_min_max(Pos2::new(split, display.top()), display.max),
                &frame.tfm,
                state,
                &format!(
                    "TFM END VIEW  •  {}  •  live envelope",
                    state.paut.tfm_wave_set.label()
                ),
                light,
            );
        }
    }

    ui.scope_builder(
        egui::UiBuilder::new().max_rect(bottom.shrink2(Vec2::new(8.0, 4.0))),
        |ui| {
            ui.horizontal(|ui| {
                let play = if state.paut.acquisition_running {
                    "⏸ Pause"
                } else if state.paut.data_complete {
                    "▶ New scan"
                } else if state
                    .paut
                    .acquired_until_mm
                    .unwrap_or(state.paut.scan_start_mm)
                    > state.paut.scan_start_mm
                {
                    "▶ Continue"
                } else {
                    "▶ Start scan"
                };
                if ui.button(play).clicked() {
                    if state.paut.data_complete {
                        state.paut.scan_cursor_mm = state.paut.scan_start_mm;
                        state.paut.acquired_until_mm = Some(state.paut.scan_start_mm - 0.01);
                        state.paut.data_complete = false;
                        state.paut.acquisition_running = true;
                    } else {
                        state.paut.acquisition_running = !state.paut.acquisition_running;
                        if state.paut.acquisition_running {
                            state.paut.scan_cursor_mm = state
                                .paut
                                .acquired_until_mm
                                .unwrap_or(state.paut.scan_start_mm);
                        }
                    }
                    changed = true;
                }
                if ui.button("⟳ Reset scan").clicked() {
                    state.paut.scan_cursor_mm = state.paut.scan_start_mm;
                    state.paut.acquired_until_mm = Some(state.paut.scan_start_mm - 0.01);
                    state.paut.data_complete = false;
                    state.paut.acquisition_running = false;
                    changed = true;
                }
                if ui.button("Auto 80%").clicked() {
                    if frame.max_amp_pct > 0.5 {
                        state.gain_db = (state.gain_db + 20.0 * (80.0 / frame.max_amp_pct).log10())
                            .clamp(0.0, 80.0);
                    }
                    state.paut.auto_80 = true;
                    changed = true;
                }
                ui.toggle_value(&mut state.tcg_enabled, "TCG");
                ui.label(format!("Scan {:.1} mm", state.paut.scan_cursor_mm));
                ui.label(format!("Index {:.1} mm", state.paut.index_cursor_mm));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("EVIDENT • simulated training interface")
                            .small()
                            .color(fg),
                    );
                });
            });
        },
    );

    ui.allocate_rect(rect, Sense::hover());
    changed
}

pub fn draw_paut_controls(ui: &mut egui::Ui, state: &mut SimState) -> bool {
    let mut changed = false;
    ui.heading("PAUT setup");
    ui.separator();

    egui::ComboBox::from_label("Law configuration")
        .selected_text(state.paut.scan_type.label())
        .show_ui(ui, |ui| {
            for mode in [
                PautScanType::Sectorial,
                PautScanType::Linear,
                PautScanType::Compound,
                PautScanType::Tfm,
            ] {
                changed |= ui
                    .selectable_value(&mut state.paut.scan_type, mode, mode.label())
                    .changed();
            }
        });
    if state.paut.scan_type == PautScanType::Tfm {
        state.paut.layout = PautLayout::Tfm;
    }
    egui::ComboBox::from_label("Display layout")
        .selected_text(state.paut.layout.label())
        .show_ui(ui, |ui| {
            for layout in [
                PautLayout::Abcs,
                PautLayout::Acs,
                PautLayout::As,
                PautLayout::Tfm,
            ] {
                changed |= ui
                    .selectable_value(&mut state.paut.layout, layout, layout.label())
                    .changed();
            }
        });

    ui.collapsing("Probe & aperture", |ui| {
        changed |= ui
            .add(egui::Slider::new(&mut state.paut.elements, 16..=128).text("Elements"))
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(
                    &mut state.paut.first_element,
                    1..=state.paut.elements - state.paut.aperture.min(state.paut.elements) + 1,
                )
                .text("First element"),
            )
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut state.paut.aperture, 4..=64).text("Active aperture"))
            .changed();
        state.paut.aperture = state.paut.aperture.min(state.paut.elements);
        state.paut.first_element = state
            .paut
            .first_element
            .min(state.paut.elements - state.paut.aperture + 1);
        changed |= ui
            .add(egui::Slider::new(&mut state.frequency_mhz, 1.0..=15.0).text("Frequency MHz"))
            .changed();
    });
    ui.collapsing("Focal laws", |ui| {
        changed |= ui
            .add(egui::Slider::new(&mut state.paut.start_angle_deg, 0.0..=80.0).text("Start angle"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut state.paut.end_angle_deg, 10.0..=89.0).text("End angle"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut state.paut.angle_step_deg, 0.5..=5.0).text("Angle step"))
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.paut.selected_angle_deg, 0.0..=89.0)
                    .text("Selected law"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.paut.focus_depth_mm, 1.0..=100.0)
                    .text("Focus depth mm"),
            )
            .changed();
    });
    ui.collapsing("Encoded acquisition", |ui| {
        changed |= ui
            .add(
                egui::Slider::new(
                    &mut state.paut.scan_cursor_mm,
                    state.paut.scan_start_mm..=state.paut.scan_end_mm,
                )
                .text("Scan cursor"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.paut.index_cursor_mm, -60.0..=60.0)
                    .text("Index cursor"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.paut.scan_resolution_mm, 0.25..=5.0)
                    .text("Scan resolution"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.paut.index_resolution_mm, 0.5..=10.0)
                    .text("Index resolution"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.advanced.scan_speed_mm_s, 1.0..=300.0)
                    .text("Scan speed mm/s"),
            )
            .changed();
    });
    ui.collapsing("Gates & palette", |ui| {
        changed |= ui
            .add(
                egui::Slider::new(&mut state.amp_gate.start_mm, 0.0..=state.range_mm)
                    .text("Gate A start"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.amp_gate.width_mm, 1.0..=state.range_mm)
                    .text("Gate A width"),
            )
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut state.amp_gate.level_pct, 2.0..=95.0).text("Gate A level"))
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.paut.palette_start_pct, 0.0..=80.0)
                    .text("Palette start"),
            )
            .changed();
        changed |= ui
            .add(
                egui::Slider::new(&mut state.paut.palette_range_pct, 10.0..=200.0)
                    .text("Palette range"),
            )
            .changed();
    });
    if state.paut.scan_type == PautScanType::Tfm || state.paut.layout == PautLayout::Tfm {
        ui.collapsing("FMC / TFM", |ui| {
            ui.label(
                "Geometry illustration. FMC capture and wave-set reconstruction are not simulated.",
            );
            changed |= ui
                .checkbox(&mut state.paut.tfm_envelope, "Live envelope processing")
                .changed();
        });
    }
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("Calibrate velocity").clicked() {
            state.velocity_ms = state.true_material_vel_ms();
            state.status_notice = "PAUT velocity calibration applied".into();
            changed = true;
        }
        if ui.button("Calibrate wedge delay").clicked() {
            state.zero_offset_us = state.true_wedge_delay_us();
            state.status_notice = "PAUT wedge-delay calibration applied".into();
            changed = true;
        }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paut_frame_has_synchronized_scan_dimensions_and_signal() {
        let mut state = SimState::default();
        state.setup_training_stage(7);
        let frame = compute_paut_frame(&state);

        assert_eq!(frame.ascan.len(), ASCAN_SAMPLES);
        assert_eq!(frame.sscan.len(), frame.law_angles.len());
        assert!(frame.sscan.iter().all(|law| law.len() == IMAGE_SAMPLES));
        assert_eq!(frame.bscan.len(), BSCAN_LINES);
        assert!(frame.bscan.iter().all(|line| line.len() == IMAGE_SAMPLES));
        assert_eq!(frame.cscan.len(), CSCAN_INDEX);
        assert!(frame.cscan.iter().all(|line| line.len() == CSCAN_SCAN));
        assert_eq!(frame.tfm.len(), TFM_Z);
        assert!(frame.tfm.iter().all(|line| line.len() == TFM_X));
        assert!(frame.ascan.iter().any(|sample| sample.abs() > 0.01));
    }

    #[test]
    fn encoded_cscan_only_reveals_acquired_columns() {
        let mut state = SimState::default();
        state.setup_training_stage(7);
        state.paut.data_complete = false;
        state.paut.scan_cursor_mm = state.paut.scan_start_mm;
        let partial = compute_paut_frame(&state);
        assert!(partial
            .cscan
            .iter()
            .all(|row| row[1..].iter().all(|&v| v == 0.0)));

        state.paut.data_complete = true;
        let complete = compute_paut_frame(&state);
        assert!(complete
            .cscan
            .iter()
            .any(|row| row[1..].iter().any(|&v| v > 0.0)));
    }

    #[test]
    fn new_lab_has_no_encoded_data_and_review_does_not_acquire() {
        let mut state = SimState::default();
        state.setup_training_stage(7);
        assert!(!state.paut.acquisition_running);
        assert!(!state.paut.data_complete);
        assert!(compute_paut_frame(&state)
            .cscan
            .iter()
            .flatten()
            .all(|value| *value == 0.0));

        state.paut.acquired_until_mm = Some(0.0);
        let acquired = compute_paut_frame(&state).cscan;
        state.paut.scan_cursor_mm = state.paut.scan_end_mm;
        assert_eq!(acquired, compute_paut_frame(&state).cscan);
    }

    #[test]
    fn linear_laws_sweep_aperture_while_sectorial_laws_sweep_angle() {
        let mut state = SimState::default();
        state.setup_training_stage(7);
        let sectorial = compute_paut_frame(&state);
        state.paut.scan_type = PautScanType::Linear;
        let linear = compute_paut_frame(&state);
        assert_ne!(sectorial.law_angles, linear.law_angles);
        assert!(linear
            .law_angles
            .iter()
            .all(|angle| *angle == linear.law_angles[0]));
        assert_ne!(sectorial.sscan, linear.sscan);
    }
}
