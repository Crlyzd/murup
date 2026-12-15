use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "src/tray/icon.rs"]
mod icon;

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=src/tray/icon.rs");
    slint_build::compile("ui/app.slint")?;

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_icon()?;
    }

    Ok(())
}

fn embed_windows_icon() -> Result<(), Box<dyn Error>> {
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let ico_path = out_dir.join("murup.ico");
    let rc_path = out_dir.join("murup.rc");
    let res_path = out_dir.join("murup.res");

    let ico_bytes = build_multi_size_ico(&[16, 32, 48, 256]);
    fs::write(&ico_path, ico_bytes)?;
    fs::write(&rc_path, "1 ICON \"murup.ico\"\r\n")?;

    let host_arches: &[&str] = match env::consts::ARCH {
        "aarch64" => &["arm64", "x64", "x86"],
        "x86_64" => &["x64", "x86"],
        _ => &["x86"],
    };

    let rc_exe = find_rc_exe(host_arches).ok_or("Windows Kits rc.exe not found")?;
    let status = Command::new(rc_exe)
        .current_dir(&out_dir)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(&rc_path)
        .status()?;

    if !status.success() {
        return Err(format!("rc.exe failed with status {status}").into());
    }

    println!("cargo:rustc-link-arg={}", res_path.display());
    Ok(())
}

fn find_rc_exe(host_arches: &[&str]) -> Option<PathBuf> {
    if let Some(ver_bin) = env::var_os("WindowsSdkVerBinPath").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(ver_bin);
        for &arch in host_arches {
            let candidate = base.join(arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        if is_host_arch_path(&base, host_arches) {
            let direct = base.join("rc.exe");
            if direct.is_file() {
                return Some(direct);
            }
        }
    }

    if let Some(sdk_dir) = env::var_os("WindowsSdkDir").filter(|v| !v.is_empty()) {
        let kits_bin = PathBuf::from(sdk_dir).join("bin");
        if let Some(rc) = find_rc_in_kits_bin(&kits_bin, host_arches) {
            return Some(rc);
        }
    }

    let pf86 = env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let kits_bin = pf86.join("Windows Kits").join("10").join("bin");
    if let Some(rc) = find_rc_in_kits_bin(&kits_bin, host_arches) {
        return Some(rc);
    }

    which_rc("rc.exe", host_arches)
}

fn find_rc_in_kits_bin(kits_bin: &Path, host_arches: &[&str]) -> Option<PathBuf> {
    let entries = fs::read_dir(kits_bin).ok()?;
    let mut versions: Vec<((u32, u32, u32, u32), PathBuf)> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_dir())
        .filter_map(|p| {
            let ver = p.file_name().and_then(|n| n.to_str()).and_then(parse_sdk_version)?;
            Some((ver, p))
        })
        .collect();
    versions.sort_by_key(|entry| std::cmp::Reverse(entry.0));

    for (_, ver_dir) in versions {
        for &arch in host_arches {
            let candidate = ver_dir.join(arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    for &arch in host_arches {
        let candidate = kits_bin.join(arch).join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn parse_sdk_version(name: &str) -> Option<(u32, u32, u32, u32)> {
    let mut parts = name.split('.');
    let a = parts.next()?.parse().ok()?;
    let b = parts.next()?.parse().ok()?;
    let c = parts.next()?.parse().ok()?;
    let d = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((a, b, c, d))
}

fn is_host_arch_path(dir: &Path, host_arches: &[&str]) -> bool {
    dir.file_name()
        .and_then(|n| n.to_str())
        .map(|n| {
            !["arm64", "x64", "x86"]
                .iter()
                .any(|a| a.eq_ignore_ascii_case(n))
                || host_arches.iter().any(|h| h.eq_ignore_ascii_case(n))
        })
        .unwrap_or(true)
}

fn which_rc(name: &str, host_arches: &[&str]) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    env::split_paths(&path_var)
        .filter(|dir| is_host_arch_path(dir, host_arches))
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
}

fn build_multi_size_ico(sizes: &[usize]) -> Vec<u8> {
    let count = sizes.len() as u16;
    let header_len = 6 + sizes.len() * 16;
    let mut images: Vec<Vec<u8>> = Vec::with_capacity(sizes.len());
    for &size in sizes {
        images.push(encode_bmp_icon_image(size));
    }

    let mut out = Vec::with_capacity(header_len + images.iter().map(Vec::len).sum::<usize>());
    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = header_len as u32;
    for (&size, img) in sizes.iter().zip(images.iter()) {
        let dim = if size >= 256 { 0u8 } else { size as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0); // bColorCount
        out.push(0); // bReserved
        out.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        out.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }

    for img in images {
        out.extend_from_slice(&img);
    }
    out
}

fn encode_bmp_icon_image(size: usize) -> Vec<u8> {
    let xor_bytes = size * size * 4;
    let and_row_bytes = size.div_ceil(32) * 4;
    let and_bytes = and_row_bytes * size;
    let mut buf = Vec::with_capacity(40 + xor_bytes + and_bytes);

    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes());
    buf.extend_from_slice(&(size as i32).to_le_bytes());
    buf.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&32u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    buf.extend_from_slice(&(xor_bytes as u32).to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());

    // Bottom-up BGRA XOR mask using Murup's shared solid curved flame icon
    let rgba = icon::render_badge_rgba(size);
    for y in (0..size).rev() {
        let row_start = y * size * 4;
        for x in 0..size {
            let idx = row_start + x * 4;
            buf.push(rgba[idx + 2]);
            buf.push(rgba[idx + 1]);
            buf.push(rgba[idx]);
            buf.push(rgba[idx + 3]);
        }
    }

    // AND mask (zeroed; 32-bit alpha channel controls transparency)
    buf.resize(buf.len() + and_bytes, 0);
    buf
}
