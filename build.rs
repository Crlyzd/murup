use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() -> Result<(), Box<dyn Error>> {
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

    let ico_bytes = build_multi_size_ico(&[16, 32, 48]);
    fs::write(&ico_path, ico_bytes)?;
    fs::write(&rc_path, "1 ICON \"murup.ico\"\r\n")?;

    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };

    let rc_exe = find_rc_exe(arch).ok_or("Windows Kits rc.exe not found")?;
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

fn find_rc_exe(arch: &str) -> Option<PathBuf> {
    if let Some(ver_bin) = env::var_os("WindowsSdkVerBinPath").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(ver_bin);
        for candidate in [base.join(arch).join("rc.exe"), base.join("rc.exe")] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Some(sdk_dir) = env::var_os("WindowsSdkDir").filter(|v| !v.is_empty()) {
        let kits_bin = PathBuf::from(sdk_dir).join("bin");
        if let Some(rc) = find_rc_in_kits_bin(&kits_bin, arch) {
            return Some(rc);
        }
    }

    let pf86 = env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"));
    let kits_bin = pf86.join("Windows Kits").join("10").join("bin");
    if let Some(rc) = find_rc_in_kits_bin(&kits_bin, arch) {
        return Some(rc);
    }

    which_rc("rc.exe")
}

fn find_rc_in_kits_bin(kits_bin: &Path, arch: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(kits_bin).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions
        .into_iter()
        .rev()
        .map(|ver_dir| ver_dir.join(arch).join("rc.exe"))
        .find(|candidate| candidate.is_file())
}

fn which_rc(name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    env::split_paths(&path_var)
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

    // Bottom-up BGRA XOR mask using Murup's flame-badge icon algorithm
    for y in (0..size).rev() {
        for x in 0..size {
            let (r, g, b, a) = flame_badge_pixel(x, y, size);
            buf.push(b);
            buf.push(g);
            buf.push(r);
            buf.push(a);
        }
    }

    // AND mask (zeroed; 32-bit alpha channel controls transparency)
    buf.resize(buf.len() + and_bytes, 0);
    buf
}

fn flame_badge_pixel(x: usize, y: usize, size: usize) -> (u8, u8, u8, u8) {
    let nx = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let ny = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;

    let r_badge = (nx.abs().powf(3.2) + ny.abs().powf(3.2)).powf(1.0 / 3.2);
    if r_badge > 0.94 {
        return (0, 0, 0, 0);
    }

    let fy = ny + 0.08;
    let taper = ((0.65 - fy) / 1.3).clamp(0.12, 1.0);
    let flame_d = (nx / (0.48 * taper)).powi(2) + ((fy - 0.12) / 0.58).powi(2);
    let core_d = (nx / (0.24 * taper)).powi(2) + ((fy - 0.24) / 0.34).powi(2);

    if core_d < 0.75 {
        (255, 232, 145, 255)
    } else if flame_d < 0.95 {
        let t = ((0.55 - ny) * 0.6).clamp(0.0, 1.0);
        (255, (105.0 + 75.0 * t) as u8, (22.0 + 28.0 * t) as u8, 255)
    } else {
        let edge_alpha = ((0.94 - r_badge) * 14.0).clamp(0.0, 1.0);
        (30, 22, 18, (242.0 * edge_alpha) as u8)
    }
}
