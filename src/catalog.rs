// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Required Notice: 100% Free Non-Commercial Software by @dead14. Selling, rebranding,
// closed-source redistribution, or removing attribution is strictly prohibited. See LICENSE.

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

/// Real engineering materials with density, longitudinal & shear acoustic velocities,
/// attenuation at 4 MHz, and microstructural grain-backscatter ("grass") factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpecMaterial {
    CarbonSteel1018,
    Stainless304,
    Duplex2205,
    Aluminum6061,
    Inconel625,
    CastIron,
}

impl SpecMaterial {
    pub fn all() -> [Self; 6] {
        [
            Self::CarbonSteel1018,
            Self::Stainless304,
            Self::Duplex2205,
            Self::Aluminum6061,
            Self::Inconel625,
            Self::CastIron,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::CarbonSteel1018 => "Carbon Steel (1018 / A106 Gr.B)",
            Self::Stainless304 => "Stainless Steel 304 (Austenitic)",
            Self::Duplex2205 => "Duplex Stainless 2205",
            Self::Aluminum6061 => "Aluminum 6061-T6",
            Self::Inconel625 => "Inconel 625 (Ni-Cr-Mo)",
            Self::CastIron => "Cast Iron (Ductile / Grey)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::CarbonSteel1018 => "CS 1018",
            Self::Stainless304 => "SS 304",
            Self::Duplex2205 => "Duplex 2205",
            Self::Aluminum6061 => "Al 6061",
            Self::Inconel625 => "Inconel 625",
            Self::CastIron => "Cast Iron",
        }
    }

    /// Longitudinal (compression) wave velocity in m/s
    pub fn v_long_ms(self) -> f32 {
        match self {
            Self::CarbonSteel1018 => 5920.0,
            Self::Stainless304 => 5660.0,
            Self::Duplex2205 => 5770.0,
            Self::Aluminum6061 => 6320.0,
            Self::Inconel625 => 5820.0,
            Self::CastIron => 4600.0,
        }
    }

    /// Transverse (shear) wave velocity in m/s
    pub fn v_shear_ms(self) -> f32 {
        match self {
            Self::CarbonSteel1018 => 3251.0,
            Self::Stainless304 => 3100.0,
            Self::Duplex2205 => 3200.0,
            Self::Aluminum6061 => 3130.0,
            Self::Inconel625 => 3020.0,
            Self::CastIron => 2600.0,
        }
    }

    /// Density in g/cm^3 (1000 kg/m^3)
    pub fn density_gcc(self) -> f32 {
        match self {
            Self::CarbonSteel1018 => 7.85,
            Self::Stainless304 => 7.93,
            Self::Duplex2205 => 7.80,
            Self::Aluminum6061 => 2.70,
            Self::Inconel625 => 8.44,
            Self::CastIron => 7.20,
        }
    }

    /// Longitudinal acoustic impedance Z = rho * V_L in MRayl (10^6 kg / m^2 s)
    pub fn z_long_mrayl(self) -> f32 {
        self.density_gcc() * (self.v_long_ms() / 1000.0)
    }

    /// One-way attenuation coefficient (dB/mm) at 4.0 MHz
    pub fn atten_db_per_mm_4mhz(self) -> f32 {
        match self {
            Self::CarbonSteel1018 => 0.016,
            Self::Stainless304 => 0.068,
            Self::Duplex2205 => 0.042,
            Self::Aluminum6061 => 0.007,
            Self::Inconel625 => 0.056,
            Self::CastIron => 0.115,
        }
    }

    /// Relative microstructural grain scattering ("grass") multiplier
    pub fn grain_noise_factor(self) -> f32 {
        match self {
            Self::CarbonSteel1018 => 0.32,
            Self::Stainless304 => 1.55,
            Self::Duplex2205 => 0.90,
            Self::Aluminum6061 => 0.14,
            Self::Inconel625 => 1.20,
            Self::CastIron => 2.30,
        }
    }

    pub fn base_color_3d(self) -> Color32 {
        match self {
            Self::CarbonSteel1018 => Color32::from_rgb(144, 156, 172),
            Self::Stainless304 => Color32::from_rgb(184, 194, 206),
            Self::Duplex2205 => Color32::from_rgb(168, 178, 190),
            Self::Aluminum6061 => Color32::from_rgb(206, 216, 228),
            Self::Inconel625 => Color32::from_rgb(154, 158, 166),
            Self::CastIron => Color32::from_rgb(106, 112, 120),
        }
    }
}

/// Ultrasonic couplant medium between transducer/wedge face and specimen surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CouplantType {
    NoneAir,
    Water,
    Ultragel,
    Glycerin,
    MachineOil,
}

impl CouplantType {
    pub fn all() -> [Self; 5] {
        [
            Self::Ultragel,
            Self::Glycerin,
            Self::Water,
            Self::MachineOil,
            Self::NoneAir,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NoneAir => "Dry / No Couplant (Air Gap)",
            Self::Water => "Water (Z = 1.48 MRayl)",
            Self::Ultragel => "Ultragel II Gel (Z = 1.72 MRayl)",
            Self::Glycerin => "Glycerin High-Z (Z = 2.42 MRayl)",
            Self::MachineOil => "SAE 30 Oil / Grease (Z = 1.28 MRayl)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::NoneAir => "DRY (NO COUPLANT!)",
            Self::Water => "Water",
            Self::Ultragel => "Ultragel II",
            Self::Glycerin => "Glycerin",
            Self::MachineOil => "Oil / Grease",
        }
    }

    pub fn z_mrayl(self) -> f32 {
        match self {
            Self::NoneAir => 0.00041,
            Self::Water => 1.48,
            Self::Ultragel => 1.72,
            Self::Glycerin => 2.42,
            Self::MachineOil => 1.28,
        }
    }

    /// Round-trip coupling amplitude factor relative to ideal Ultragel contact on smooth carbon steel.
    /// Dry air gap blocks >99.99% of ultrasonic transmission!
    pub fn coupling_amplitude_factor(self, target_mat: SpecMaterial, contact_pressure: f32) -> f32 {
        if self == Self::NoneAir {
            return 0.0;
        }
        // Thin-layer acoustic transmission varies with couplant impedance & target impedance
        let z_c = self.z_mrayl();
        let z_m = target_mat.z_long_mrayl();
        // Relative to Ultragel (1.72 MRayl) on Carbon Steel (46.5 MRayl)
        let t_raw = (4.0 * z_c * z_m) / (z_c + z_m).powi(2);
        let t_ref = (4.0 * 1.72 * 46.47) / (1.72 + 46.47_f32).powi(2);
        let imp_ratio = (t_raw / t_ref).powf(0.65); // Thin-layer sub-wavelength coupling boost
        let press_fac = (0.35 + 0.65 * contact_pressure.clamp(0.05, 1.0)).clamp(0.2, 1.05);
        (imp_ratio * press_fac).clamp(0.0, 1.35)
    }

    pub fn film_color(self) -> Option<Color32> {
        match self {
            Self::NoneAir => None,
            Self::Water => Some(Color32::from_rgba_unmultiplied(90, 200, 255, 165)),
            Self::Ultragel => Some(Color32::from_rgba_unmultiplied(30, 235, 255, 215)),
            Self::Glycerin => Some(Color32::from_rgba_unmultiplied(245, 220, 130, 205)),
            Self::MachineOil => Some(Color32::from_rgba_unmultiplied(225, 175, 55, 205)),
        }
    }
}

/// Removable / integrated transducer shoes ("Sepatu Wedge" & Delay Lines)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WedgeShoe {
    NoneDirect,
    DelayLine10mm,
    DualRoof6Deg,
    Rexolite45,
    Rexolite60,
    Rexolite70,
    Perspex45,
    Perspex60,
    Perspex70,
}

impl WedgeShoe {
    pub fn all() -> [Self; 9] {
        [
            Self::NoneDirect,
            Self::DelayLine10mm,
            Self::DualRoof6Deg,
            Self::Rexolite45,
            Self::Rexolite60,
            Self::Rexolite70,
            Self::Perspex45,
            Self::Perspex60,
            Self::Perspex70,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::NoneDirect => "No Shoe (Direct 0° Wearplate)",
            Self::DelayLine10mm => "DLH-1 Rexolite Delay Line (10 mm, 0°)",
            Self::DualRoof6Deg => "Dual-Element TR Roof Delay (D790 0°)",
            Self::Rexolite45 => "ABWM-45° Rexolite Wedge (V=2337 m/s)",
            Self::Rexolite60 => "ABWM-60° Rexolite Wedge (V=2337 m/s)",
            Self::Rexolite70 => "ABWM-70° Rexolite Wedge (V=2337 m/s)",
            Self::Perspex45 => "IIW-45° Perspex/Acrylic Wedge (V=2730 m/s)",
            Self::Perspex60 => "IIW-60° Perspex/Acrylic Wedge (V=2730 m/s)",
            Self::Perspex70 => "IIW-70° Perspex/Acrylic Wedge (V=2730 m/s)",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::NoneDirect => "0° Direct",
            Self::DelayLine10mm => "0° Delay",
            Self::DualRoof6Deg => "0° Dual TR",
            Self::Rexolite45 => "45° Rexo",
            Self::Rexolite60 => "60° Rexo",
            Self::Rexolite70 => "70° Rexo",
            Self::Perspex45 => "45° Perspex",
            Self::Perspex60 => "60° Perspex",
            Self::Perspex70 => "70° Perspex",
        }
    }

    pub fn is_angled(self) -> bool {
        matches!(
            self,
            Self::Rexolite45
                | Self::Rexolite60
                | Self::Rexolite70
                | Self::Perspex45
                | Self::Perspex60
                | Self::Perspex70
        )
    }

    pub fn is_dual_tr(self) -> bool {
        matches!(self, Self::DualRoof6Deg)
    }

    pub fn is_delay_line(self) -> bool {
        matches!(self, Self::DelayLine10mm)
    }

    /// Acoustic velocity inside the wedge/delay material (m/s)
    pub fn wedge_velocity_ms(self) -> f32 {
        match self {
            Self::NoneDirect => 9600.0, // Alumina ceramic wearplate
            Self::DelayLine10mm
            | Self::DualRoof6Deg
            | Self::Rexolite45
            | Self::Rexolite60
            | Self::Rexolite70 => 2337.0, // Cross-linked polystyrene (Rexolite)
            Self::Perspex45 | Self::Perspex60 | Self::Perspex70 => 2730.0, // Acrylic / PMMA
        }
    }

    /// Physical machined incident angle (degrees) of the crystal inside the wedge
    pub fn incident_angle_deg(self) -> f32 {
        match self {
            Self::NoneDirect | Self::DelayLine10mm | Self::DualRoof6Deg => 0.0,
            // Machined for 45°, 60°, 70° shear wave in Carbon Steel (V_S = 3251 m/s) + tiny real tolerance:
            Self::Rexolite45 => 30.75, // asin(2337/3251 * sin(45.3°))
            Self::Rexolite60 => 38.72, // asin(2337/3251 * sin(60.4°))
            Self::Rexolite70 => 42.38, // asin(2337/3251 * sin(69.6°))
            Self::Perspex45 => 36.50,
            Self::Perspex60 => 46.82,
            Self::Perspex70 => 52.05,
        }
    }

    /// Nominal angle stamped on the wedge housing (for carbon steel)
    pub fn nominal_steel_deg(self) -> f32 {
        match self {
            Self::NoneDirect | Self::DelayLine10mm | Self::DualRoof6Deg => 0.0,
            Self::Rexolite45 | Self::Perspex45 => 45.0,
            Self::Rexolite60 | Self::Perspex60 => 60.0,
            Self::Rexolite70 | Self::Perspex70 => 70.0,
        }
    }

    /// True round-trip acoustic delay inside wearplate / delay-line / wedge (µs)
    pub fn true_wedge_delay_us(self) -> f32 {
        match self {
            Self::NoneDirect => 0.42,
            Self::DelayLine10mm => 8.56, // 2 * 10.0 mm / 2.337 mm/µs
            Self::DualRoof6Deg => 5.40,
            Self::Rexolite45 => 6.45,
            Self::Rexolite60 => 7.85,
            Self::Rexolite70 => 9.30,
            Self::Perspex45 => 5.85,
            Self::Perspex60 => 7.10,
            Self::Perspex70 => 8.40,
        }
    }

    /// Computes true refracted beam angle (deg) & wave mode (`is_shear`) in `mat` using Snell's Law!
    pub fn snell_refraction_in(self, mat: SpecMaterial) -> (f32, bool) {
        if !self.is_angled() {
            return (0.0, false);
        }
        let sin_i = self.incident_angle_deg().to_radians().sin();
        let v_w = self.wedge_velocity_ms();
        let sin_r_shear = (mat.v_shear_ms() / v_w) * sin_i;
        if sin_r_shear >= 0.994 {
            // Exceeds 2nd critical angle -> creeping/Rayleigh wave skimming near 84°
            (84.0, true)
        } else {
            (sin_r_shear.asin().to_degrees(), true)
        }
    }

    pub fn color(self) -> Color32 {
        match self {
            Self::NoneDirect => Color32::from_rgb(215, 70, 215),
            Self::DelayLine10mm => Color32::from_rgb(230, 195, 135),
            Self::DualRoof6Deg => Color32::from_rgb(55, 195, 195),
            Self::Rexolite45 | Self::Perspex45 => Color32::from_rgb(240, 195, 40),
            Self::Rexolite60 | Self::Perspex60 => Color32::from_rgb(40, 190, 85),
            Self::Rexolite70 | Self::Perspex70 => Color32::from_rgb(55, 125, 245),
        }
    }
}

/// Real-world Olympus / Panametrics-NDT Transducer Presets
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeCatalogId {
    OlympusA109S,     // 5.0 MHz, Ø12.7 mm Contact 0°
    OlympusA106S,     // 2.25 MHz, Ø12.7 mm Contact 0°
    OlympusV103,      // 1.0 MHz, Ø12.7 mm Contact 0°
    OlympusV202Delay, // 10.0 MHz, Ø6.35 mm Precision Delay Line
    OlympusD790Dual,  // 5.0 MHz, Ø11.0 mm Dual-Element Corrosion/Thickness
    OlympusA540S_45,  // 2.25 MHz, Ø12.7 mm + ABWM-45° Rexolite
    OlympusA540S_60,  // 2.25 MHz, Ø12.7 mm + ABWM-60° Rexolite
    OlympusA540S_70,  // 2.25 MHz, Ø12.7 mm + ABWM-70° Rexolite
    OlympusA550SMini, // 3.5 MHz, Ø9.5 mm Miniature + ABWS-60°
    OlympusA430SAws,  // 2.25 MHz, 16x16 mm AWS Weld + ABWM-60°
    PautArray64,      // Generic 64-element phased-array training probe
    CustomProbe,
}

impl ProbeCatalogId {
    pub fn all_presets() -> [Self; 11] {
        [
            Self::OlympusA109S,
            Self::OlympusA106S,
            Self::OlympusV103,
            Self::OlympusV202Delay,
            Self::OlympusD790Dual,
            Self::OlympusA540S_45,
            Self::OlympusA540S_60,
            Self::OlympusA540S_70,
            Self::OlympusA550SMini,
            Self::OlympusA430SAws,
            Self::PautArray64,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OlympusA109S => "A109S — 5 MHz Ø12.7mm Contact (No Wedge)",
            Self::OlympusA106S => "A106S — 2.25 MHz Ø12.7mm Contact (SS/Coarse)",
            Self::OlympusV103 => "V103 — 1.0 MHz Ø12.7mm Contact",
            Self::OlympusV202Delay => "V202 + DLH-1 — 10 MHz Ø6.35mm Delay Line",
            Self::OlympusD790Dual => "D790-SM — 5 MHz Ø11mm Dual TR (Corrosion)",
            Self::OlympusA540S_45 => "A540S + ABWM-45° — 2.25 MHz Ø12.7mm Shear",
            Self::OlympusA540S_60 => "A540S + ABWM-60° — 2.25 MHz Ø12.7mm Shear",
            Self::OlympusA540S_70 => "A540S + ABWM-70° — 2.25 MHz Ø12.7mm Shear",
            Self::OlympusA550SMini => "A550S Mini + ABWS-60° — 3.5 MHz Ø9.5mm",
            Self::OlympusA430SAws => "A430S AWS + ABWM-60° — 2.25 MHz 16mm Sq",
            Self::PautArray64 => "PA64 training array — 64 elements, 0.6mm pitch",
            Self::CustomProbe => "Custom Transducer & Shoe Setup",
        }
    }

    /// Returns `(freq_mhz, crystal_dia_mm, bandwidth_pct, shoe)`
    pub fn specs(self) -> (f32, f32, f32, WedgeShoe) {
        match self {
            Self::OlympusA109S => (5.0, 12.7, 65.0, WedgeShoe::NoneDirect),
            Self::OlympusA106S => (2.25, 12.7, 60.0, WedgeShoe::NoneDirect),
            Self::OlympusV103 => (1.0, 12.7, 55.0, WedgeShoe::NoneDirect),
            Self::OlympusV202Delay => (10.0, 6.35, 80.0, WedgeShoe::DelayLine10mm),
            Self::OlympusD790Dual => (5.0, 11.0, 72.0, WedgeShoe::DualRoof6Deg),
            Self::OlympusA540S_45 => (2.25, 12.7, 62.0, WedgeShoe::Rexolite45),
            Self::OlympusA540S_60 => (2.25, 12.7, 62.0, WedgeShoe::Rexolite60),
            Self::OlympusA540S_70 => (2.25, 12.7, 62.0, WedgeShoe::Rexolite70),
            Self::OlympusA550SMini => (3.5, 9.5, 70.0, WedgeShoe::Rexolite60),
            Self::OlympusA430SAws => (2.25, 16.0, 55.0, WedgeShoe::Rexolite60),
            Self::PautArray64 => (5.0, 9.6, 65.0, WedgeShoe::Rexolite60),
            Self::CustomProbe => (4.0, 10.0, 62.0, WedgeShoe::Rexolite60),
        }
    }
}

/// Real EPOCH XT Digital Receiver Filter Bands
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum XtFilterBand {
    Broadband_0_2_10,
    Low_0_5_4_0,
    Std_1_5_8_5,
    High_5_0_15_0,
    Wide_2_0_21_5,
}

impl XtFilterBand {
    pub fn label(self) -> &'static str {
        match self {
            Self::Broadband_0_2_10 => "0.2-10.0",
            Self::Low_0_5_4_0 => "0.5-4.0",
            Self::Std_1_5_8_5 => "1.5-8.5",
            Self::High_5_0_15_0 => "5.0-15.0",
            Self::Wide_2_0_21_5 => "2.0-21.5",
        }
    }

    pub fn bounds_mhz(self) -> (f32, f32) {
        match self {
            Self::Broadband_0_2_10 => (0.2, 10.0),
            Self::Low_0_5_4_0 => (0.5, 4.0),
            Self::Std_1_5_8_5 => (1.5, 8.5),
            Self::High_5_0_15_0 => (5.0, 15.0),
            Self::Wide_2_0_21_5 => (2.0, 21.5),
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Broadband_0_2_10 => Self::Std_1_5_8_5,
            Self::Std_1_5_8_5 => Self::Low_0_5_4_0,
            Self::Low_0_5_4_0 => Self::High_5_0_15_0,
            Self::High_5_0_15_0 => Self::Wide_2_0_21_5,
            Self::Wide_2_0_21_5 => Self::Broadband_0_2_10,
        }
    }

    /// Bandpass gain response for probe frequency `f_mhz` and noise reduction factor `(signal_mult, grass_mult)`
    pub fn response_at(self, f_mhz: f32) -> (f32, f32) {
        let (lo, hi) = self.bounds_mhz();
        let sig = if f_mhz < lo {
            (f_mhz / lo).powi(2).clamp(0.12, 1.0)
        } else if f_mhz > hi {
            (hi / f_mhz).powi(2).clamp(0.12, 1.0)
        } else {
            1.0
        };
        // Narrower / lower high-cutoff filters dramatically suppress high-frequency grain grass!
        let grass_bw = ((hi - lo) / 12.0).sqrt().clamp(0.42, 1.35);
        let hi_cut = (hi / 10.0).clamp(0.35, 1.25);
        (sig, (grass_bw * hi_cut).clamp(0.28, 1.35))
    }
}

/// ASME B36.10M / B36.19M Nominal Pipe Sizes (NPS)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PipeNps {
    Nps2,
    Nps4,
    Nps6,
    Nps8,
    Nps10,
    Nps12,
    Nps16,
    Nps20,
    Nps24,
}

impl PipeNps {
    pub fn all() -> [Self; 9] {
        [
            Self::Nps2,
            Self::Nps4,
            Self::Nps6,
            Self::Nps8,
            Self::Nps10,
            Self::Nps12,
            Self::Nps16,
            Self::Nps20,
            Self::Nps24,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Nps2 => "NPS 2\" (OD 60.3 mm)",
            Self::Nps4 => "NPS 4\" (OD 114.3 mm)",
            Self::Nps6 => "NPS 6\" (OD 168.3 mm)",
            Self::Nps8 => "NPS 8\" (OD 219.1 mm)",
            Self::Nps10 => "NPS 10\" (OD 273.1 mm)",
            Self::Nps12 => "NPS 12\" (OD 323.9 mm)",
            Self::Nps16 => "NPS 16\" (OD 406.4 mm)",
            Self::Nps20 => "NPS 20\" (OD 508.0 mm)",
            Self::Nps24 => "NPS 24\" (OD 609.6 mm)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Nps2 => "2\"",
            Self::Nps4 => "4\"",
            Self::Nps6 => "6\"",
            Self::Nps8 => "8\"",
            Self::Nps10 => "10\"",
            Self::Nps12 => "12\"",
            Self::Nps16 => "16\"",
            Self::Nps20 => "20\"",
            Self::Nps24 => "24\"",
        }
    }

    pub fn od_mm(self) -> f32 {
        match self {
            Self::Nps2 => 60.3,
            Self::Nps4 => 114.3,
            Self::Nps6 => 168.3,
            Self::Nps8 => 219.1,
            Self::Nps10 => 273.1,
            Self::Nps12 => 323.9,
            Self::Nps16 => 406.4,
            Self::Nps20 => 508.0,
            Self::Nps24 => 609.6,
        }
    }

    pub fn nominal_inch(self) -> f32 {
        self.od_mm() / 25.4
    }
}

/// ASME B36.10M Wall Thickness Schedules
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PipeSchedule {
    Sch10,
    Sch40Std,
    Sch80Xs,
    Sch120,
    Sch160,
    Xxs,
    Custom,
}

impl PipeSchedule {
    pub fn all() -> [Self; 7] {
        [
            Self::Sch10,
            Self::Sch40Std,
            Self::Sch80Xs,
            Self::Sch120,
            Self::Sch160,
            Self::Xxs,
            Self::Custom,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sch10 => "SCH 10",
            Self::Sch40Std => "SCH 40 / STD",
            Self::Sch80Xs => "SCH 80 / XS",
            Self::Sch120 => "SCH 120",
            Self::Sch160 => "SCH 160",
            Self::Xxs => "XXS (Double Extra Strong)",
            Self::Custom => "Custom Thickness",
        }
    }

    /// Exact ASME B36.10M pipe wall thickness in mm for `(nps, schedule)`
    pub fn wall_thickness_mm(self, nps: PipeNps) -> Option<f32> {
        match self {
            Self::Custom => None,
            Self::Sch10 => Some(match nps {
                PipeNps::Nps2 => 2.77, // B36.19M 10S
                PipeNps::Nps4 => 3.05, // B36.19M 10S
                PipeNps::Nps6 => 3.40, // B36.19M 10S
                PipeNps::Nps8 | PipeNps::Nps10 | PipeNps::Nps12 | PipeNps::Nps16 => 6.35,
                PipeNps::Nps20 => 6.35,
                PipeNps::Nps24 => 6.35,
            }),
            Self::Sch40Std => Some(match nps {
                PipeNps::Nps2 => 3.91,
                PipeNps::Nps4 => 6.02,
                PipeNps::Nps6 => 7.11,
                PipeNps::Nps8 => 8.18,
                PipeNps::Nps10 => 9.27,
                PipeNps::Nps12 => 10.31,
                PipeNps::Nps16 => 12.70,
                PipeNps::Nps20 => 15.09,
                PipeNps::Nps24 => 17.48,
            }),
            Self::Sch80Xs => Some(match nps {
                PipeNps::Nps2 => 5.54,
                PipeNps::Nps4 => 8.56,
                PipeNps::Nps6 => 10.97,
                PipeNps::Nps8 => 12.70,
                PipeNps::Nps10 => 15.09,
                PipeNps::Nps12 => 17.48,
                PipeNps::Nps16 => 21.44,
                PipeNps::Nps20 => 26.19,
                PipeNps::Nps24 => 30.96,
            }),
            Self::Sch120 => Some(match nps {
                PipeNps::Nps2 => 6.35,
                PipeNps::Nps4 => 11.13,
                PipeNps::Nps6 => 14.27,
                PipeNps::Nps8 => 18.26,
                PipeNps::Nps10 => 21.44,
                PipeNps::Nps12 => 25.40,
                PipeNps::Nps16 => 30.96,
                PipeNps::Nps20 => 38.10,
                PipeNps::Nps24 => 46.02,
            }),
            Self::Sch160 => Some(match nps {
                PipeNps::Nps2 => 8.74,
                PipeNps::Nps4 => 13.49,
                PipeNps::Nps6 => 18.26,
                PipeNps::Nps8 => 23.01,
                PipeNps::Nps10 => 28.58,
                PipeNps::Nps12 => 33.32,
                PipeNps::Nps16 => 40.49,
                PipeNps::Nps20 => 50.01,
                PipeNps::Nps24 => 59.54,
            }),
            Self::Xxs => Some(match nps {
                PipeNps::Nps2 => 11.07,
                PipeNps::Nps4 => 17.12,
                PipeNps::Nps6 => 21.95,
                PipeNps::Nps8 => 22.23,
                PipeNps::Nps10 => 25.40,
                PipeNps::Nps12 => 25.40,
                PipeNps::Nps16 => 32.0,
                PipeNps::Nps20 => 38.1,
                PipeNps::Nps24 => 44.5,
            }),
        }
    }
}
