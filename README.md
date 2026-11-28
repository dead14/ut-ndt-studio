# UT Studio — Realistic 3D Ultrasonic NDT & EPOCH XT Workstation *(v2.0 Beta — 100% Free & Open Source)*

> [!NOTE]
> **Status Proyek: v2.0 BETA (100% Gratis / Free & Open Source)**
>
> Versi **v2.0 Beta** ini merupakan perombakan total (*major physics & UI overhaul*) untuk mendekati perilaku fisik alat **Olympus / Panametrics-NDT EPOCH XT** asli dan standar blok kalibrasi **ISO 2400 (V1)**, **ISO 7963 (V2)**, **ASME Section V**, serta **ASME B36.10M**.
> - Walaupun akurasi geometri 3D dan fisika UT sudah jauh ditingkatkan, aplikasi ini masih berstatus **Beta** untuk media belajar/latihan simulasi (bukan acuan sertifikasi pengujian lapangan resmi) dan **akan terus di-update secara berkala serta tetap 100% GRATIS**.
> - Masukan & koreksi teknis dari rekan-rekan NDT/UT Level I–III sangat diterima di tab **[Issues](https://github.com/dead14/ut-ndt-studio/issues)**!

Aplikasi desktop simulasi **Ultrasonic Testing (UT / NDT)** berbasis **Rust** dan **egui (`eframe`)** dengan antarmuka **Modern Dark Studio**, tampilan interaktif **3D + 2D**, serta replika panel depan **Olympus EPOCH XT**.

![UT Studio v2.0 Screenshot](docs/screenshot.png)

---

## Pembaruan Utama di v2.0 Beta

1. **Replika Autentik Olympus EPOCH XT**:
   - Layar VGA dengan *dotted graticule* `10 × 5` divisi, gelombang A-Scan hijau bergetar *real-time* **60 FPS** sesuai **PRF (`10–1000 Hz`)**, *carrier* RF multi-siklus *6× supersampled*, serta *grass* (derau butir material) dinamis.
   - Susunan tombol fisik autentik: navigasi *diamond* hijau (`▲ ▼ ◄ ►` + `ENTER`), `GAIN` (siklus langkah `0.1 / 0.5 / 1.0 / 2.0 / 6.0 dB` & `REF GAIN`), `FREEZE`, `PEAK MEM`, `CAL` (`CAL ZERO` & `CAL VEL` 2-titik), `VEL / REJECT`, `2ND F`, `ZERO / ZOOM`, `GATES`, `PULSER` (`50–475 V`, *Damping* `50/63/150/400 Ω`), `RCVR` (pita filter `0.2–10.0`, `1.5–8.5`, `0.5–4.0`, `5.0–15.0`, `2.0–21.5 MHz` & `Full / Half+ / Half- / RF`), serta `MEAS SETUP` (**DAC**, **TCG**, dan **Echo-to-Echo**).
   - Mendukung *Mouse Scroll Wheel* langsung di atas layar LCD layaknya memutar *thumbwheel* EPOCH XT asli.
2. **Fisika Couplant, Impedansi Akustik ($Z = \rho v$) & Hukum Snellius**:
   - Pilihan **Couplant**: `Ultragel II`, `Glycerin` (*High-Z*), `Water`, `SAE 30 Oil`, hingga **`Dry / No Couplant (Air Gap)`** (saat tanpa couplant, *mismatch* impedansi udara memutus seluruh gema benda uji dan hanya menyisakan *Main Bang* / pantulan internal sepatu *wedge*!).
   - Pengaruh tekanan tangan (*Hand Pressure*) dan kekasaran permukaan (*Surface Roughness Ra*).
3. **Katalog Probe Olympus & Sepatu Wedge Lepas-Pasang**:
   - Katalog transduser nyata: `A109S` (`5 MHz Ø12.7mm` tanpa sepatu), `A106S` (`2.25 MHz`), `V103` (`1 MHz Ø25.4mm`), `V202 + DLH-1` (`10 MHz` *Delay Line*), **`D790-SM` (`5 MHz` *Dual-Element TR* khusus korosi/ketebalan)**, `A540S` (`4 MHz` + sepatu Rexolite `ABWM 45°/60°/70°`), `A550S Mini` (`Ø6.35mm`), dan `A430S AWS`.
   - Diameter kristal (`Ø5–28 mm`), frekuensi (`0.5–15 MHz`), dan **Sepatu Wedge** (`No Wedge`, `Delay Line`, `Dual Roof`, `Rexolite`, `Perspex`) dapat dikustomisasi — sudut bias otomatis dihitung dengan **Hukum Snellius** saat mengganti material!
4. **Geometri Blok Kalibrasi 3D & 2D Akurat**:
   - **IIW Type 1 / V1 (ISO 2400)**: `300 × 100 × 25 mm` dengan lubang tembus `Ø50 mm` (opsi *Open Hole* ASTM E164 atau *Perspex Plug* ISO 2400), lubang SDH `Ø1.5 mm`, slot resolusi `85 / 91 / 100 mm` di titik `200 mm`, dan kuadran `R100`.
   - **V2 Miniature (ISO 7963)**: `75 × 43 mm` dengan busur `R25` & `R50`, sisi bawah miring garis singgung eksak, lubang referensi `Ø5 mm / Ø1.5 mm`, dan pilihan material **SS 304** atau **CS 1018**.
   - **ASME Section V Basic Block (T-434.2.1)** & **5-Step Wedge (5–25 mm)**.
   - **Corrosion & Pitting Step Block**: Dilengkapi mangkuk erosi (*wall thinning*), *Flat-Bottom Holes* (FBH), *ID Pitting*, lapisan cat (*Paint Coating* untuk latihan **Echo-to-Echo**), dan **Live Thickness B-Scan**.
5. **Material Teknik, Tabel Pipa ASME B36.10M & Artificial Defect Lab**:
   - **6 Material**: Carbon Steel 1018, Stainless Steel 304 (atenuasi & *grass* tinggi), Duplex 2205, Aluminum 6061, Inconel 625, dan Cast Iron.
   - **ASME B36.10M Pipe Schedules**: `NPS 2"` s/d `NPS 24"` dengan `SCH 10`, `SCH 40/STD`, `SCH 80/XS`, `SCH 120`, `SCH 160`, `XXS`, atau ketebalan kustom.
   - **Pembuat Cacat Buatan (*Artificial Defects*)**: Sidewall LOF, Root Crack, Incomplete Penetration, Porosity, Slag, Lamination, SDH, FBH, Pitting Corrosion, dan General Wall Loss.

---

## Cara Menjalankan

### Opsi A — Download Langsung File `.exe` (Windows x64, Tanpa Install Rust)

1. Buka halaman **[GitHub Releases](https://github.com/dead14/ut-ndt-studio/releases/latest)** atau download langsung **[UT-Studio-v2.0.0-beta-windows-x64.exe](https://github.com/dead14/ut-ndt-studio/releases/download/v2.0.0-beta/UT-Studio-v2.0.0-beta-windows-x64.exe)**.
2. Klik dua kali file `.exe` tersebut untuk langsung menjalankan aplikasi.
3. *(Opsional)* Jika muncul peringatan **Windows SmartScreen** karena binary belum di-code-sign, klik **More info** → **Run anyway**.

---

### Opsi B — Build & Jalankan dari Source Code

#### 1. Prasyarat
- **Git** — [git-scm.com](https://git-scm.com/)
- **Rust & Cargo** — [rustup.rs](https://rustup.rs/)
- **C/C++ Build Tools** (Visual Studio Build Tools C++ di Windows / `build-essential libgtk-3-dev` di Linux / Xcode CLT di macOS)

#### 2. Clone & Run (Mode Release)
```bash
git clone https://github.com/dead14/ut-ndt-studio.git
cd ut-ndt-studio
cargo run --release
```

#### 3. Build File Executable Standalone
```bash
cargo build --release
```
Hasil build tersedia di `target/release/ut_simulator.exe` (Windows) atau `target/release/ut_simulator` (Linux/macOS).

---

## Kontrol & Pintasan (Shortcuts)

| Area / Tombol | Fungsi |
| :--- | :--- |
| **3D Viewport (`Left-Drag` / `Scroll`)** | Putar kamera 3D (Orbit) / Zoom |
| **3D Viewport (`Right-Drag` / `Shift+Drag`)** | Geser posisi probe langsung di permukaan 3D |
| **2D Cross-Section (`Left-Drag` / `Right-Click`)** | Geser posisi probe / Balik arah hadap probe |
| **EPOCH XT LCD (`Scroll` / `Click` / `Drag`)** | Putar nilai parameter aktif / Pilih sel parameter / Geser posisi Gate 1 |
| `←` / `→` / `↑` / `↓` | Geser probe aksial / keliling pipa (`Shift + ←/→` untuk RX probe) |
| `Space` | Freeze / Live A-Scan |
| `F2` / `F3` / `F10` | Toggle dock EPOCH XT / Toggle Cap Damping / Simpan Screenshot |
