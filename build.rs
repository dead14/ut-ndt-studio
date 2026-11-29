// SPDX-License-Identifier: LicenseRef-UTStudio-NC-SA
// Copyright (c) 2026 dead14 (https://github.com/dead14/ut-ndt-studio)
// Embeds Windows PE VersionInfo (Copyright, Author, Repo URL, OriginalFilename) and UTX Application Icon
// directly into the compiled UTX.exe binary with zero external crate or windres requirements.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=LICENSE");
    println!("cargo:rerun-if-changed=assets/utx_icon_32.raw");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_path = out_dir.join("utx_metadata.res");
    let res_bytes = build_windows_res_file();
    fs::write(&res_path, &res_bytes).expect("Failed to write Windows .res metadata");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        let obj_path = out_dir.join("utx_metadata.o");
        let windres_ok = Command::new("windres")
            .args([
                "-J",
                "res",
                "-i",
                res_path.to_str().unwrap(),
                "-O",
                "coff",
                "-o",
                obj_path.to_str().unwrap(),
            ])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if windres_ok {
            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
        } else {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
    } else {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    }
}

fn align4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn push_res_record(
    out: &mut Vec<u8>,
    type_id: u16,
    name_id: u16,
    mem_flags: u16,
    lang_id: u16,
    data: &[u8],
) {
    align4(out);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&type_id.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&name_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&mem_flags.to_le_bytes());
    out.extend_from_slice(&lang_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    align4(out);
}

fn build_windows_res_file() -> Vec<u8> {
    let mut res = Vec::with_capacity(8192);
    push_res_record(&mut res, 0, 0, 0, 0, &[]);

    let icon_dib = build_32x32_argb_icon_dib();
    push_res_record(&mut res, 3, 1, 0x1010, 0x0409, &icon_dib);

    let mut grp = Vec::with_capacity(20);
    grp.extend_from_slice(&0u16.to_le_bytes());
    grp.extend_from_slice(&1u16.to_le_bytes());
    grp.extend_from_slice(&1u16.to_le_bytes());
    grp.push(32);
    grp.push(32);
    grp.push(0);
    grp.push(0);
    grp.extend_from_slice(&1u16.to_le_bytes());
    grp.extend_from_slice(&32u16.to_le_bytes());
    grp.extend_from_slice(&(icon_dib.len() as u32).to_le_bytes());
    grp.extend_from_slice(&1u16.to_le_bytes());
    push_res_record(&mut res, 14, 1, 0x1030, 0x0409, &grp);

    let ver_info = build_vs_version_info();
    push_res_record(&mut res, 16, 1, 0x0030, 0x0409, &ver_info);

    res
}

fn build_ver_node(
    w_type: u16,
    key: &str,
    val_bytes: &[u8],
    w_val_len: u16,
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&w_val_len.to_le_bytes());
    out.extend_from_slice(&w_type.to_le_bytes());
    for ch in key.encode_utf16().chain(std::iter::once(0)) {
        out.extend_from_slice(&ch.to_le_bytes());
    }
    if !val_bytes.is_empty() || !children.is_empty() {
        align4(&mut out);
    }
    if !val_bytes.is_empty() {
        out.extend_from_slice(val_bytes);
    }
    for child in children {
        align4(&mut out);
        out.extend_from_slice(child);
    }
    let total_len = out.len() as u16;
    out[0..2].copy_from_slice(&total_len.to_le_bytes());
    out
}

fn build_string_entry(key: &str, value: &str) -> Vec<u8> {
    let utf16_words: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let mut val_bytes = Vec::with_capacity(utf16_words.len() * 2);
    for w in &utf16_words {
        val_bytes.extend_from_slice(&w.to_le_bytes());
    }
    build_ver_node(1, key, &val_bytes, utf16_words.len() as u16, &[])
}

fn build_vs_version_info() -> Vec<u8> {
    let mut fixed = Vec::with_capacity(52);
    fixed.extend_from_slice(&0xFEEF04BDu32.to_le_bytes());
    fixed.extend_from_slice(&0x00010000u32.to_le_bytes());
    fixed.extend_from_slice(&0x00020001u32.to_le_bytes());
    fixed.extend_from_slice(&0x00000000u32.to_le_bytes());
    fixed.extend_from_slice(&0x00020001u32.to_le_bytes());
    fixed.extend_from_slice(&0x00000000u32.to_le_bytes());
    fixed.extend_from_slice(&0x0000003Fu32.to_le_bytes());
    fixed.extend_from_slice(&0x00000000u32.to_le_bytes());
    fixed.extend_from_slice(&0x00040004u32.to_le_bytes());
    fixed.extend_from_slice(&0x00000001u32.to_le_bytes());
    fixed.extend_from_slice(&0x00000000u32.to_le_bytes());
    fixed.extend_from_slice(&0x00000000u32.to_le_bytes());
    fixed.extend_from_slice(&0x00000000u32.to_le_bytes());

    let strings = vec![
        build_string_entry("CompanyName", "dead14 (https://github.com/dead14/ut-ndt-studio)"),
        build_string_entry(
            "FileDescription",
            "UTX — 3D Ultrasonic NDT & EPOCH XT Workstation (Free Non-Commercial by @dead14)",
        ),
        build_string_entry("FileVersion", "2.1.0.0"),
        build_string_entry("InternalName", "UTX"),
        build_string_entry(
            "LegalCopyright",
            "Copyright (c) 2026 dead14 (github.com/dead14/ut-ndt-studio). 100% Free Non-Commercial — Do Not Sell or Rebrand.",
        ),
        build_string_entry(
            "LegalTrademarks",
            "Official Repository: https://github.com/dead14/ut-ndt-studio",
        ),
        build_string_entry("OriginalFilename", "UTX.exe"),
        build_string_entry("ProductName", "UTX by @dead14"),
        build_string_entry("ProductVersion", "2.1.0 Stable (github.com/dead14/ut-ndt-studio)"),
        build_string_entry(
            "Comments",
            "100% GRATIS oleh @dead14. Jika Anda membayar untuk aplikasi ini, Anda telah ditipu. Unduh resmi: https://github.com/dead14/ut-ndt-studio",
        ),
    ];

    let string_table = build_ver_node(1, "040904B0", &[], 0, &strings);
    let string_file_info = build_ver_node(1, "StringFileInfo", &[], 0, &[string_table]);

    let mut trans = Vec::with_capacity(4);
    trans.extend_from_slice(&0x0409u16.to_le_bytes());
    trans.extend_from_slice(&0x04B0u16.to_le_bytes());
    let var_node = build_ver_node(0, "Translation", &trans, 4, &[]);
    let var_file_info = build_ver_node(1, "VarFileInfo", &[], 0, &[var_node]);

    build_ver_node(
        0,
        "VS_VERSION_INFO",
        &fixed,
        fixed.len() as u16,
        &[string_file_info, var_file_info],
    )
}

fn build_32x32_argb_icon_dib() -> Vec<u8> {
    let w = 32usize;
    let h = 32usize;
    let rgba: &[u8] = include_bytes!("assets/utx_icon_32.raw");

    let mut dib = Vec::with_capacity(40 + w * h * 4 + (w * h / 8));
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(w as i32).to_le_bytes());
    dib.extend_from_slice(&((h * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&((w * h * 4) as u32).to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());

    for y in (0..h).rev() {
        for x in 0..w {
            let idx = (y * w + x) * 4;
            dib.push(rgba[idx + 2]);
            dib.push(rgba[idx + 1]);
            dib.push(rgba[idx]);
            dib.push(rgba[idx + 3]);
        }
    }
    dib.extend(std::iter::repeat_n(0u8, 128));
    dib
}
