// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

pub use crate::catalog::*;
use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use std::path::Path;

fn default_session_generator() -> String {
    crate::branding::SESSION_GENERATOR_TAG.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibration_is_bound_to_probe_wedge_material_and_temperature() {
        let mut state = SimState::default();
        assert!(!state.calibration_is_valid());
        state.auto_calibrate_probe();
        assert!(state.calibration_is_valid());
        state.zero_offset_us += 0.1;
        assert!(!state.calibration_is_valid());
        state.auto_calibrate_probe();
        state.velocity_ms += 10.0;
        assert!(!state.calibration_is_valid());
        state.auto_calibrate_probe();

        state.apply_probe_preset(ProbeCatalogId::OlympusA109S);
        assert!(!state.calibration_is_valid());
        state.auto_calibrate_probe();
        assert!(state.calibration_is_valid());

        state.advanced.temperature_c += 8.0;
        assert!(!state.calibration_is_valid());
    }

    #[test]
    fn reopening_workspaces_preserves_inspection_setup() {
        let mut state = SimState::default();
        state.open_paut_workspace();
        assert_eq!(state.probe_id, ProbeCatalogId::PautArray64);
        state.paut.focus_depth_mm = 30.0;
        state.open_tofd_workspace();
        state.tx_x_mm = -42.0;
        state.open_paut_workspace();
        assert_eq!(state.paut.focus_depth_mm, 30.0);
        state.open_tofd_workspace();
        assert_eq!(state.tx_x_mm, -42.0);
    }

    #[test]
    fn circumferential_response_fades_smoothly_at_defect_edge() {
        let mut defect = Defect::empty(1);
        defect.enabled = true;
        defect.segments = vec![([0.0, 4.0], [1.0, 8.0])];
        defect.circ_start_mm = 100.0;
        defect.circ_length_mm = 20.0;
        let circ = 500.0;

        assert_eq!(defect.circumferential_weight(110.0, circ, 10.0), 1.0);
        let edge_fade = defect.circumferential_weight(125.0, circ, 10.0);
        assert!(edge_fade > 0.0 && edge_fade < 1.0);
        assert_eq!(defect.circumferential_weight(140.0, circ, 10.0), 0.0);
    }

    #[test]
    fn instructor_challenge_scores_correct_diagnosis() {
        let mut state = SimState::default();
        state.challenge.draft_kind = DefectKind::SlagInclusion;
        state.plant_instructor_defect();
        state.start_blind_challenge();
        state.challenge.guess = Some(DefectKind::SlagInclusion);
        state.submit_defect_guess();

        assert!(state.challenge.correct);
        assert_eq!(state.challenge.score, 1);
        assert!(state.hide_defects);
    }
}

pub const RULER_HALF_SPAN_MM: f32 = 130.0;
pub const TRUE_VEL_STEEL_L_MS: f32 = 5920.0;
pub const TRUE_VEL_PERSPEX_MS: f32 = 2730.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeMode {
    PulseEcho,
    DualElement,
    ThroughTransmission,
    TandemPitchCatch,
}

impl ProbeMode {
    pub fn short_xt_label(self) -> &'static str {
        match self {
            Self::PulseEcho => "P/E",
            Self::DualElement => "Dual",
            Self::ThroughTransmission => "Thru",
            Self::TandemPitchCatch => "Tndm",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::PulseEcho => Self::DualElement,
            Self::DualElement => Self::ThroughTransmission,
            Self::ThroughTransmission => Self::TandemPitchCatch,
            Self::TandemPitchCatch => Self::PulseEcho,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimMode {
    Manual,
    Corrosion,
    Tofd,
    Strip,
    Paut,
    Rast,
    Tky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PautScanType {
    Sectorial,
    Linear,
    Compound,
    Tfm,
}

impl PautScanType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sectorial => "Sectorial S-scan",
            Self::Linear => "Linear E-scan",
            Self::Compound => "Compound scan",
            Self::Tfm => "FMC / TFM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PautLayout {
    Abcs,
    Acs,
    As,
    Tfm,
}

impl PautLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::Abcs => "A-B-C-S",
            Self::Acs => "A-C-S",
            Self::As => "A-S",
            Self::Tfm => "A-TFM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TfmWaveSet {
    Ll,
    Tt,
    Tttt,
    Ttt,
}

impl TfmWaveSet {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ll => "L-L",
            Self::Tt => "T-T",
            Self::Tttt => "TT-TT",
            Self::Ttt => "TT-T",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvancedPhysics {
    pub probe_skew_deg: f32,
    pub probe_tilt_deg: f32,
    pub probe_lift_mm: f32,
    pub couplant_uniformity: f32,
    pub couplant_bubbles: f32,
    pub scan_speed_mm_s: f32,
    pub mode_conversion: bool,
    pub crack_tip_diffraction: bool,
    pub surface_wave: bool,
    pub anisotropy_pct: f32,
    pub cladding_enabled: bool,
    pub cladding_thickness_mm: f32,
    pub irregular_flaws: bool,
    pub corrosion_years: f32,
    pub corrosion_rate_mm_year: f32,
    pub immersion_enabled: bool,
    pub water_path_mm: f32,
    pub temperature_c: f32,
    pub beam_volume_3d: bool,
    pub pod_trials: u16,
    pub pod_detection_pct: f32,
}

impl Default for AdvancedPhysics {
    fn default() -> Self {
        Self {
            probe_skew_deg: 0.0,
            probe_tilt_deg: 0.0,
            probe_lift_mm: 0.0,
            couplant_uniformity: 0.94,
            couplant_bubbles: 0.04,
            scan_speed_mm_s: 35.0,
            mode_conversion: true,
            crack_tip_diffraction: true,
            surface_wave: false,
            anisotropy_pct: 0.0,
            cladding_enabled: false,
            cladding_thickness_mm: 3.0,
            irregular_flaws: true,
            corrosion_years: 0.0,
            corrosion_rate_mm_year: 0.12,
            immersion_enabled: false,
            water_path_mm: 25.0,
            temperature_c: 20.0,
            beam_volume_3d: true,
            pod_trials: 100,
            pod_detection_pct: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PautSettings {
    pub scan_type: PautScanType,
    pub layout: PautLayout,
    pub elements: u16,
    pub first_element: u16,
    pub aperture: u16,
    pub start_angle_deg: f32,
    pub end_angle_deg: f32,
    pub angle_step_deg: f32,
    pub focus_depth_mm: f32,
    pub selected_angle_deg: f32,
    pub scan_start_mm: f32,
    pub scan_end_mm: f32,
    pub scan_resolution_mm: f32,
    pub index_length_mm: f32,
    pub index_resolution_mm: f32,
    pub scan_cursor_mm: f32,
    pub index_cursor_mm: f32,
    pub acquisition_running: bool,
    pub data_complete: bool,
    #[serde(default)]
    pub acquired_until_mm: Option<f32>,
    pub merged_bscan: bool,
    pub gate_i_enabled: bool,
    pub gate_i_start_mm: f32,
    pub gate_i_width_mm: f32,
    pub palette_start_pct: f32,
    pub palette_range_pct: f32,
    pub tfm_wave_set: TfmWaveSet,
    pub tfm_envelope: bool,
    pub auto_80: bool,
}

impl Default for PautSettings {
    fn default() -> Self {
        Self {
            scan_type: PautScanType::Sectorial,
            layout: PautLayout::Abcs,
            elements: 64,
            first_element: 1,
            aperture: 16,
            start_angle_deg: 40.0,
            end_angle_deg: 75.0,
            angle_step_deg: 1.0,
            focus_depth_mm: 12.0,
            selected_angle_deg: 60.0,
            scan_start_mm: -80.0,
            scan_end_mm: 80.0,
            scan_resolution_mm: 1.0,
            index_length_mm: 120.0,
            index_resolution_mm: 2.0,
            scan_cursor_mm: 0.0,
            index_cursor_mm: 25.0,
            acquisition_running: false,
            data_complete: false,
            acquired_until_mm: Some(-80.01),
            merged_bscan: true,
            gate_i_enabled: true,
            gate_i_start_mm: 0.5,
            gate_i_width_mm: 8.0,
            palette_start_pct: 0.0,
            palette_range_pct: 100.0,
            tfm_wave_set: TfmWaveSet::Tt,
            tfm_envelope: true,
            auto_80: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalBlock {
    None,
    V1,
    V2,
    Asme,
    StepWedge,
    CorrosionBlock,
}

impl CalBlock {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Test Specimen",
            Self::V1 => "IIW Type 1 / V1 (ISO 2400)",
            Self::V2 => "V2 Miniature (ISO 7963)",
            Self::Asme => "ASME Sec V Basic Block (T-434.2.1)",
            Self::StepWedge => "5-Step Wedge (5–25 mm)",
            Self::CorrosionBlock => "Corrosion & Pitting Step Block",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Specimen3D {
    PipeWeld,
    PipeSeamless,
    Elbow90,
    Elbow45,
    Tee,
    FlatPlate,
}

impl Specimen3D {
    pub fn label(self) -> &'static str {
        match self {
            Self::PipeWeld => "Pipe Weld",
            Self::PipeSeamless => "Seamless Pipe (Thickness/Corr)",
            Self::Elbow90 => "Elbow 90°",
            Self::Elbow45 => "Elbow 45°",
            Self::Tee => "Pipe TEE",
            Self::FlatPlate => "Flat Plate Weld",
        }
    }

    pub fn has_weld(self) -> bool {
        !matches!(self, Self::PipeSeamless)
    }

    pub fn all() -> [Self; 6] {
        [
            Self::PipeWeld,
            Self::PipeSeamless,
            Self::Elbow90,
            Self::Elbow45,
            Self::Tee,
            Self::FlatPlate,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewportLayout {
    Split3d2d,
    Full3d,
    Full2d,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RectifyMode {
    FullWave,
    HalfPos,
    HalfNeg,
    Rf,
}

impl RectifyMode {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::FullWave => "Full",
            Self::HalfPos => "Half+",
            Self::HalfNeg => "Half-",
            Self::Rf => "RF",
        }
    }

    pub fn icon_char(self) -> &'static str {
        match self {
            Self::FullWave => "F",
            Self::HalfPos => "+H",
            Self::HalfNeg => "-H",
            Self::Rf => "RF",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::FullWave => Self::HalfPos,
            Self::HalfPos => Self::HalfNeg,
            Self::HalfNeg => Self::Rf,
            Self::Rf => Self::FullWave,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum XtMenuPage {
    Main,
    Cal,
    Gates,
    Pulser,
    Rcvr,
    MeasSetup, // Houses DAC/TCG & Echo-to-Echo just like real EPOCH XT!
    DisplaySetup,
    InstrSetup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum XtActiveParam {
    Gain,
    Range,
    Delay,
    Velocity,
    Zero,
    Angle,
    Thickness,
    Reject,
    Prf,
    Energy,
    Damping,
    Frequency,
    Filter,
    Rectify,
    Gate1Start,
    Gate1Width,
    Gate1Level,
    Gate2Start,
    Gate2Width,
    Gate2Level,
    CalRef1,
    CalRef2,
}

impl XtActiveParam {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gain => "Gain",
            Self::Range => "Range",
            Self::Delay => "Delay",
            Self::Velocity => "Vel",
            Self::Zero => "Zero",
            Self::Angle => "Angle",
            Self::Thickness => "Thick",
            Self::Reject => "Reject",
            Self::Prf => "PRF",
            Self::Energy => "Energy",
            Self::Damping => "Damping",
            Self::Frequency => "Freq",
            Self::Filter => "Filter",
            Self::Rectify => "Rect",
            Self::Gate1Start => "G1 Start",
            Self::Gate1Width => "G1 Width",
            Self::Gate1Level => "G1 Level",
            Self::Gate2Start => "G2 Start",
            Self::Gate2Width => "G2 Width",
            Self::Gate2Level => "G2 Level",
            Self::CalRef1 => "CAL S1 (Zero)",
            Self::CalRef2 => "CAL S2 (Vel)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeftDrawerTab {
    None,
    Project,
    ProbeAndWedge,
    SpecimenAndMaterial,
    DefectAndCorrosion,
    Instructor,
    TrainingGuide,
    AdvancedPhysics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeldPrep {
    SingleV,
    DoubleV,
    JBevel,
    NarrowGap,
    Compound,
}

impl WeldPrep {
    pub fn label(self) -> &'static str {
        match self {
            Self::SingleV => "Single-V Butt (60°)",
            Self::DoubleV => "Double-V (X-Groove)",
            Self::JBevel => "J-Bevel / U-Groove",
            Self::NarrowGap => "Narrow Gap",
            Self::Compound => "Compound Bevel",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorMapScheme {
    Classic,
    MultiColor,
    Thermal,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::enum_variant_names)]
pub enum TkyDrawing {
    TJoint,
    YJoint,
    KJoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefectKind {
    PlanarLof,
    RootIncompletePen,
    RootCrack,
    ToeCrack,
    VolumetricPorosity,
    SlagInclusion,
    Lamination,
    SideDrilledHole,
    FlatBottomHole,
    CorrosionPitting,
    GeneralWallLoss,
}

#[allow(dead_code)]
impl DefectKind {
    pub fn all() -> [Self; 11] {
        [
            Self::PlanarLof,
            Self::RootIncompletePen,
            Self::RootCrack,
            Self::ToeCrack,
            Self::VolumetricPorosity,
            Self::SlagInclusion,
            Self::Lamination,
            Self::SideDrilledHole,
            Self::FlatBottomHole,
            Self::CorrosionPitting,
            Self::GeneralWallLoss,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PlanarLof => "Sidewall Lack of Fusion",
            Self::RootIncompletePen => "Incomplete Root Penetration",
            Self::RootCrack => "Longitudinal Root Crack",
            Self::ToeCrack => "Surface Toe Crack",
            Self::VolumetricPorosity => "Gas Porosity Cluster",
            Self::SlagInclusion => "Slag Inclusion",
            Self::Lamination => "Mid-Wall Lamination",
            Self::SideDrilledHole => "Artificial SDH (Hole)",
            Self::FlatBottomHole => "Artificial FBH (Blind Hole)",
            Self::CorrosionPitting => "Internal Pitting Corrosion",
            Self::GeneralWallLoss => "General Corrosion / Erosion",
        }
    }

    pub fn color_2d(self) -> Color32 {
        match self {
            Self::CorrosionPitting | Self::GeneralWallLoss => Color32::from_rgb(245, 145, 35),
            Self::SideDrilledHole | Self::FlatBottomHole => Color32::from_rgb(45, 215, 255),
            Self::Lamination => Color32::from_rgb(225, 90, 245),
            _ => Color32::from_rgb(245, 50, 50),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Defect {
    pub id: u8,
    pub enabled: bool,
    pub kind: DefectKind,
    pub segments: Vec<([f32; 2], [f32; 2])>,
    /// Diameter (mm) for SDH / FBH / Pitting, or wall-loss depth (mm) for GeneralWallLoss
    #[serde(default = "default_def_dia")]
    pub size_mm: f32,
    pub circ_start_mm: f32,
    pub circ_length_mm: f32,
    pub reflectivity: f32,
}

fn default_def_dia() -> f32 {
    3.0
}

impl Defect {
    pub fn empty(id: u8) -> Self {
        Self {
            id,
            enabled: false,
            kind: DefectKind::PlanarLof,
            segments: Vec::new(),
            size_mm: 3.0,
            circ_start_mm: 15.0 + (id as f32 - 1.0) * 35.0,
            circ_length_mm: 40.0,
            reflectivity: 0.92,
        }
    }

    pub fn center_xy(&self) -> [f32; 2] {
        if self.segments.is_empty() {
            return [0.0, 8.0];
        }
        let (a, b) = self.segments[0];
        [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
    }

    pub fn covers_circ(&self, pos_mm: f32, circ_mm: f32) -> bool {
        if !self.enabled || self.segments.is_empty() || self.circ_length_mm <= 0.1 {
            return false;
        }
        let p = pos_mm.rem_euclid(circ_mm);
        let s = self.circ_start_mm.rem_euclid(circ_mm);
        let e = s + self.circ_length_mm;
        if e <= circ_mm {
            p >= s && p <= e
        } else {
            p >= s || p <= (e - circ_mm)
        }
    }

    /// Smooth circumferential overlap between a finite probe footprint and the
    /// defect extent. Avoids physically impossible one-frame echo jumps at the
    /// leading/trailing edge of a defect while scanning around a pipe.
    pub fn circumferential_weight(&self, pos_mm: f32, circ_mm: f32, footprint_mm: f32) -> f32 {
        if !self.enabled || self.segments.is_empty() || self.circ_length_mm <= 0.1 {
            return 0.0;
        }
        let circ = circ_mm.max(1.0);
        let center = (self.circ_start_mm + self.circ_length_mm * 0.5).rem_euclid(circ);
        let signed = (pos_mm.rem_euclid(circ) - center + circ * 0.5).rem_euclid(circ) - circ * 0.5;
        let outside = (signed.abs() - self.circ_length_mm * 0.5).max(0.0);
        if outside <= f32::EPSILON {
            return 1.0;
        }
        let margin = footprint_mm.max(0.5);
        let t = (1.0 - outside / margin).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn vertical_tips(&self) -> Option<([f32; 2], [f32; 2])> {
        let mut top: Option<[f32; 2]> = None;
        let mut bot: Option<[f32; 2]> = None;
        for &(a, b) in &self.segments {
            for pt in [a, b] {
                if top.is_none_or(|t| pt[1] < t[1]) {
                    top = Some(pt);
                }
                if bot.is_none_or(|t| pt[1] > t[1]) {
                    bot = Some(pt);
                }
            }
        }
        top.zip(bot)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Gate {
    pub start_mm: f32,
    pub width_mm: f32,
    pub level_pct: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct DacPoint {
    pub sound_path_mm: f32,
    pub amp_pct: f32,
    pub ref_gain_db: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RastMark {
    pub range_mm: f32,
    pub angle_deg: f32,
    pub amp_pct: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BscanSample {
    pub x_mm: f32,
    pub thickness_mm: f32,
    pub amp_pct: f32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AutoCalState {
    pub ref1_mm: f32,
    pub ref2_mm: f32,
    pub t1_captured_us: Option<f32>,
    pub t2_captured_us: Option<f32>,
    pub zero_probe_calibrated: bool,
    pub angle_index_verified: bool,
    pub angle_beam_verified: bool,
    pub shear_range_calibrated: bool,
    #[serde(default)]
    pub dac_calibrated: bool,
    #[serde(default)]
    pub calibrated_probe: Option<ProbeCatalogId>,
    #[serde(default)]
    pub calibrated_wedge: Option<WedgeShoe>,
    #[serde(default)]
    pub calibrated_material: Option<SpecMaterial>,
    #[serde(default)]
    pub calibrated_probe_mode: Option<ProbeMode>,
    #[serde(default)]
    pub calibrated_temperature_c: Option<i16>,
    #[serde(default)]
    pub calibrated_true_angle_deg: Option<f32>,
    #[serde(default)]
    pub calibrated_true_delay_us: Option<f32>,
    #[serde(default)]
    pub calibrated_true_velocity_ms: Option<f32>,
    #[serde(default)]
    pub calibrated_instrument_velocity_ms: Option<f32>,
    #[serde(default)]
    pub calibrated_instrument_zero_us: Option<f32>,
    #[serde(default)]
    pub automatic: bool,
}

impl Default for AutoCalState {
    fn default() -> Self {
        Self {
            ref1_mm: 100.0,
            ref2_mm: 200.0,
            t1_captured_us: None,
            t2_captured_us: None,
            zero_probe_calibrated: false,
            angle_index_verified: false,
            angle_beam_verified: false,
            shear_range_calibrated: false,
            dac_calibrated: false,
            calibrated_probe: None,
            calibrated_wedge: None,
            calibrated_material: None,
            calibrated_probe_mode: None,
            calibrated_temperature_c: None,
            calibrated_true_angle_deg: None,
            calibrated_true_delay_us: None,
            calibrated_true_velocity_ms: None,
            calibrated_instrument_velocity_ms: None,
            calibrated_instrument_zero_us: None,
            automatic: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TrainingRole {
    #[default]
    FreePractice,
    Instructor,
    Student,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DefectChallenge {
    pub role: TrainingRole,
    pub active: bool,
    pub target_slot: usize,
    pub guess: Option<DefectKind>,
    pub submitted: bool,
    pub correct: bool,
    pub attempts: u32,
    pub score: u32,
    pub draft_kind: DefectKind,
    pub draft_axial_mm: f32,
    pub draft_depth_mm: f32,
    pub draft_circ_mm: f32,
    pub draft_length_mm: f32,
    pub draft_size_mm: f32,
    pub draft_reflectivity: f32,
}

impl Default for DefectChallenge {
    fn default() -> Self {
        Self {
            role: TrainingRole::FreePractice,
            active: false,
            target_slot: 0,
            guess: None,
            submitted: false,
            correct: false,
            attempts: 0,
            score: 0,
            draft_kind: DefectKind::PlanarLof,
            draft_axial_mm: 0.0,
            draft_depth_mm: 9.0,
            draft_circ_mm: 120.0,
            draft_length_mm: 45.0,
            draft_size_mm: 4.0,
            draft_reflectivity: 0.9,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimState {
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub advanced: AdvancedPhysics,
    #[serde(default)]
    pub paut: PautSettings,
    #[serde(default)]
    pub paut_opened: bool,
    #[serde(default)]
    pub tofd_opened: bool,
    pub mode: SimMode,
    pub cal_block: CalBlock,
    /// V1 block options: flat 25mm thickness, open Ø50mm hole vs Perspex insert, or flipped bottom face
    pub v1_flat_25mm: bool,
    pub v1_perspex_insert: bool,
    pub v1_flipped_bottom: bool,
    /// V2 block material (1018 Carbon Steel or SS 304 like user's real V2 block!) & hole Ø (5.0 or 1.5 mm)
    pub v2_material: SpecMaterial,
    pub v2_hole_5mm: bool,

    pub specimen_3d: Specimen3D,
    pub viewport_layout: ViewportLayout,
    pub left_drawer: LeftDrawerTab,

    /// Real Material & Couplant Physics
    pub material: SpecMaterial,
    pub couplant: CouplantType,
    pub contact_pressure: f32,
    pub surface_roughness_ra_um: f32,
    /// Optional external paint/epoxy coating thickness (mm) — tests Echo-to-Echo mode!
    pub coating_thickness_mm: f32,

    /// Real Transducer & Wedge ("Sepatu") Configuration
    pub probe_id: ProbeCatalogId,
    pub crystal_dia_mm: f32,
    pub probe_bandwidth_pct: f32,
    pub wedge_shoe: WedgeShoe,
    pub fine_angle_offset_deg: f32,
    pub probe_mode: ProbeMode,
    pub probe_dir_right: bool,
    pub num_skips: u8,

    /// Probe positions
    pub tx_x_mm: f32,
    pub rx_x_mm: f32,
    pub scan_pos_mm: f32,

    /// Authentic Olympus EPOCH XT Instrument Parameters
    pub powered_on: bool,
    pub gain_db: f32,
    pub gain_step_db: f32,
    pub ref_gain_db: f32,
    pub range_mm: f32,
    pub x_shift_mm: f32, // Display Delay (mm)
    pub suppression_pct: f32,
    pub velocity_ms: f32,
    pub zero_offset_us: f32,
    pub inst_angle_deg: f32,
    pub inst_thickness_mm: f32,
    pub frequency_mhz: f32,
    pub prf_hz: u16,
    pub pulser_voltage_v: f32,
    pub damping_ohm: u16,
    pub filter_band: XtFilterBand,
    pub rectify_mode: RectifyMode,
    pub unit_imperial_inch: bool,
    pub echo_to_echo: bool,
    pub zoom_gate1: bool,
    pub second_fn: bool,
    pub xt_menu_page: XtMenuPage,
    pub xt_active_param: XtActiveParam,
    pub auto_cal: AutoCalState,
    #[serde(default)]
    pub challenge: DefectChallenge,

    pub show_ut_set: bool,
    pub peak_memory: bool,
    pub peak_hold: bool,
    pub freeze_ascan: bool,
    pub grid_dots_style: bool,

    /// Real DAC & TCG (Time-Corrected Gain)
    pub dac_enabled: bool,
    pub tcg_enabled: bool,
    pub dac_setup_mode: bool,
    pub dac_show_6db: bool,
    pub dac_show_14db: bool,
    pub dac_transfer_db: f32,
    pub dac_points: Vec<DacPoint>,

    /// Gates
    pub amp_gate: Gate, // Gate 1 (Red)
    pub transit_gate: Gate, // Gate 2 (Cyan/Yellow)
    pub color_map_scheme: ColorMapScheme,

    /// ASME B36.10M Pipe Schedule & Weld Geometry
    pub pipe_nps: PipeNps,
    pub pipe_schedule: PipeSchedule,
    pub weld_prep: WeldPrep,
    pub wall_thickness_mm: f32,
    pub pipe_diameter_inch: f32,
    pub flush_cap: bool,
    pub flush_root: bool,
    pub root_corrosion: bool,
    pub misalignment_mm: f32,

    /// 3D Camera & Visuals
    pub cam_yaw_deg: f32,
    pub cam_pitch_deg: f32,
    pub cam_zoom: f32,
    pub xray_alpha: f32,
    pub show_3d_probe: bool,
    pub show_3d_wireframe: bool,

    /// Tool toggles & live B-scan
    pub show_beam: bool,
    pub damp_cap: bool,
    pub hide_defects: bool,
    pub defect_edit_mode: bool,
    pub selected_defect_slot: usize,
    pub show_plot_overlay: bool,
    pub show_size_tool: bool,
    pub show_radiograph: bool,
    pub show_acc_rej: bool,
    pub show_bscan_strip: bool,
    pub show_about: bool,
    pub show_help: bool,

    pub tky_drawing: TkyDrawing,
    pub tky_scale: f32,
    pub tky_probe_t: f32,

    #[serde(default = "default_session_generator")]
    pub _generator: String,

    pub defects: Vec<Defect>,
    pub rast_marks: Vec<RastMark>,
    #[serde(skip)]
    pub bscan_trace: Vec<BscanSample>,
    #[serde(skip)]
    pub live_time_s: f64,
    pub status_notice: String,
}

impl Default for SimState {
    fn default() -> Self {
        let mut defects: Vec<Defect> = (1..=8).map(Defect::empty).collect();
        defects[0] = Defect {
            id: 1,
            enabled: true,
            kind: DefectKind::PlanarLof,
            // Aligned on the 30° Single-V fusion face so a 60° shear wave strikes it at 90° specular incidence!
            segments: vec![([5.4, 6.0], [2.6, 11.2])],
            size_mm: 5.8,
            circ_start_mm: 5.0,
            circ_length_mm: 75.0,
            reflectivity: 1.0,
        };
        defects[1] = Defect {
            id: 2,
            enabled: true,
            kind: DefectKind::CorrosionPitting,
            segments: vec![([38.0, 14.5], [46.0, 18.26])],
            size_mm: 3.8,
            circ_start_mm: 0.0,
            circ_length_mm: 140.0,
            reflectivity: 0.80,
        };

        let nps = PipeNps::Nps6;
        let sched = PipeSchedule::Sch160;
        let wt = sched.wall_thickness_mm(nps).unwrap_or(18.26);

        Self {
            theme: ThemeMode::Dark,
            advanced: AdvancedPhysics::default(),
            paut: PautSettings::default(),
            paut_opened: false,
            tofd_opened: false,
            mode: SimMode::Manual,
            cal_block: CalBlock::None,
            v1_flat_25mm: false,
            v1_perspex_insert: false, // Matches user's IIW Type 1 1018 Steel open-hole block by default!
            v1_flipped_bottom: false,
            v2_material: SpecMaterial::Stainless304, // Matches user's V2 SS 304 block photo!
            v2_hole_5mm: true,

            specimen_3d: Specimen3D::PipeWeld,
            viewport_layout: ViewportLayout::Split3d2d,
            left_drawer: LeftDrawerTab::ProbeAndWedge,

            material: SpecMaterial::CarbonSteel1018,
            couplant: CouplantType::Ultragel,
            contact_pressure: 0.88,
            surface_roughness_ra_um: 3.2,
            coating_thickness_mm: 0.0,

            probe_id: ProbeCatalogId::OlympusA540S_60,
            crystal_dia_mm: 12.7,
            probe_bandwidth_pct: 62.0,
            wedge_shoe: WedgeShoe::Rexolite60,
            fine_angle_offset_deg: 0.0,
            probe_mode: ProbeMode::PulseEcho,
            probe_dir_right: true,
            num_skips: 3,

            // On IIW V1 (300mm), x_local = +50.0 mm is x_block = 200.0 mm (R100 center)!
            tx_x_mm: -35.0,
            rx_x_mm: 28.0,
            scan_pos_mm: 25.0,

            powered_on: true,
            gain_db: 38.0,
            gain_step_db: 0.5,
            ref_gain_db: 38.0,
            range_mm: 250.0,
            x_shift_mm: 0.0,
            suppression_pct: 0.0,
            velocity_ms: 3200.0, // Uncalibrated initial setting (real is 3251 m/s in CS1018)
            zero_offset_us: 0.0, // Uncalibrated initial Zero (real Rexolite60 wedge delay is 7.85 µs)
            inst_angle_deg: 60.0,
            inst_thickness_mm: wt,
            frequency_mhz: 2.25,
            prf_hz: 120,
            pulser_voltage_v: 200.0,
            damping_ohm: 150,
            filter_band: XtFilterBand::Std_1_5_8_5,
            rectify_mode: RectifyMode::FullWave,
            unit_imperial_inch: false,
            echo_to_echo: false,
            zoom_gate1: false,
            second_fn: false,
            xt_menu_page: XtMenuPage::Main,
            xt_active_param: XtActiveParam::Gain,
            auto_cal: AutoCalState::default(),
            challenge: DefectChallenge::default(),

            show_ut_set: true,
            peak_memory: false,
            peak_hold: false,
            freeze_ascan: false,
            grid_dots_style: true,

            dac_enabled: false,
            tcg_enabled: false,
            dac_setup_mode: false,
            dac_show_6db: true,
            dac_show_14db: true,
            dac_transfer_db: 0.0,
            dac_points: Vec::new(),

            amp_gate: Gate {
                start_mm: 8.0,
                width_mm: 105.0,
                level_pct: 30.0,
                enabled: true,
            },
            transit_gate: Gate {
                start_mm: 175.0,
                width_mm: 55.0,
                level_pct: 25.0,
                enabled: false,
            },
            color_map_scheme: ColorMapScheme::Classic,

            pipe_nps: nps,
            pipe_schedule: sched,
            weld_prep: WeldPrep::SingleV,
            wall_thickness_mm: wt,
            pipe_diameter_inch: nps.nominal_inch(),
            flush_cap: false,
            flush_root: false,
            root_corrosion: false,
            misalignment_mm: 0.0,

            cam_yaw_deg: -24.0,
            cam_pitch_deg: 20.0,
            cam_zoom: 1.0,
            xray_alpha: 0.82,
            show_3d_probe: true,
            show_3d_wireframe: false,

            show_beam: true,
            damp_cap: false,
            hide_defects: false,
            defect_edit_mode: false,
            selected_defect_slot: 0,
            show_plot_overlay: false,
            show_size_tool: false,
            show_radiograph: false,
            show_acc_rej: false,
            show_bscan_strip: false,
            show_about: false,
            show_help: false,

            tky_drawing: TkyDrawing::KJoint,
            tky_scale: 1.0,
            tky_probe_t: 0.45,

            _generator: default_session_generator(),

            defects,
            rast_marks: Vec::new(),
            bscan_trace: Vec::new(),
            live_time_s: 0.0,
            status_notice: "Probe mounted on pipe. Calibration required: choose probe, then run manual or Auto Cal before evaluating indications.".into(),
        }
    }
}

impl SimState {
    pub fn open_paut_workspace(&mut self) {
        if !self.paut_opened {
            self.setup_training_stage(7);
        } else {
            self.mode = SimMode::Paut;
            self.show_ut_set = false;
            self.left_drawer = LeftDrawerTab::None;
        }
    }

    pub fn open_tofd_workspace(&mut self) {
        if !self.tofd_opened {
            let half = self.tofd_optimal_pcs_mm() * 0.5;
            self.tx_x_mm = -half;
            self.rx_x_mm = half;
            self.tofd_opened = true;
        }
        self.mode = SimMode::Tofd;
        self.cal_block = CalBlock::None;
        self.viewport_layout = ViewportLayout::Full2d;
    }
    /// Material currently under the transducer (Calibration blocks have their own certified alloys!)
    pub fn active_material(&self) -> SpecMaterial {
        match self.cal_block {
            CalBlock::None
            | CalBlock::Asme
            | CalBlock::CorrosionBlock
            | CalBlock::V1
            | CalBlock::StepWedge => self.material,
            CalBlock::V2 => self.v2_material,
        }
    }

    pub fn is_compression_probe(&self) -> bool {
        !self.wedge_shoe.is_angled()
    }

    /// True physical refracted beam angle (deg) in the active material via Snell's Law!
    pub fn true_beam_angle_deg(&self) -> f32 {
        let (ang, _) = self.wedge_shoe.snell_refraction_in(self.active_material());
        if ang <= 0.01 {
            0.0
        } else {
            let texture_bend = self.advanced.anisotropy_pct
                * 0.055
                * self.advanced.probe_skew_deg.to_radians().sin();
            (ang + self.fine_angle_offset_deg + self.advanced.probe_tilt_deg + texture_bend)
                .clamp(5.0, 85.0)
        }
    }

    /// True wave velocity (m/s) in the active material for the active wave mode (Longitudinal vs Shear)
    pub fn true_material_vel_ms(&self) -> f32 {
        let mat = self.active_material();
        let base = if self.is_compression_probe() {
            mat.v_long_ms()
        } else {
            mat.v_shear_ms()
        };
        // A compact steel/alloy temperature model for training. The coefficient is
        // deliberately conservative and keeps the simulator stable over -20..250 C.
        let temp_factor = 1.0 - 0.00045 * (self.advanced.temperature_c - 20.0);
        let texture_factor = 1.0
            + 0.0015
                * self.advanced.anisotropy_pct
                * (2.0 * self.advanced.probe_skew_deg.to_radians()).cos();
        base * temp_factor.clamp(0.86, 1.04) * texture_factor.clamp(0.94, 1.06)
    }

    /// True physical round-trip delay inside wearplate / delay-line / wedge (µs)
    pub fn true_wedge_delay_us(&self) -> f32 {
        let immersion_us = if self.advanced.immersion_enabled {
            2000.0 * self.advanced.water_path_mm.max(0.0) / 1480.0
        } else {
            0.0
        };
        self.wedge_shoe.true_wedge_delay_us() + immersion_us
    }

    fn calibration_profile_matches(&self) -> bool {
        self.auto_cal.calibrated_probe == Some(self.probe_id)
            && self.auto_cal.calibrated_wedge == Some(self.wedge_shoe)
            && self.auto_cal.calibrated_material == Some(self.material)
            && self.auto_cal.calibrated_probe_mode == Some(self.probe_mode)
            && self
                .auto_cal
                .calibrated_temperature_c
                .is_some_and(|t| (t as f32 - self.advanced.temperature_c).abs() <= 5.0)
            && self
                .auto_cal
                .calibrated_true_angle_deg
                .is_some_and(|value| (value - self.true_beam_angle_deg()).abs() <= 0.25)
            && self
                .auto_cal
                .calibrated_true_delay_us
                .is_some_and(|value| (value - self.true_wedge_delay_us()).abs() <= 0.03)
            && self
                .auto_cal
                .calibrated_true_velocity_ms
                .is_some_and(|value| (value - self.true_material_vel_ms()).abs() <= 12.0)
            && self
                .auto_cal
                .calibrated_instrument_velocity_ms
                .map_or(true, |value| (value - self.velocity_ms).abs() <= 1.0)
            && self
                .auto_cal
                .calibrated_instrument_zero_us
                .map_or(true, |value| (value - self.zero_offset_us).abs() <= 0.01)
    }

    pub fn calibration_is_valid(&self) -> bool {
        let range_ok = if self.is_compression_probe() {
            self.auto_cal.zero_probe_calibrated
        } else {
            self.auto_cal.shear_range_calibrated && self.auto_cal.angle_beam_verified
        };
        range_ok && self.calibration_profile_matches()
    }

    pub fn calibration_requirement(&self) -> &'static str {
        if self.is_compression_probe() {
            if self.probe_mode == ProbeMode::DualElement {
                "Dual-element zero / V-path calibration"
            } else {
                "0° velocity and probe-zero calibration"
            }
        } else {
            "Angle-beam index, refracted angle, range and wedge-delay calibration"
        }
    }

    fn store_calibration_profile(&mut self, automatic: bool) {
        self.auto_cal.calibrated_probe = Some(self.probe_id);
        self.auto_cal.calibrated_wedge = Some(self.wedge_shoe);
        self.auto_cal.calibrated_material = Some(self.material);
        self.auto_cal.calibrated_probe_mode = Some(self.probe_mode);
        self.auto_cal.calibrated_temperature_c = Some(self.advanced.temperature_c.round() as i16);
        self.auto_cal.calibrated_true_angle_deg = Some(self.true_beam_angle_deg());
        self.auto_cal.calibrated_true_delay_us = Some(self.true_wedge_delay_us());
        self.auto_cal.calibrated_true_velocity_ms = Some(self.true_material_vel_ms());
        self.auto_cal.calibrated_instrument_velocity_ms = Some(self.velocity_ms);
        self.auto_cal.calibrated_instrument_zero_us = Some(self.zero_offset_us);
        self.auto_cal.automatic = automatic;
    }

    pub fn auto_calibrate_probe(&mut self) {
        self.velocity_ms = self.true_material_vel_ms();
        self.zero_offset_us = self.true_wedge_delay_us();
        self.inst_angle_deg = self.true_beam_angle_deg();
        self.inst_thickness_mm = self.wall_thickness_mm;
        self.auto_cal.t1_captured_us = None;
        self.auto_cal.t2_captured_us = None;
        if self.is_compression_probe() {
            self.auto_cal.zero_probe_calibrated = true;
            self.auto_cal.shear_range_calibrated = false;
            self.auto_cal.angle_index_verified = true;
            self.auto_cal.angle_beam_verified = true;
        } else {
            self.auto_cal.zero_probe_calibrated = false;
            self.auto_cal.shear_range_calibrated = true;
            self.auto_cal.angle_index_verified = true;
            self.auto_cal.angle_beam_verified = true;
        }
        self.store_calibration_profile(true);
        self.status_notice = format!(
            "AUTO CAL complete: {} | velocity {:.0} m/s | zero {:.3} µs | angle {:.1}°",
            self.probe_id.label(),
            self.velocity_ms,
            self.zero_offset_us,
            self.inst_angle_deg
        );
    }

    pub fn auto_build_dac(&mut self) {
        if !self.calibration_is_valid() {
            self.auto_calibrate_probe();
        }
        let max_path = self.range_mm.max(60.0);
        let first = if self.is_compression_probe() {
            self.wall_thickness_mm.max(5.0)
        } else {
            (self.wall_thickness_mm / self.true_beam_angle_deg().to_radians().cos().max(0.15))
                .max(12.0)
        };
        let mut paths = vec![first, first * 2.0, first * 3.0, first * 4.0];
        paths.retain(|p| *p <= max_path * 0.95);
        if paths.len() < 3 {
            paths = vec![max_path * 0.20, max_path * 0.45, max_path * 0.75];
        }
        let attenuation =
            self.active_material().atten_db_per_mm_4mhz() * (self.frequency_mhz / 4.0).powf(1.2);
        let p0 = paths[0].max(1.0);
        self.ref_gain_db = self.gain_db;
        self.dac_points = paths
            .into_iter()
            .map(|path| {
                let spread = (p0 / path.max(p0)).sqrt();
                let loss_db = attenuation * (path - p0).max(0.0);
                DacPoint {
                    sound_path_mm: path,
                    amp_pct: (80.0 * spread * 10.0_f32.powf(-loss_db / 20.0)).clamp(8.0, 80.0),
                    ref_gain_db: self.ref_gain_db,
                }
            })
            .collect();
        self.dac_enabled = true;
        self.dac_setup_mode = false;
        self.auto_cal.dac_calibrated = true;
        self.status_notice = format!(
            "AUTO DAC complete: {} reference points at {:.1} dB reference gain",
            self.dac_points.len(),
            self.ref_gain_db
        );
    }

    pub fn auto_calibrate_all(&mut self) {
        self.auto_calibrate_probe();
        self.auto_build_dac();
    }

    pub fn begin_manual_calibration(&mut self) {
        self.mode = SimMode::Manual;
        self.couplant = CouplantType::Ultragel;
        self.auto_cal = if self.is_compression_probe() {
            AutoCalState {
                ref1_mm: 5.0,
                ref2_mm: 25.0,
                ..Default::default()
            }
        } else {
            AutoCalState {
                ref1_mm: 100.0,
                ref2_mm: 200.0,
                ..Default::default()
            }
        };
        self.dac_enabled = false;
        self.dac_points.clear();
        self.velocity_ms = self.true_material_vel_ms() * 0.96;
        self.zero_offset_us = 0.0;
        self.xt_menu_page = XtMenuPage::Cal;
        if self.is_compression_probe() {
            self.cal_block = CalBlock::StepWedge;
            self.tx_x_mm = -80.0;
            self.range_mm = 50.0;
            self.amp_gate = Gate {
                start_mm: 2.5,
                width_mm: 10.0,
                level_pct: 30.0,
                enabled: true,
            };
        } else {
            self.cal_block = CalBlock::V1;
            self.tx_x_mm = 42.0;
            self.range_mm = 250.0;
            self.amp_gate = Gate {
                start_mm: 85.0,
                width_mm: 45.0,
                level_pct: 30.0,
                enabled: true,
            };
        }
        self.status_notice = format!(
            "Manual calibration started for {} on {}. Capture S1 then S2 without changing gain.",
            self.probe_id.label(),
            self.material.short_label()
        );
    }

    pub fn effective_angle_deg(&self) -> f32 {
        if self.is_compression_probe() {
            0.0
        } else {
            self.inst_angle_deg.clamp(0.0, 85.0)
        }
    }

    pub fn active_velocity_ms(&self) -> f32 {
        self.velocity_ms.clamp(1200.0, 8000.0)
    }

    pub fn pipe_od_mm(&self) -> f32 {
        self.pipe_nps.od_mm()
    }

    pub fn pipe_circumference_mm(&self) -> f32 {
        (self.pipe_od_mm() * std::f32::consts::PI).max(120.0)
    }

    pub fn tofd_optimal_pcs_mm(&self) -> f32 {
        let ang = self.true_beam_angle_deg().max(45.0).to_radians();
        self.wall_thickness_mm * ang.tan() * (4.0 / 3.0)
    }

    /// Near-field (Fresnel zone) length N = D^2 * f / (4 * V) in mm
    pub fn near_field_mm(&self) -> f32 {
        let d = self.crystal_dia_mm.clamp(4.0, 32.0);
        let f_mhz = self.frequency_mhz.clamp(0.5, 15.0);
        let v_mm_us = self.true_material_vel_ms() / 1000.0;
        (d * d * f_mhz) / (4.0 * v_mm_us)
    }

    /// True -6 dB beam divergence half-angle sin(gamma) = 0.514 * V / (f * D) in degrees
    pub fn beam_half_angle_deg(&self) -> f32 {
        let d = self.crystal_dia_mm.clamp(4.0, 32.0);
        let f_mhz = self.frequency_mhz.clamp(0.5, 15.0);
        let v_mm_us = self.true_material_vel_ms() / 1000.0;
        let sin_g = (0.514 * v_mm_us / (f_mhz * d)).clamp(0.02, 0.48);
        sin_g.asin().to_degrees()
    }

    pub fn apply_probe_preset(&mut self, preset: ProbeCatalogId) {
        self.probe_id = preset;
        let (freq, dia, bw, shoe) = preset.specs();
        self.frequency_mhz = freq;
        self.crystal_dia_mm = dia;
        self.probe_bandwidth_pct = bw;
        self.wedge_shoe = shoe;
        self.probe_mode = if shoe.is_dual_tr() {
            ProbeMode::DualElement
        } else {
            ProbeMode::PulseEcho
        };
        self.inst_angle_deg = shoe.nominal_steel_deg();
        // Auto-select sensible receiver filter band matching transducer frequency
        self.filter_band = if freq <= 1.5 {
            XtFilterBand::Low_0_5_4_0
        } else if freq >= 7.5 {
            XtFilterBand::High_5_0_15_0
        } else {
            XtFilterBand::Std_1_5_8_5
        };
        let (true_deg, _) = shoe.snell_refraction_in(self.active_material());
        self.status_notice = format!(
            "Mounted {} | Ø{:.1}mm {:.2}MHz | True Angle in {}: {:.1}°, Wedge Delay: {:.2}µs",
            preset.label(),
            dia,
            freq,
            self.active_material().short_label(),
            true_deg,
            shoe.true_wedge_delay_us()
        );
    }

    pub fn apply_pipe_schedule(&mut self) {
        self.pipe_diameter_inch = self.pipe_nps.nominal_inch();
        if let Some(wt) = self.pipe_schedule.wall_thickness_mm(self.pipe_nps) {
            self.wall_thickness_mm = wt;
            self.inst_thickness_mm = wt;
        }
    }

    pub fn time_us_to_display_mm(&self, t_us: f32) -> f32 {
        (t_us - self.zero_offset_us) * (self.active_velocity_ms() / 2000.0)
    }

    pub fn display_mm_to_time_us(&self, s_mm: f32) -> f32 {
        self.zero_offset_us + s_mm * (2000.0 / self.active_velocity_ms())
    }

    pub fn format_len(&self, mm: f32) -> String {
        if self.unit_imperial_inch {
            format!("{:.3}", mm / 25.4)
        } else {
            format!("{:.2}", mm)
        }
    }

    pub fn unit_str(&self) -> &'static str {
        if self.unit_imperial_inch {
            "in"
        } else {
            "mm"
        }
    }

    pub fn dac_level_at(&self, sound_path_mm: f32) -> Option<f32> {
        if !self.dac_enabled
            || self.dac_points.len() < 2
            || (self.cal_block == CalBlock::None && !self.calibration_is_valid())
        {
            return None;
        }
        let pts = &self.dac_points;
        if sound_path_mm < pts.first()?.sound_path_mm - 2.0
            || sound_path_mm > pts.last()?.sound_path_mm + 15.0
        {
            return None;
        }
        let gain_mult =
            10.0_f32.powf((self.gain_db - self.ref_gain_db - self.dac_transfer_db) / 20.0);
        let clamped_s = sound_path_mm.clamp(pts.first()?.sound_path_mm, pts.last()?.sound_path_mm);
        for w in pts.windows(2) {
            let a = w[0];
            let b = w[1];
            if clamped_s >= a.sound_path_mm && clamped_s <= b.sound_path_mm {
                let span = (b.sound_path_mm - a.sound_path_mm).max(0.01);
                let t = (clamped_s - a.sound_path_mm) / span;
                let la = a.amp_pct.max(1.0).ln();
                let lb = b.amp_pct.max(1.0).ln();
                let base_amp = (la + t * (lb - la)).exp();
                return Some((base_amp * gain_mult).clamp(1.0, 110.0));
            }
        }
        None
    }

    pub fn solve_two_point_calibration(&mut self) {
        if let (Some(t1), Some(t2)) = (self.auto_cal.t1_captured_us, self.auto_cal.t2_captured_us) {
            let s1 = self.auto_cal.ref1_mm;
            let s2 = self.auto_cal.ref2_mm;
            let dt = t2 - t1;
            let ds = s2 - s1;
            if dt.abs() > 0.15 && ds.abs() > 1.0 && (dt * ds) > 0.0 {
                let v_cal = (2000.0 * ds / dt).clamp(1500.0, 7500.0);
                let z_cal = (t1 - 2000.0 * s1 / v_cal).clamp(-5.0, 35.0);
                self.velocity_ms = v_cal;
                self.zero_offset_us = z_cal;
                if self.is_compression_probe() {
                    self.auto_cal.zero_probe_calibrated = true;
                } else {
                    self.auto_cal.shear_range_calibrated = true;
                    self.auto_cal.angle_beam_verified = true;
                    self.auto_cal.angle_index_verified = true;
                }
                self.store_calibration_profile(false);
                self.status_notice = format!(
                    "EPOCH XT 2-PT CAL COMPLETE! Vel = {:.0} m/s, Zero = {:.3} µs (S1={:.1}mm, S2={:.1}mm)",
                    v_cal, z_cal, s1, s2
                );
            } else {
                self.status_notice =
                    "CAL Error: S2 must differ from S1 with two distinct gated echoes!".into();
            }
        }
    }

    /// Adds a realistic artificial defect or corrosion anomaly into the selected slot for training!
    pub fn add_artificial_defect_preset(&mut self, slot: usize, kind: DefectKind) {
        let idx = slot.min(self.defects.len().saturating_sub(1));
        let wt = self.wall_thickness_mm.max(6.0);
        let scan = self.scan_pos_mm;
        let (segs, size, len) = match kind {
            DefectKind::PlanarLof => (vec![([-3.2, wt * 0.35], [-1.0, wt * 0.65])], 3.5, 55.0),
            DefectKind::RootIncompletePen => (vec![([0.0, wt * 0.82], [0.0, wt])], 3.0, 60.0),
            DefectKind::RootCrack => (vec![([-1.2, wt * 0.72], [-0.4, wt])], 4.0, 45.0),
            DefectKind::ToeCrack => (vec![([7.5, 0.0], [6.2, wt * 0.25])], 3.0, 40.0),
            DefectKind::VolumetricPorosity => (
                vec![
                    ([-1.5, wt * 0.45], [1.2, wt * 0.52]),
                    ([0.5, wt * 0.55], [2.2, wt * 0.62]),
                ],
                2.5,
                35.0,
            ),
            DefectKind::SlagInclusion => (vec![([1.8, wt * 0.48], [3.5, wt * 0.58])], 3.2, 50.0),
            DefectKind::Lamination => (vec![([22.0, wt * 0.50], [52.0, wt * 0.50])], 30.0, 120.0),
            DefectKind::SideDrilledHole => {
                (vec![([25.0, wt * 0.50], [25.5, wt * 0.50])], 2.5, 90.0)
            }
            DefectKind::FlatBottomHole => (vec![([-35.0, wt * 0.65], [-35.0, wt])], 4.0, 20.0),
            DefectKind::CorrosionPitting => (vec![([32.0, wt * 0.68], [44.0, wt])], 4.2, 95.0),
            DefectKind::GeneralWallLoss => {
                (vec![([-58.0, wt * 0.62], [-22.0, wt])], wt * 0.38, 130.0)
            }
        };
        self.defects[idx] = Defect {
            id: (idx + 1) as u8,
            enabled: true,
            kind,
            segments: segs,
            size_mm: size,
            circ_start_mm: (scan - len * 0.5).rem_euclid(self.pipe_circumference_mm()),
            circ_length_mm: len,
            reflectivity: 0.95,
        };
        self.selected_defect_slot = idx;
        self.status_notice = format!(
            "Injected artificial defect in Slot #{}: {}",
            idx + 1,
            kind.label()
        );
    }

    pub fn plant_instructor_defect(&mut self) {
        let slot = self
            .challenge
            .target_slot
            .min(self.defects.len().saturating_sub(1));
        let kind = self.challenge.draft_kind;
        let wt = self.wall_thickness_mm.max(3.0);
        let x = self.challenge.draft_axial_mm.clamp(-120.0, 120.0);
        let z = self.challenge.draft_depth_mm.clamp(0.5, wt - 0.3);
        let size = self.challenge.draft_size_mm.clamp(0.5, wt * 0.9);
        let segments = match kind {
            DefectKind::PlanarLof => vec![(
                [x - size * 0.35, (z - size * 0.45).max(0.4)],
                [x + size * 0.35, (z + size * 0.45).min(wt)],
            )],
            DefectKind::RootIncompletePen => vec![([x, (wt - size).max(0.5)], [x, wt])],
            DefectKind::RootCrack => vec![(
                [x - size * 0.18, (wt - size).max(0.5)],
                [x + size * 0.08, wt],
            )],
            DefectKind::ToeCrack => vec![([x, 0.0], [x - size * 0.30, size.min(wt)])],
            DefectKind::VolumetricPorosity => vec![
                (
                    [x - size * 0.45, z - size * 0.12],
                    [x - size * 0.10, z + size * 0.10],
                ),
                (
                    [x + size * 0.05, z - size * 0.18],
                    [x + size * 0.38, z + size * 0.14],
                ),
                (
                    [x - size * 0.12, z + size * 0.18],
                    [x + size * 0.12, z + size * 0.36],
                ),
            ],
            DefectKind::SlagInclusion => vec![(
                [x - size * 0.60, z - size * 0.16],
                [x + size * 0.60, z + size * 0.16],
            )],
            DefectKind::Lamination => vec![([x - size, z], [x + size, z])],
            DefectKind::SideDrilledHole => vec![([x, z], [x + 0.2, z])],
            DefectKind::FlatBottomHole => vec![([x, z], [x, (z + size * 0.4).min(wt)])],
            DefectKind::CorrosionPitting => {
                vec![([x - size * 0.5, (wt - size).max(0.5)], [x + size * 0.5, wt])]
            }
            DefectKind::GeneralWallLoss => vec![(
                [
                    x - self.challenge.draft_length_mm * 0.5,
                    (wt - size).max(0.5),
                ],
                [x + self.challenge.draft_length_mm * 0.5, wt],
            )],
        };
        self.defects[slot] = Defect {
            id: (slot + 1) as u8,
            enabled: true,
            kind,
            segments,
            size_mm: size,
            circ_start_mm: self
                .challenge
                .draft_circ_mm
                .rem_euclid(self.pipe_circumference_mm()),
            circ_length_mm: self
                .challenge
                .draft_length_mm
                .clamp(2.0, self.pipe_circumference_mm()),
            reflectivity: self.challenge.draft_reflectivity.clamp(0.1, 1.3),
        };
        self.selected_defect_slot = slot;
        self.challenge.active = false;
        self.challenge.submitted = false;
        self.challenge.guess = None;
        self.hide_defects = false;
        self.status_notice = format!(
            "Instructor planted Slot #{} ({}) at axial {:.1} mm / depth {:.1} mm",
            slot + 1,
            kind.label(),
            x,
            z
        );
    }

    pub fn start_blind_challenge(&mut self) {
        self.challenge.role = TrainingRole::Student;
        self.challenge.active = true;
        self.challenge.submitted = false;
        self.challenge.correct = false;
        self.challenge.guess = None;
        self.hide_defects = true;
        self.cal_block = CalBlock::None;
        self.mode = SimMode::Manual;
        self.status_notice =
            "Blind defect challenge active: scan the full pipe, peak the indication, then submit your diagnosis."
                .into();
    }

    pub fn submit_defect_guess(&mut self) {
        let slot = self
            .challenge
            .target_slot
            .min(self.defects.len().saturating_sub(1));
        let answer = self.defects.get(slot).filter(|d| d.enabled).map(|d| d.kind);
        self.challenge.attempts += 1;
        self.challenge.correct = self.challenge.guess.is_some() && self.challenge.guess == answer;
        self.challenge.submitted = true;
        if self.challenge.correct {
            self.challenge.score += 1;
            self.status_notice = "Correct diagnosis. Defect location and geometry unlocked.".into();
        } else {
            self.status_notice = "Diagnosis not correct yet. Re-scan from both directions and compare echo dynamics.".into();
        }
    }

    pub fn setup_training_stage(&mut self, stage: u8) {
        self.mode = SimMode::Manual;
        self.couplant = CouplantType::Ultragel;
        self.echo_to_echo = false;
        self.zoom_gate1 = false;
        match stage {
            1 => {
                self.cal_block = CalBlock::StepWedge;
                self.material = SpecMaterial::CarbonSteel1018;
                self.apply_probe_preset(ProbeCatalogId::OlympusA109S);
                self.tx_x_mm = -80.0; // 5 mm step
                self.range_mm = 50.0;
                self.gain_db = 32.0;
                self.velocity_ms = 5550.0; // Uncalibrated!
                self.zero_offset_us = 0.0;
                self.amp_gate = Gate {
                    start_mm: 2.5,
                    width_mm: 10.0,
                    level_pct: 30.0,
                    enabled: true,
                };
                self.auto_cal = AutoCalState {
                    ref1_mm: 5.0,
                    ref2_mm: 25.0,
                    ..Default::default()
                };
                self.xt_menu_page = XtMenuPage::Cal;
                self.dac_enabled = false;
                self.status_notice = "Lab 1 (0° Step Wedge): Gate 1 on 5mm BWE -> F2 (CAL ZERO), move probe to 25mm step -> F4 (CAL VEL)!".into();
            }
            2 => {
                self.cal_block = CalBlock::V1;
                self.material = SpecMaterial::CarbonSteel1018;
                self.v1_flat_25mm = false;
                self.v1_flipped_bottom = false;
                self.apply_probe_preset(ProbeCatalogId::OlympusA540S_60);
                self.probe_dir_right = true;
                self.tx_x_mm = 42.0; // Near x_block=192mm so user peaks at x_block=200mm (+50)!
                self.range_mm = 250.0;
                self.gain_db = 38.0;
                self.velocity_ms = 3200.0;
                self.zero_offset_us = 0.0;
                self.amp_gate = Gate {
                    start_mm: 85.0,
                    width_mm: 45.0,
                    level_pct: 30.0,
                    enabled: true,
                };
                self.auto_cal = AutoCalState {
                    ref1_mm: 100.0,
                    ref2_mm: 200.0,
                    ..Default::default()
                };
                self.xt_menu_page = XtMenuPage::Cal;
                self.dac_enabled = false;
                self.status_notice = "Lab 2 (IIW V1): Peak R100 at 200mm index, run CAL ZERO (100) & CAL VEL (200), then aim left at Ø50 hole to verify Angle!".into();
            }
            3 => {
                self.cal_block = CalBlock::V2;
                self.v2_material = SpecMaterial::Stainless304;
                self.apply_probe_preset(ProbeCatalogId::OlympusA550SMini);
                self.probe_dir_right = true;
                self.tx_x_mm = 0.0;
                self.range_mm = 150.0;
                self.gain_db = 44.0;
                self.velocity_ms = 3250.0; // Notice V2 is SS304 (true V_S = 3100 m/s)!
                self.zero_offset_us = 0.0;
                self.amp_gate = Gate {
                    start_mm: 48.0,
                    width_mm: 28.0,
                    level_pct: 22.0,
                    enabled: true,
                };
                self.auto_cal = AutoCalState {
                    ref1_mm: 50.0,
                    ref2_mm: 125.0,
                    ..Default::default()
                };
                self.xt_menu_page = XtMenuPage::Cal;
                self.dac_enabled = false;
                self.status_notice = "Lab 3 (V2 SS 304): Calibrate miniature probe on R50 (50 & 125 mm) — discover SS304 velocity (3100 m/s) & Snell's angle shift!".into();
            }
            4 => {
                self.cal_block = CalBlock::Asme;
                self.material = SpecMaterial::CarbonSteel1018;
                self.apply_probe_preset(ProbeCatalogId::OlympusA540S_60);
                self.probe_dir_right = true;
                self.velocity_ms = self.true_material_vel_ms();
                self.zero_offset_us = self.true_wedge_delay_us();
                self.inst_angle_deg = self.true_beam_angle_deg();
                self.tx_x_mm = -28.0;
                self.range_mm = 100.0;
                self.gain_db = 42.0;
                self.amp_gate = Gate {
                    start_mm: 6.0,
                    width_mm: 24.0,
                    level_pct: 25.0,
                    enabled: true,
                };
                self.dac_points.clear();
                self.dac_setup_mode = true;
                self.dac_enabled = true;
                self.tcg_enabled = false;
                self.auto_cal.shear_range_calibrated = true;
                self.auto_cal.angle_index_verified = true;
                self.auto_cal.angle_beam_verified = true;
                self.store_calibration_profile(false);
                self.xt_menu_page = XtMenuPage::MeasSetup;
                self.status_notice = "Lab 4 (ASME DAC): Peak 1/4T SDH to 80% FSH -> F2 (Add Pt), keep Gain fixed & capture 1/2T & 3/4T -> F5 (Finish DAC)!".into();
            }
            5 => {
                self.mode = SimMode::Corrosion;
                self.cal_block = CalBlock::CorrosionBlock;
                self.material = SpecMaterial::CarbonSteel1018;
                self.apply_probe_preset(ProbeCatalogId::OlympusD790Dual);
                self.velocity_ms = self.true_material_vel_ms();
                self.zero_offset_us = self.true_wedge_delay_us();
                self.tx_x_mm = -30.0; // Positioned right over the 12.4 mm Erosion Bowl!
                self.range_mm = 50.0;
                self.gain_db = 38.0;
                self.show_bscan_strip = true;
                self.bscan_trace.clear();
                self.amp_gate = Gate {
                    start_mm: 4.0,
                    width_mm: 22.0,
                    level_pct: 22.0,
                    enabled: true,
                };
                self.auto_cal.zero_probe_calibrated = true;
                self.auto_cal.angle_index_verified = true;
                self.auto_cal.angle_beam_verified = true;
                self.store_calibration_profile(false);
                self.xt_menu_page = XtMenuPage::Main;
                self.status_notice = "Lab 5 (UT Thickness & Corrosion): Scan D790 Dual probe across steps, FBH pits & erosion wall loss with live B-Scan!".into();
            }
            6 => {
                self.cal_block = CalBlock::None;
                self.specimen_3d = Specimen3D::PipeWeld;
                self.material = SpecMaterial::CarbonSteel1018;
                self.apply_probe_preset(ProbeCatalogId::OlympusA540S_60);
                self.velocity_ms = self.true_material_vel_ms();
                self.zero_offset_us = self.true_wedge_delay_us();
                self.inst_angle_deg = self.true_beam_angle_deg();
                self.probe_dir_right = true;
                self.tx_x_mm = -11.2; // 60° shear beam strikes 30° Single-V fusion-face LOF at 90° normal incidence!
                self.scan_pos_mm = 25.0;
                self.range_mm = 100.0;
                self.gain_db = 44.0;
                self.ref_gain_db = 42.0;
                self.dac_points = vec![
                    DacPoint {
                        sound_path_mm: 10.5,
                        amp_pct: 82.0,
                        ref_gain_db: 42.0,
                    },
                    DacPoint {
                        sound_path_mm: 22.0,
                        amp_pct: 58.0,
                        ref_gain_db: 42.0,
                    },
                    DacPoint {
                        sound_path_mm: 42.0,
                        amp_pct: 36.0,
                        ref_gain_db: 42.0,
                    },
                    DacPoint {
                        sound_path_mm: 72.0,
                        amp_pct: 21.0,
                        ref_gain_db: 42.0,
                    },
                ];
                self.dac_enabled = true;
                self.dac_setup_mode = false;
                self.auto_cal.shear_range_calibrated = true;
                self.auto_cal.angle_index_verified = true;
                self.auto_cal.angle_beam_verified = true;
                self.auto_cal.dac_calibrated = true;
                self.store_calibration_profile(false);
                self.amp_gate = Gate {
                    start_mm: 10.0,
                    width_mm: 32.0,
                    level_pct: 22.0,
                    enabled: true,
                };
                self.xt_menu_page = XtMenuPage::Main;
                self.status_notice = "Lab 6 (3D Weld Inspection): Calibrated 60° Shear probe evaluating Sidewall LOF indication against ASME DAC!".into();
            }
            7 => {
                self.mode = SimMode::Paut;
                self.paut_opened = true;
                self.cal_block = CalBlock::None;
                self.specimen_3d = Specimen3D::PipeWeld;
                self.material = SpecMaterial::CarbonSteel1018;
                self.apply_probe_preset(ProbeCatalogId::PautArray64);
                self.velocity_ms = self.true_material_vel_ms();
                self.zero_offset_us = self.true_wedge_delay_us();
                self.range_mm = 100.0;
                self.gain_db = 36.0;
                self.show_ut_set = false;
                self.left_drawer = LeftDrawerTab::None;
                self.paut = PautSettings::default();
                self.paut.scan_cursor_mm = self.paut.scan_start_mm;
                self.paut.index_cursor_mm = -11.2;
                self.tx_x_mm = -11.2;
                self.scan_pos_mm = self.paut.scan_start_mm;
                self.amp_gate = Gate {
                    start_mm: 5.0,
                    width_mm: 60.0,
                    level_pct: 20.0,
                    enabled: true,
                };
                self.status_notice =
                    "PAUT Lab: OmniScan X3-style sectorial scan with synchronized A/B/C/S views"
                        .into();
            }
            8 => {
                self.mode = SimMode::Manual;
                self.cal_block = CalBlock::None;
                self.specimen_3d = Specimen3D::PipeWeld;
                self.show_ut_set = true;
                self.left_drawer = LeftDrawerTab::Instructor;
                self.challenge.role = TrainingRole::Instructor;
                self.challenge.active = false;
                self.challenge.submitted = false;
                self.hide_defects = false;
                self.status_notice =
                    "Instructor workspace: configure pipeline geometry and plant a blind defect."
                        .into();
            }
            _ => {}
        }
    }

    pub fn randomize_defects(&mut self, hide: bool) {
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64 ^ (d.as_secs() << 16))
            .unwrap_or(0x1234_5678);
        let mut next_f = || -> f32 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as u32) as f32 / (u32::MAX as f32)
        };
        let wt = self.wall_thickness_mm.max(6.0);
        let circ = self.pipe_circumference_mm();
        for d in &mut self.defects {
            d.enabled = false;
            d.segments.clear();
        }
        let count = 2 + (next_f() * 3.0) as usize;
        for i in 0..count.min(8) {
            let x1 = (next_f() - 0.5) * 8.0;
            let y1 = 2.5 + next_f() * (wt - 6.0).max(2.0);
            let h = 2.0 + next_f() * 4.5;
            let dx = (next_f() - 0.5) * 3.5;
            let kind = match i % 4 {
                0 => DefectKind::PlanarLof,
                1 => DefectKind::VolumetricPorosity,
                2 => DefectKind::RootCrack,
                _ => DefectKind::CorrosionPitting,
            };
            let x_pos = if kind == DefectKind::CorrosionPitting {
                25.0 + next_f() * 25.0
            } else {
                x1
            };
            let mut segs = vec![([x_pos, y1], [x_pos + dx, (y1 + h).min(wt - 0.4)])];
            if kind == DefectKind::VolumetricPorosity {
                segs.push(([x_pos - 1.4, y1 + 1.0], [x_pos + 1.4, y1 + 2.2]));
            }
            if self.advanced.irregular_flaws
                && matches!(kind, DefectKind::PlanarLof | DefectKind::RootCrack)
            {
                let trunk_end = segs[0].1;
                let branch_y = (trunk_end[1] - 0.6).max(y1 + 0.5);
                segs.push((
                    [trunk_end[0] - 0.2, branch_y],
                    [
                        trunk_end[0] + 2.0 + next_f() * 2.0,
                        (branch_y + 1.8).min(wt - 0.3),
                    ],
                ));
                segs.push((
                    [x_pos, y1],
                    [x_pos - 1.5 - next_f(), (y1 + 1.4).min(wt - 0.3)],
                ));
            }
            self.defects[i] = Defect {
                id: (i + 1) as u8,
                enabled: true,
                kind,
                segments: segs,
                size_mm: 3.0 + next_f() * 2.5,
                circ_start_mm: next_f() * (circ - 50.0).max(10.0),
                circ_length_mm: 22.0 + next_f() * 48.0,
                reflectivity: 0.82 + next_f() * 0.20,
            };
        }
        self.hide_defects = hide;
        self.status_notice = format!(
            "Generated {} randomized defects ({})",
            count,
            if hide { "Blind Exam Mode" } else { "Visible" }
        );
    }

    pub fn import_legacy_utman(&mut self, path: &Path) -> Result<(), String> {
        let data = std::fs::read(path).map_err(|e| format!("Read failed: {e}"))?;
        if data.len() < 220 {
            return Err("File too small to be a .UTman file".into());
        }
        let read_f32 = |off: usize| -> f32 {
            f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
        };
        let tag = String::from_utf8_lossy(&data[138..144]).trim().to_string();
        let tx = read_f32(36);
        let rx = read_f32(48);
        let dia_mm = read_f32(176);
        let wt = read_f32(196);
        let gain = read_f32(200);
        let range_tenths = read_f32(204);

        self.cal_block = CalBlock::None;
        self.mode = match tag.as_str() {
            "TOFD" => SimMode::Tofd,
            "AUT" => SimMode::Strip,
            "TKY" => SimMode::Tky,
            _ => SimMode::Manual,
        };
        if tx.is_finite() && tx.abs() <= 130.0 {
            self.tx_x_mm = tx;
        }
        if rx.is_finite() && rx.abs() <= 130.0 {
            self.rx_x_mm = rx;
        }
        if wt.is_finite() && (3.0..=100.0).contains(&wt) {
            self.wall_thickness_mm = wt;
            self.pipe_schedule = PipeSchedule::Custom;
        }
        if dia_mm.is_finite() && (50.0..=2000.0).contains(&dia_mm) {
            self.pipe_diameter_inch = (dia_mm / 25.4).clamp(2.0, 48.0);
        }
        if gain.is_finite() && (0.0..=110.0).contains(&gain) {
            self.gain_db = gain;
        }
        if range_tenths.is_finite() && (100.0..=5000.0).contains(&range_tenths) {
            self.range_mm = (range_tenths / 10.0).clamp(10.0, 500.0);
        }
        self.status_notice = format!(
            "Imported .UTman ({}) — Mode: {}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            tag
        );
        Ok(())
    }
}
