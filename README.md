# UT Studio — 3D Ultrasonic NDT Training Workstation *(BETA — 100% Free & Open Source)*

> [!WARNING]
> **Status Proyek: BETA (Gratis / Free & Open Source)**
>
> Aplikasi ini masih dalam tahap **pengembangan awal (Beta)**:
> - **Visualisasi 3D**: Masih terdapat banyak ketidakakuratan pada geometri 3D, posisi probe, dan tampilan berkas gelombang.
> - **Fisika Ultrasonik (UT)**: Simulasi fisika akustik, refleksi, atenuasi, kalibrasi, serta kurva DAC masih memiliki penyederhanaan dan beberapa kekeliruan dibandingkan kondisi inspeksi nyata di lapangan.
> - **Tujuan Penggunaan**: Hanya untuk media belajar & latihan simulasi — **bukan** acuan resmi pengujian/sertifikasi NDT lapangan.
> - **Pengembangan Berkelanjutan**: Proyek ini akan **terus di-update** secara berkala untuk memperbaiki model 3D, akurasi fisika UT, dan menambah fitur baru — dan **dipastikan tetap 100% GRATIS (Free)**.
> - Masukan, koreksi teknis dari rekan-rekan NDT/UT Inspector, dan laporan bug sangat diterima melalui tab **[Issues](https://github.com/dead14/ut-ndt-studio/issues)**!

Aplikasi desktop simulasi dan latihan **Ultrasonic Testing (UT / NDT)** berbasis **Rust** dan **egui (`eframe`)** dengan tampilan interaktif **3D + 2D** serta instrumen flaw detector digital (**Digital XT Pro**, **Digital UT-3**, dan **Analog UT-7**).

![UT Studio Screenshot](docs/screenshot.png)

---

## Fitur Utama (Versi Beta)

- **Mode Inspeksi Lengkap**:
  - **Standard UT** (Pulse-Echo, Through-Transmission, Tandem Pitch-Catch)
  - **TOFD** (*Time of Flight Diffraction*)
  - **AUT Strip** (*Automated Ultrasonic Testing* Strip Chart & Color Maps)
  - **RAST** (*Real-time Angle/Range Scan*)
  - **TKY Joint** (Inspeksi sambungan pipa T/K/Y)
- **Blok Kalibrasi Standar ISO & ASME**:
  - **V1 (ISO 2400 / IIW-1)** — `300 × 100 × 25 mm`, kuadran `R100`, insert Perspex `Ø50 mm`, lubang SDH `Ø1.5 mm`, step `85/91/100 mm`
  - **V2 (ISO 7963 / IIW-2)** — busur konsentris `R25` & `R50`, lubang `Ø5 mm`
  - **ASME Section V Basic Block** — lubang SDH `1/4T`, `1/2T`, `3/4T` + notch OD/ID untuk pembuatan kurva **DAC** manual
  - **Step Wedge (5–25 mm)** — kalibrasi probe lurus `0°`
- **Spesimen 3D Interaktif**:
  - `Pipe Cylinder (Weld)`, `Pipe Cylinder (No Weld)`, `Elbow 90°`, `Elbow 45°`, `Pipe TEE`, dan `Flat Plate (Weld)`
  - Mendukung tampilan **Split 3D + 2D**, **3D Specimen**, atau **2D Cross-Section**, lengkap dengan slider **X-Ray** dan **Wireframe**
- **Probe & Simulasi Fisika Akustik *(terus disempurnakan)***:
  - Probe `0°` (Longitudinal, `5920 m/s`), `45°`, `60°`, dan `70°` (Shear, `3251 m/s`) dengan wedge delay, beam spread, near-field Fresnel, serta atenuasi material
  - Kalibrasi 2-titik (`CAL ZERO` & `CAL VEL`), pembuatan kurva **DAC** manual, **Gate 1 / Gate 2**, **Peak Memory**, **Freeze**, **Cap Damping**, dan **Training Lab**

---

## Cara Menjalankan

### Opsi A — Download Langsung File `.exe` (Windows x64, Tanpa Install Rust)

1. Buka halaman **[GitHub Releases](https://github.com/dead14/ut-ndt-studio/releases/latest)** atau download langsung **[UT-Studio-v1.0.0-windows-x64.exe](https://github.com/dead14/ut-ndt-studio/releases/download/v1.0.0/UT-Studio-v1.0.0-windows-x64.exe)**.
2. Klik dua kali file `.exe` tersebut untuk langsung menjalankan aplikasi.
3. *(Opsional)* Jika muncul peringatan **Windows SmartScreen** karena binary belum di-code-sign, klik **More info** → **Run anyway**.

---

### Opsi B — Build & Jalankan dari Source Code

#### 1. Prasyarat (Prerequisites)

Pastikan sudah terinstal:

1. **Git** — [git-scm.com](https://git-scm.com/)
2. **Rust & Cargo** (edisi 2021, disarankan Rust versi stabil terbaru) — instal via [rustup.rs](https://rustup.rs/)
3. **C/C++ Build Tools** (dibutuhkan oleh Rust & GUI native):
   - **Windows**: Instal [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (pilih workload **Desktop development with C++**), atau gunakan toolchain `x86_64-pc-windows-gnu` dengan MinGW-w64.
   - **Linux (Ubuntu/Debian)**:
     ```bash
     sudo apt update
     sudo apt install -y build-essential pkg-config libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
     ```
   - **macOS**:
     ```bash
     xcode-select --install
     ```

#### 2. Clone Repository

```bash
git clone https://github.com/dead14/ut-ndt-studio.git
cd ut-ndt-studio
```

#### 3. Jalankan Aplikasi (Disarankan Mode Release)

Mode `--release` sangat disarankan agar animasi 3D dan simulasi A-Scan berjalan mulus:

```bash
cargo run --release
```

*(Untuk mode development / compile lebih cepat saat mengedit kode, bisa jalankan `cargo run`)*

#### 4. Build File Executable Standalone

Jika ingin menghasilkan file binary siap pakai tanpa perlu menjalankan `cargo run` lagi:

```bash
cargo build --release
```

Hasil build akan berada di:
- **Windows**: `target/release/ut_simulator.exe`
- **Linux / macOS**: `target/release/ut_simulator`

Kamu bisa langsung klik dua kali file `ut_simulator.exe` tersebut untuk menjalankan aplikasi.

#### Opsi CLI Tambahan

Mengambil screenshot otomatis lalu menutup aplikasi:

```bash
cargo run --release -- --screenshot preview.png
```

---

## Kontrol & Pintasan (Shortcuts)

### Mouse
| Area | Aksi | Fungsi |
| :--- | :--- | :--- |
| **3D Viewport** | `Left-Drag` | Putar kamera (Orbit 3D) |
| **3D Viewport** | `Scroll` | Zoom in / out |
| **3D Viewport** | `Right-Drag` / `Shift + Drag` | Geser posisi probe di spesimen 3D |
| **2D Cross-Section** | `Left-Drag` | Geser posisi probe |
| **2D Cross-Section** | `Right-Click` | Balik arah pancaran probe (Flip Direction) |

### Keyboard
| Tombol | Fungsi |
| :--- | :--- |
| `←` / `→` | Geser TX probe pada penampang (atau posisi TKY) |
| `↑` / `↓` | Geser posisi scan sepanjang keliling pipa/lasan |
| `Shift + ←` / `→` | Geser RX probe (mode TOFD / Tandem / Through-Transmission) |
| `F2` | Sembunyikan / tampilkan panel UT Flaw Detector |
| `F3` | Aktifkan / matikan Cap Damping (`DAMP`) |
| `F9` / `F10` | Simpan tangkapan layar ke `ut_screenshot.png` |

---

## Alur Latihan Singkat (Quick Start)

1. Pilih probe di sidebar kiri (`0°`, `45°`, `60°`, atau `70°`).
2. Pilih blok kalibrasi (**V1**, **V2**, atau **Step Wedge**) untuk melakukan kalibrasi **Zero** dan **Velocity** menggunakan tombol `CAL Z/VEL` pada instrumen **Digital XT Pro**.
3. Pindah ke blok **ASME** untuk membangun kurva **DAC** secara manual (`DAC SETUP` → `ADD PT` pada lubang `1/4T`, `1/2T`, `3/4T`).
4. Pilih spesimen uji di bar atas (misal `Pipe Cylinder (Weld)`, `Elbow 90°`, `Flat Plate (Weld)`) dan mulai inspeksi cacat las!

---

## Struktur Proyek

```text
ut-ndt-studio/
├── Cargo.toml           # Konfigurasi paket & dependensi Rust
├── Cargo.lock           # Lockfile dependensi
├── docs/
│   └── screenshot.png   # Tangkapan layar aplikasi
└── src/
    ├── main.rs          # Entry point aplikasi & konfigurasi window eframe
    ├── model.rs         # Model data probe, spesimen, blok kalibrasi, dan state simulasi
    ├── physics.rs       # Mesin fisika ultrasonik (A-Scan, TOFD, AUT Strip, refleksi, DAC)
    ├── instrument_xt.rs # Panel instrumen UT Digital XT Pro & kalibrasi 2-titik
    ├── viewer3d.rs      # Renderer 3D spesimen, blok kalibrasi, dan berkas gelombang
    └── ui.rs            # Antarmuka utama, kontrol keyboard/mouse, dan Training Lab
```

---

## Troubleshooting

- **Gagal link / missing `link.exe` di Windows**: Pastikan **Visual Studio Build Tools (C++ workload)** sudah terinstal, atau aktifkan toolchain GNU (`rustup default stable-x86_64-pc-windows-gnu`) beserta MinGW-w64.
- **Layar hitam / error OpenGL**: Pastikan driver GPU sudah diperbarui (aplikasi menggunakan rendering grafis OpenGL melalui `eframe`/`glow`).
