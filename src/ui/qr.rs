use qrcode::{Color, QrCode};
use slint::{Rgb8Pixel, SharedPixelBuffer};

use crate::error::{MurupError, Result};

const QUIET_ZONE_MODULES: usize = 2;
const TARGET_MIN_PX: usize = 140;
const DARK_PIXEL: Rgb8Pixel = Rgb8Pixel { r: 0x11, g: 0x13, b: 0x18 };
const LIGHT_PIXEL: Rgb8Pixel = Rgb8Pixel { r: 0xFF, g: 0xFF, b: 0xFF };

/// Escapes special characters in Wi-Fi QR payload fields (`\`, `;`, `,`, `"`, `:`).
fn escape_wifi_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\\' | ';' | ',' | '"' | ':') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Formats a standard `WIFI:` QR payload for WPA2/WPA3 or open networks.
pub fn build_wifi_payload(ssid: &str, password: &str) -> String {
    let safe_ssid = escape_wifi_field(ssid);
    if password.is_empty() {
        format!("WIFI:T:nopass;S:{safe_ssid};;")
    } else {
        let safe_pass = escape_wifi_field(password);
        format!("WIFI:T:WPA;S:{safe_ssid};P:{safe_pass};;")
    }
}

/// Rasterizes a crisp Wi-Fi QR code directly into a Slint `Image` pixel buffer.
pub fn render_wifi_qr_image(payload: &str) -> Result<slint::Image> {
    let code = QrCode::new(payload.as_bytes())
        .map_err(|e| MurupError::Ui(format!("QR encode error: {e}")))?;

    let modules = code.width();
    let total_modules = modules + QUIET_ZONE_MODULES * 2;
    let scale = TARGET_MIN_PX.div_ceil(total_modules).max(3);
    let img_size = total_modules * scale;

    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(img_size as u32, img_size as u32);
    let pixels = buffer.make_mut_slice();
    pixels.fill(LIGHT_PIXEL);

    let colors = code.to_colors();
    for (my, row) in colors.chunks_exact(modules).enumerate() {
        let py_start = (my + QUIET_ZONE_MODULES) * scale;
        for (mx, &cell) in row.iter().enumerate() {
            if cell != Color::Dark {
                continue;
            }
            let px_start = (mx + QUIET_ZONE_MODULES) * scale;
            for dy in 0..scale {
                let offset = (py_start + dy) * img_size + px_start;
                pixels[offset..offset + scale].fill(DARK_PIXEL);
            }
        }
    }

    Ok(slint::Image::from_rgb8(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wifi_payload_escapes_reserved_chars() {
        let payload = build_wifi_payload("My;Net:1", "p@ss\\word");
        assert_eq!(payload, r"WIFI:T:WPA;S:My\;Net\:1;P:p@ss\\word;;");
    }

    #[test]
    fn render_wifi_qr_image_produces_valid_image() {
        let payload = build_wifi_payload("MurupHotspot", "Murup1234!");
        let img = render_wifi_qr_image(&payload);
        assert!(img.is_ok());
        if let Ok(loaded) = img {
            let size = loaded.size();
            assert!(size.width >= 140);
            assert!(size.height >= 140);
            assert_eq!(size.width, size.height);
            if let Some(buf) = loaded.to_rgb8() {
                let slice = buf.as_slice();
                assert!(!slice.is_empty());
                assert!(slice.contains(&DARK_PIXEL));
                assert!(slice.contains(&LIGHT_PIXEL));
            }
        }
    }
}
