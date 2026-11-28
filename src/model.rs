use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const RULER_HALF_SPAN_MM: f32 = 130.0;
pub const PROBE_HALF_WIDTH_MM: f32 = 7.67;

// True physical acoustic velocities in S355J0 / ASTM A36 Carbon Steel & Perspex (ISO 2400 / ISO 7963)
pub const TRUE_VEL_STEEL_L_MS: f32 = 5920.0; // Longitudinal (compression) wave velocity in carbon steel
pub const TRUE_VEL_STEEL_S_MS: f32 = 3251.0; // Transverse (shear) wave velocity in carbon steel
pub const TRUE_VEL_PERSPEX_MS: f32 = 2730.0; // Plexiglas / Perspex longitudinal velocity (V1 insert & wedges)
pub const ATTENUATION_DB_PER_MM: f32 = 0.025; // Carbon steel attenuation at 4 MHz (dB/mm one-way)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeAngle {
    Deg0,
    Deg45,
    Deg60,
    Deg70,
}

impl ProbeAngle {
    pub fn base_deg(self) -> f32 {
        match self {
            Self::Deg0 => 0.0,
            Self::Deg45 => 45.0,
            Self::Deg60 => 60.0,
            Self::Deg70 => 70.0,
        }
    }

    /// True physical refracted angle of the transducer in carbon steel (includes small real-world tolerance
    /// so angle verification on V1/V2 blocks teaches real NDT practice!).
    pub fn true_physical_deg(self) -> f32 {
        match self {
            Self::Deg0 => 0.0,
            Self::Deg45 => 45.3,
            Self::Deg60 => 60.4,
            Self::Deg70 => 69.6,
        }
    }

    /// True physical round-trip delay inside the probe wear face / Perspex wedge (µs)
    pub fn true_wedge_delay_us(self) -> f32 {
        match self {
            Self::Deg0 => 1.25,
            Self::Deg45 => 6.40,
            Self::Deg60 => 7.85,
            Self::Deg70 => 9.30,
        }
    }

    /// Transducer crystal diameter (mm) for Near-Field N = D^2*f/(4V) and divergence
    pub fn crystal_dia_mm(self) -> f32 {
        match self {
            Self::Deg0 => 12.7,
            Self::Deg45 | Self::Deg60 | Self::Deg70 => 10.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Deg0 => "0°",
            Self::Deg45 => "45°",
            Self::Deg60 => "60°",
            Self::Deg70 => "70°",
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::Deg0 => Color32::from_rgb(225, 65, 225),
            Self::Deg45 => Color32::from_rgb(245, 205, 35),
            Self::Deg60 => Color32::from_rgb(35, 195, 75),
            Self::Deg70 => Color32::from_rgb(45, 115, 245),
        }
    }

    pub fn is_compression(self) -> bool {
        matches!(self, Self::Deg0)
    }

    pub fn true_material_vel_ms(self) -> f32 {
        if self.is_compression() {
            TRUE_VEL_STEEL_L_MS
        } else {
            TRUE_VEL_STEEL_S_MS
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeMode {
    PulseEcho,
    ThroughTransmission,
    TandemPitchCatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZeroCrystal {
    Single,
    Twin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BeamSpread {
    Narrow,
    Medium,
    Wide,
}

impl BeamSpread {
    pub fn half_angle_deg(self) -> f32 {
        match self {
            Self::Narrow => 3.5,
            Self::Medium => 6.5,
            Self::Wide => 11.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimMode {
    Manual,
    Tky,
    Tofd,
    Strip,
    Rast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalBlock {
    None,
    V1,
    V2,
    Asme,
    StepWedge,
}

impl CalBlock {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Test Specimen",
            Self::V1 => "V1 (ISO 2400 / IIW-1)",
            Self::V2 => "V2 (ISO 7963 / IIW-2)",
            Self::Asme => "ASME Sec V Basic Block",
            Self::StepWedge => "Step Wedge (5–25 mm)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UtSetStyle {
    DigitalXtPro,
    DigitalUt3,
    AnalogUt7,
}

impl UtSetStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::DigitalXtPro => "Digital XT Pro",
            Self::DigitalUt3 => "Digital UT-3",
            Self::AnalogUt7 => "Analog UT-7",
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
            Self::PipeWeld => "Pipe Cylinder (Weld)",
            Self::PipeSeamless => "Pipe Cylinder (No Weld)",
            Self::Elbow90 => "Elbow 90°",
            Self::Elbow45 => "Elbow 45°",
            Self::Tee => "Pipe TEE",
            Self::FlatPlate => "Flat Plate (Weld)",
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

impl ViewportLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::Split3d2d => "Split 3D + 2D",
            Self::Full3d => "3D Specimen",
            Self::Full2d => "2D Cross-Section",
        }
    }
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
    Dac,
    Gates,
    Pulser,
    Rcvr,
    Display,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum XtActiveParam {
    Gain,
    Range,
    Delay,
    Velocity,
    Zero,
    Angle,
    Gate1Start,
    Gate1Width,
    Gate1Level,
    Reject,
    CalRef1,
    CalRef2,
}

impl XtActiveParam {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gain => "GAIN (dB)",
            Self::Range => "RANGE (mm)",
            Self::Delay => "DELAY (mm)",
            Self::Velocity => "VELOCITY (m/s)",
            Self::Zero => "ZERO (µs)",
            Self::Angle => "INST ANGLE (°)",
            Self::Gate1Start => "GATE 1 START",
            Self::Gate1Width => "GATE 1 WIDTH",
            Self::Gate1Level => "GATE 1 LEVEL",
            Self::Reject => "REJECT (%)",
            Self::CalRef1 => "CAL S1 (ZERO mm)",
            Self::CalRef2 => "CAL S2 (VEL mm)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RightTab {
    Instrument,
    TrainingLab,
    Properties,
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
            Self::SingleV => "Single V (60°)",
            Self::DoubleV => "Double V (X)",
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
pub enum TkyDrawing {
    TJoint,
    YJoint,
    KJoint,
    PipeSection,
    NozzleFlange,
    DoubleT,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefectKind {
    PlanarLof,
    VolumetricPorosity,
    SlagInclusion,
    RootCrack,
    Lamination,
}

impl DefectKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::PlanarLof => "Planar LOF / Crack",
            Self::VolumetricPorosity => "Volumetric Porosity",
            Self::SlagInclusion => "Slag Inclusion",
            Self::RootCrack => "Root Crack",
            Self::Lamination => "Lamination",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Defect {
    pub id: u8,
    pub enabled: bool,
    pub kind: DefectKind,
    pub segments: Vec<([f32; 2], [f32; 2])>,
    pub circ_start_mm: f32,
    pub circ_length_mm: f32,
    pub reflectivity: f32,
}

impl Defect {
    pub fn empty(id: u8) -> Self {
        Self {
            id,
            enabled: false,
            kind: DefectKind::PlanarLof,
            segments: Vec::new(),
            circ_start_mm: 20.0 + (id as f32 - 1.0) * 40.0,
            circ_length_mm: 25.0,
            reflectivity: 0.9,
        }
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

    pub fn vertical_tips(&self) -> Option<([f32; 2], [f32; 2])> {
        let mut top: Option<[f32; 2]> = None;
        let mut bot: Option<[f32; 2]> = None;
        for &(a, b) in &self.segments {
            for pt in [a, b] {
                if top.map_or(true, |t| pt[1] < t[1]) {
                    top = Some(pt);
                }
                if bot.map_or(true, |t| pt[1] > t[1]) {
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

/// Real 2-point Auto-Calibration state (CAL ZERO + CAL VEL) just like EPOCH XT!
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
}

impl Default for AutoCalState {
    fn default() -> Self {
        Self {
            ref1_mm: 5.0,
            ref2_mm: 25.0,
            t1_captured_us: None,
            t2_captured_us: None,
            zero_probe_calibrated: false,
            angle_index_verified: false,
            angle_beam_verified: false,
            shear_range_calibrated: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimState {
    pub mode: SimMode,
    pub cal_block: CalBlock,
    /// V1 block orientation: false = 100mm standing (R100/Ø50/91mm), true = 25mm flat (0° thickness cal)
    pub v1_flat_25mm: bool,
    pub ut_style: UtSetStyle,
    pub specimen_3d: Specimen3D,
    pub viewport_layout: ViewportLayout,
    pub right_tab: RightTab,

    pub probe_angle: ProbeAngle,
    /// User-entered angle on the Digital XT Pro instrument (for depth/surface calculation — must be verified on V1/V2!)
    pub inst_angle_deg: f32,
    pub fine_angle_offset_deg: f32,
    pub probe_mode: ProbeMode,
    pub zero_crystal: ZeroCrystal,
    pub beam_spread: BeamSpread,
    pub probe_dir_right: bool,
    pub num_skips: u8,

    /// TX probe X position (mm from block/weld origin)
    pub tx_x_mm: f32,
    /// RX probe X position (mm)
    pub rx_x_mm: f32,
    /// Circumferential position along weld (mm)
    pub scan_pos_mm: f32,

    /// Real Digital XT Pro Flaw Detector Settings (starts CLEAN / UNCALIBRATED, NO DAC!)
    pub gain_db: f32,
    pub ref_gain_db: f32,
    pub range_mm: f32,
    pub x_shift_mm: f32, // Display Delay (mm)
    pub suppression_pct: f32,
    /// Instrument calibrated velocity (m/s) — user calibrates via CAL ZERO + CAL VEL!
    pub velocity_ms: f32,
    /// Instrument calibrated zero offset (µs) — subtracts true wedge/wear-face delay!
    pub zero_offset_us: f32,
    pub frequency_mhz: f32,
    pub pulser_voltage_v: f32,
    pub damping_ohm: u16,
    pub rectify_mode: RectifyMode,
    pub second_fn: bool,
    pub xt_menu_page: XtMenuPage,
    pub xt_active_param: XtActiveParam,
    pub auto_cal: AutoCalState,

    pub show_ut_set: bool,
    pub peak_memory: bool,
    pub freeze_ascan: bool,
    pub color_code_display: bool,

    /// DAC Curve Builder — STARTS OFF AND EMPTY (kosongan) like a real EPOCH XT!
    pub dac_enabled: bool,
    pub dac_setup_mode: bool,
    pub dac_show_6db: bool,
    pub dac_show_14db: bool,
    pub dac_points: Vec<DacPoint>,

    /// Gates
    pub amp_gate: Gate,     // Gate 1 (Red on XT Pro)
    pub transit_gate: Gate, // Gate 2 (Yellow on XT Pro)
    pub color_map_scheme: ColorMapScheme,
    pub rdtech_multicolor_transit: bool,

    /// Weld & Specimen geometry
    pub weld_prep: WeldPrep,
    pub wall_thickness_mm: f32,
    pub pipe_diameter_inch: f32,
    pub flush_cap: bool,
    pub flush_root: bool,
    pub root_corrosion: bool,
    pub misalignment_mm: f32,

    /// 3D Camera & Visual Settings
    pub cam_yaw_deg: f32,
    pub cam_pitch_deg: f32,
    pub cam_zoom: f32,
    pub xray_alpha: f32,
    pub show_3d_probe: bool,
    pub show_3d_wireframe: bool,

    /// Tool toggles
    pub show_beam: bool,
    pub damp_cap: bool,
    pub hide_defects: bool,
    pub defect_edit_mode: bool,
    pub selected_defect_slot: usize,
    pub show_plot_overlay: bool,
    pub show_size_tool: bool,
    pub show_radiograph: bool,
    pub show_acc_rej: bool,
    pub show_about: bool,
    pub show_help: bool,

    /// TKY mode state
    pub tky_drawing: TkyDrawing,
    pub tky_scale: f32,
    pub tky_probe_t: f32,
    pub tky_show_protractor: bool,

    pub defects: Vec<Defect>,
    pub rast_marks: Vec<RastMark>,
    pub status_notice: String,
}

impl Default for SimState {
    fn default() -> Self {
        let mut defects: Vec<Defect> = (1..=8).map(Defect::empty).collect();
        defects[0] = Defect {
            id: 1,
            enabled: true,
            kind: DefectKind::PlanarLof,
            segments: vec![([-2.0, 9.5], [1.6, 15.8])],
            circ_start_mm: 0.0,
            circ_length_mm: 75.0,
            reflectivity: 1.0,
        };
        // STARTS CLEAN LIKE A REAL DIGITAL UT INSTRUMENT:
        // - NO DAC curve yet (dac_enabled = false, dac_points = empty!)
        // - Uncalibrated Zero (0.000 us) & default Longitudinal Velocity (5920 m/s)
        // - Ready to begin Step 1 (0° calibration on Step Wedge / V1) -> Angle Probe V1/V2 -> ASME DAC -> Pipe Weld Inspection!
        Self {
            mode: SimMode::Manual,
            cal_block: CalBlock::V1,
            v1_flat_25mm: false,
            ut_style: UtSetStyle::DigitalXtPro,
            specimen_3d: Specimen3D::PipeWeld,
            viewport_layout: ViewportLayout::Split3d2d,
            right_tab: RightTab::Instrument,

            probe_angle: ProbeAngle::Deg60,
            inst_angle_deg: 60.0,
            fine_angle_offset_deg: 0.0,
            probe_mode: ProbeMode::PulseEcho,
            zero_crystal: ZeroCrystal::Single,
            beam_spread: BeamSpread::Medium,
            probe_dir_right: true,
            num_skips: 3,

            // On V1 block, x = +50 mm corresponds to the R100 index center (200 mm from left end of 300 mm block)!
            tx_x_mm: 50.0,
            rx_x_mm: 28.0,
            scan_pos_mm: 22.0,

            gain_db: 28.0,
            ref_gain_db: 28.0,
            range_mm: 250.0,
            x_shift_mm: 0.0,
            suppression_pct: 0.0,
            velocity_ms: 3200.0, // Slightly off from true 3251 m/s until user runs CAL VEL!
            zero_offset_us: 0.0, // Uncalibrated (0.000 us vs real 7.85 us wedge delay) until user runs CAL ZERO!
            frequency_mhz: 4.0,
            pulser_voltage_v: 200.0,
            damping_ohm: 150,
            rectify_mode: RectifyMode::FullWave,
            second_fn: false,
            xt_menu_page: XtMenuPage::Main,
            xt_active_param: XtActiveParam::Gain,
            auto_cal: AutoCalState {
                ref1_mm: 100.0,
                ref2_mm: 200.0,
                ..Default::default()
            },

            show_ut_set: true,
            peak_memory: false,
            freeze_ascan: false,
            color_code_display: false,

            dac_enabled: false,
            dac_setup_mode: false,
            dac_show_6db: true,
            dac_show_14db: true,
            dac_points: Vec::new(),

            amp_gate: Gate {
                start_mm: 85.0,
                width_mm: 45.0,
                level_pct: 25.0,
                enabled: true,
            },
            transit_gate: Gate {
                start_mm: 175.0,
                width_mm: 55.0,
                level_pct: 25.0,
                enabled: false,
            },
            color_map_scheme: ColorMapScheme::Classic,
            rdtech_multicolor_transit: true,

            weld_prep: WeldPrep::SingleV,
            wall_thickness_mm: 20.0,
            pipe_diameter_inch: 6.0,
            flush_cap: false,
            flush_root: false,
            root_corrosion: false,
            misalignment_mm: 0.0,

            cam_yaw_deg: -24.0,
            cam_pitch_deg: 20.0,
            cam_zoom: 1.0,
            xray_alpha: 0.78,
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
            show_about: false,
            show_help: false,

            tky_drawing: TkyDrawing::KJoint,
            tky_scale: 1.0,
            tky_probe_t: 0.45,
            tky_show_protractor: true,

            defects,
            rast_marks: Vec::new(),
            status_notice: "Fresh UT Setup (No DAC) — Calibrate Zero & Velocity on V1/V2/Step Wedge, then build ASME DAC!".into(),
        }
    }
}

impl SimState {
    /// Actual physical beam angle in steel (includes transducer manufacturing tolerance + fine adjust)
    pub fn true_beam_angle_deg(&self) -> f32 {
        (self.probe_angle.true_physical_deg() + self.fine_angle_offset_deg).clamp(0.0, 82.0)
    }

    /// Angle entered on the UT instrument display (used by instrument trig to calculate Depth & Surface Distance)
    pub fn effective_angle_deg(&self) -> f32 {
        self.inst_angle_deg.clamp(0.0, 82.0)
    }

    pub fn active_velocity_ms(&self) -> f32 {
        self.velocity_ms.max(1000.0)
    }

    pub fn pipe_circumference_mm(&self) -> f32 {
        (self.pipe_diameter_inch * 25.4 * std::f32::consts::PI).max(100.0)
    }

    pub fn tofd_optimal_pcs_mm(&self) -> f32 {
        let ang = self.true_beam_angle_deg().max(45.0).to_radians();
        self.wall_thickness_mm * ang.tan() * (4.0 / 3.0)
    }

    /// Near-field (Fresnel zone) length N = D^2 * f / (4 * V) in mm
    pub fn near_field_mm(&self) -> f32 {
        let d = self.probe_angle.crystal_dia_mm();
        let f_mhz = self.frequency_mhz.clamp(1.0, 10.0);
        let v_mm_us = self.probe_angle.true_material_vel_ms() / 1000.0;
        (d * d * f_mhz) / (4.0 * v_mm_us)
    }

    /// Convert physical round-trip arrival time (µs) to displayed sound path (mm) using INSTRUMENT Vel & Zero!
    pub fn time_us_to_display_mm(&self, t_us: f32) -> f32 {
        (t_us - self.zero_offset_us) * (self.active_velocity_ms() / 2000.0)
    }

    /// Convert displayed sound path (mm) back to physical round-trip arrival time (µs)
    pub fn display_mm_to_time_us(&self, s_mm: f32) -> f32 {
        self.zero_offset_us + s_mm * (2000.0 / self.active_velocity_ms())
    }

    /// Evaluate DAC curve amplitude (% FSH) at given displayed sound path (mm), compensated for Gain vs Ref Gain
    pub fn dac_level_at(&self, sound_path_mm: f32) -> Option<f32> {
        if !self.dac_enabled || self.dac_points.len() < 2 {
            return None;
        }
        let pts = &self.dac_points;
        if sound_path_mm < pts.first()?.sound_path_mm || sound_path_mm > pts.last()?.sound_path_mm {
            return None;
        }
        let gain_mult = 10.0_f32.powf((self.gain_db - self.ref_gain_db) / 20.0);
        for w in pts.windows(2) {
            let a = w[0];
            let b = w[1];
            if sound_path_mm >= a.sound_path_mm && sound_path_mm <= b.sound_path_mm {
                let span = (b.sound_path_mm - a.sound_path_mm).max(0.01);
                let t = (sound_path_mm - a.sound_path_mm) / span;
                let la = a.amp_pct.max(1.0).ln();
                let lb = b.amp_pct.max(1.0).ln();
                let base_amp = (la + t * (lb - la)).exp();
                return Some((base_amp * gain_mult).clamp(0.0, 110.0));
            }
        }
        None
    }

    /// Apply real 2-point EPOCH XT calibration formula from captured physical echo times t1, t2 (µs)
    pub fn solve_two_point_calibration(&mut self) {
        if let (Some(t1), Some(t2)) = (self.auto_cal.t1_captured_us, self.auto_cal.t2_captured_us) {
            let s1 = self.auto_cal.ref1_mm;
            let s2 = self.auto_cal.ref2_mm;
            let dt = t2 - t1;
            let ds = s2 - s1;
            if dt.abs() > 0.2 && ds.abs() > 1.0 && (dt * ds) > 0.0 {
                let v_cal = (2000.0 * ds / dt).clamp(1500.0, 7500.0);
                let z_cal = (t1 - 2000.0 * s1 / v_cal).clamp(-5.0, 30.0);
                self.velocity_ms = v_cal;
                self.zero_offset_us = z_cal;
                if self.probe_angle.is_compression() {
                    self.auto_cal.zero_probe_calibrated = true;
                } else {
                    self.auto_cal.shear_range_calibrated = true;
                }
                self.status_notice = format!(
                    "CAL COMPLETE! Vel = {:.0} m/s, Zero = {:.2} µs (from S1={:.1}mm, S2={:.1}mm)",
                    v_cal, z_cal, s1, s2
                );
            } else {
                self.status_notice = "CAL Error: Ensure S2 > S1 and Gate 1 captured two distinct echoes!".into();
            }
        }
    }

    /// Quick-stage presets for real NDT training steps (all start clean without fake pre-baked DAC)
    pub fn setup_training_stage(&mut self, stage: u8) {
        self.mode = SimMode::Manual;
        match stage {
            1 => {
                // Stage 1: 0° Probe Calibration on Step Wedge (5..25 mm)
                self.cal_block = CalBlock::StepWedge;
                self.probe_angle = ProbeAngle::Deg0;
                self.inst_angle_deg = 0.0;
                self.tx_x_mm = -80.0; // On 5 mm step!
                self.range_mm = 50.0;
                self.gain_db = 22.0;
                self.velocity_ms = 5500.0; // Intentionally uncalibrated so student calibrates to 5920 m/s!
                self.zero_offset_us = 0.0;
                self.amp_gate = Gate { start_mm: 2.0, width_mm: 12.0, level_pct: 25.0, enabled: true };
                self.auto_cal.ref1_mm = 5.0;
                self.auto_cal.ref2_mm = 25.0;
                self.auto_cal.t1_captured_us = None;
                self.auto_cal.t2_captured_us = None;
                self.xt_menu_page = XtMenuPage::Cal;
                self.dac_enabled = false;
                self.status_notice = "Step 1 (0° Cal): On 5mm step press F2 (CAL ZERO), move to 25mm step & press F3 (CAL VEL)!".into();
            }
            2 => {
                // Stage 2: Angle Probe Index & Beam Angle Check on ISO 2400 V1 Block
                self.cal_block = CalBlock::V1;
                self.v1_flat_25mm = false;
                self.probe_angle = ProbeAngle::Deg60;
                self.inst_angle_deg = 60.0;
                self.probe_dir_right = true;
                self.tx_x_mm = 42.0; // Slightly off R100 center (50.0 = 200mm mark) so student peaks it!
                self.range_mm = 250.0;
                self.gain_db = 28.0;
                self.velocity_ms = 3200.0;
                self.zero_offset_us = 0.0;
                self.amp_gate = Gate { start_mm: 85.0, width_mm: 50.0, level_pct: 25.0, enabled: true };
                self.auto_cal.ref1_mm = 100.0;
                self.auto_cal.ref2_mm = 200.0;
                self.auto_cal.t1_captured_us = None;
                self.auto_cal.t2_captured_us = None;
                self.xt_menu_page = XtMenuPage::Cal;
                self.dac_enabled = false;
                self.status_notice = "Step 2 (V1 Block): Slide probe to x=200mm to peak R100, then CAL ZERO (100) & CAL VEL (200)!".into();
            }
            3 => {
                // Stage 3: Miniature V2 Block (ISO 7963: R50/R125 or R25/R100 + Ø5mm hole)
                self.cal_block = CalBlock::V2;
                self.probe_angle = ProbeAngle::Deg60;
                self.inst_angle_deg = 60.0;
                self.probe_dir_right = true;
                self.tx_x_mm = 0.0; // Center of R25 / R50 arcs!
                self.range_mm = 150.0;
                self.gain_db = 26.0;
                self.velocity_ms = 3200.0;
                self.zero_offset_us = 0.0;
                self.amp_gate = Gate { start_mm: 40.0, width_mm: 30.0, level_pct: 25.0, enabled: true };
                self.auto_cal.ref1_mm = 50.0;
                self.auto_cal.ref2_mm = 125.0;
                self.auto_cal.t1_captured_us = None;
                self.auto_cal.t2_captured_us = None;
                self.xt_menu_page = XtMenuPage::Cal;
                self.dac_enabled = false;
                self.status_notice = "Step 3 (V2 Block): Aim right for R50/125mm (or flip left for R25/100mm) & run 2-point CAL!".into();
            }
            4 => {
                // Stage 4: Build Real ASME DAC Curve from scratch on ASME Basic Block (1/4T, 1/2T, 3/4T SDH)
                self.cal_block = CalBlock::Asme;
                self.probe_angle = ProbeAngle::Deg60;
                self.inst_angle_deg = self.probe_angle.true_physical_deg();
                self.probe_dir_right = true;
                self.velocity_ms = TRUE_VEL_STEEL_S_MS;
                self.zero_offset_us = self.probe_angle.true_wedge_delay_us();
                self.tx_x_mm = -29.0; // Aimed right near 1/4T SDH!
                self.range_mm = 100.0;
                self.gain_db = 32.0;
                self.amp_gate = Gate { start_mm: 6.0, width_mm: 24.0, level_pct: 25.0, enabled: true };
                self.dac_points.clear();
                self.dac_setup_mode = true;
                self.dac_enabled = true;
                self.xt_menu_page = XtMenuPage::Dac;
                self.status_notice = "Step 4 (ASME DAC): Peak 1/4T SDH to 80% FSH -> press ENTER/F2 (Add Pt), then 1/2T & 3/4T -> F5 (Done)!".into();
            }
            5 => {
                // Stage 5: Inspect 3D Pipe Weld with your calibrated probe & DAC curve!
                self.cal_block = CalBlock::None;
                self.specimen_3d = Specimen3D::PipeWeld;
                self.tx_x_mm = -23.0;
                self.scan_pos_mm = 22.0;
                self.range_mm = 100.0;
                self.amp_gate = Gate { start_mm: 14.0, width_mm: 36.0, level_pct: 25.0, enabled: true };
                self.dac_setup_mode = false;
                self.xt_menu_page = XtMenuPage::Main;
                self.status_notice = "Step 5 (Weld Inspection): Scan 3D/2D Pipe Weld and evaluate flaw echoes against your DAC curve!".into();
            }
            _ => {}
        }
    }

    pub fn load_preset(&mut self, preset: &str) {
        let keep_style = self.ut_style;
        let keep_layout = self.viewport_layout;
        *self = Self::default();
        self.ut_style = keep_style;
        self.viewport_layout = keep_layout;
        match preset {
            "NormalThickness" => {
                self.cal_block = CalBlock::None;
                self.specimen_3d = Specimen3D::PipeSeamless;
                self.probe_angle = ProbeAngle::Deg0;
                self.inst_angle_deg = 0.0;
                self.velocity_ms = TRUE_VEL_STEEL_L_MS;
                self.zero_offset_us = ProbeAngle::Deg0.true_wedge_delay_us();
                self.tx_x_mm = 0.0;
                self.range_mm = 100.0;
                self.gain_db = 24.0;
                self.root_corrosion = true;
                self.amp_gate = Gate { start_mm: 10.0, width_mm: 20.0, level_pct: 25.0, enabled: true };
                self.defects[0] = Defect {
                    id: 1,
                    enabled: true,
                    kind: DefectKind::Lamination,
                    segments: vec![([15.0, 11.0], [35.0, 11.0])],
                    circ_start_mm: 0.0,
                    circ_length_mm: 120.0,
                    reflectivity: 1.0,
                };
                self.status_notice = "0° Normal Thickness & Lamination Test on Seamless Pipe (Calibrated 5920 m/s)".into();
            }
            "Elbow90Test" => {
                self.setup_training_stage(5);
                self.velocity_ms = TRUE_VEL_STEEL_S_MS;
                self.zero_offset_us = ProbeAngle::Deg60.true_wedge_delay_us();
                self.specimen_3d = Specimen3D::Elbow90;
                self.status_notice = "3D Elbow 90° Weld Inspection (60° Shear)".into();
            }
            "Elbow45Test" => {
                self.setup_training_stage(5);
                self.probe_angle = ProbeAngle::Deg45;
                self.inst_angle_deg = 45.3;
                self.velocity_ms = TRUE_VEL_STEEL_S_MS;
                self.zero_offset_us = ProbeAngle::Deg45.true_wedge_delay_us();
                self.specimen_3d = Specimen3D::Elbow45;
                self.tx_x_mm = -16.0;
                self.status_notice = "3D Elbow 45° Inspection (45° Shear)".into();
            }
            "TeeBranchTest" => {
                self.setup_training_stage(5);
                self.velocity_ms = TRUE_VEL_STEEL_S_MS;
                self.zero_offset_us = ProbeAngle::Deg60.true_wedge_delay_us();
                self.specimen_3d = Specimen3D::Tee;
                self.status_notice = "3D Pipe TEE Branch Inspection".into();
            }
            "AUTroot" => {
                self.cal_block = CalBlock::None;
                self.mode = SimMode::Strip;
                self.viewport_layout = ViewportLayout::Full2d;
                self.probe_angle = ProbeAngle::Deg60;
                self.inst_angle_deg = 60.4;
                self.velocity_ms = TRUE_VEL_STEEL_S_MS;
                self.zero_offset_us = ProbeAngle::Deg60.true_wedge_delay_us();
                self.tx_x_mm = -35.0;
                self.scan_pos_mm = 60.0;
                self.range_mm = 100.0;
                self.gain_db = 30.0;
                self.amp_gate = Gate { start_mm: 30.0, width_mm: 12.0, level_pct: 25.0, enabled: true };
                self.transit_gate = Gate { start_mm: 30.0, width_mm: 20.0, level_pct: 25.0, enabled: true };
                self.defects[0] = Defect {
                    id: 1,
                    enabled: true,
                    kind: DefectKind::RootCrack,
                    segments: vec![([-1.5, 16.0], [-0.5, 19.8])],
                    circ_start_mm: 40.0,
                    circ_length_mm: 45.0,
                    reflectivity: 1.05,
                };
                self.status_notice = "Loaded: AUT Root Inspection".into();
            }
            "TOFDSampleDefects" => {
                self.cal_block = CalBlock::None;
                self.mode = SimMode::Tofd;
                self.viewport_layout = ViewportLayout::Full2d;
                self.probe_angle = ProbeAngle::Deg60;
                self.velocity_ms = TRUE_VEL_STEEL_L_MS;
                self.zero_offset_us = 0.0;
                let half_pcs = self.tofd_optimal_pcs_mm() * 0.5;
                self.tx_x_mm = -half_pcs;
                self.rx_x_mm = half_pcs;
                self.gain_db = 36.0;
                self.range_mm = 70.0;
                self.scan_pos_mm = 60.0;
                self.defects[0] = Defect {
                    id: 1,
                    enabled: true,
                    kind: DefectKind::PlanarLof,
                    segments: vec![([-0.5, 5.5], [-0.5, 12.5])],
                    circ_start_mm: 35.0,
                    circ_length_mm: 55.0,
                    reflectivity: 0.95,
                };
                self.status_notice = "Loaded: TOFD Sample Defects (2/3 Rule PCS)".into();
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
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as u32) as f32 / (u32::MAX as f32)
        };
        let wt = self.wall_thickness_mm;
        let circ = self.pipe_circumference_mm();
        for d in &mut self.defects {
            d.enabled = false;
            d.segments.clear();
        }
        let count = 2 + (next_f() * 3.0) as usize;
        for i in 0..count.min(8) {
            let x1 = (next_f() - 0.5) * 8.0;
            let y1 = 3.0 + next_f() * (wt - 8.0).max(3.0);
            let h = 2.5 + next_f() * 5.0;
            let dx = (next_f() - 0.5) * 4.0;
            let kind = match i % 3 {
                0 => DefectKind::PlanarLof,
                1 => DefectKind::VolumetricPorosity,
                _ => DefectKind::RootCrack,
            };
            let mut segs = vec![([x1, y1], [x1 + dx, (y1 + h).min(wt - 0.5)])];
            if kind == DefectKind::VolumetricPorosity {
                segs.push(([x1 - 1.5, y1 + 1.0], [x1 + 1.5, y1 + 2.5]));
                segs.push(([x1 - 1.0, y1 + 2.5], [x1 + 1.0, y1 + 4.0]));
            }
            self.defects[i] = Defect {
                id: (i + 1) as u8,
                enabled: true,
                kind,
                segments: segs,
                circ_start_mm: next_f() * (circ - 50.0).max(10.0),
                circ_length_mm: 20.0 + next_f() * 45.0,
                reflectivity: 0.8 + next_f() * 0.25,
            };
        }
        self.hide_defects = hide;
        self.status_notice = format!("Generated {} random defects ({})", count, if hide { "Hidden Exam" } else { "Visible" });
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
        if tx.is_finite() && tx.abs() <= 130.0 { self.tx_x_mm = tx; }
        if rx.is_finite() && rx.abs() <= 130.0 { self.rx_x_mm = rx; }
        if wt.is_finite() && (4.0..=100.0).contains(&wt) { self.wall_thickness_mm = wt; }
        if dia_mm.is_finite() && (50.0..=2000.0).contains(&dia_mm) { self.pipe_diameter_inch = (dia_mm / 25.4).clamp(2.0, 48.0); }
        if gain.is_finite() && (0.0..=80.0).contains(&gain) { self.gain_db = gain; }
        if range_tenths.is_finite() && (100.0..=5000.0).contains(&range_tenths) { self.range_mm = (range_tenths / 10.0).clamp(25.0, 500.0); }
        self.status_notice = format!("Imported .UTman ({}) — Mode: {}", path.file_name().unwrap_or_default().to_string_lossy(), tag);
        Ok(())
    }
}
