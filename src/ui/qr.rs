use qrcode::render::svg;
use qrcode::QrCode;

use crate::error::{MurupError, Result};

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

/// Renders a crisp vector SVG QR code into a Slint `Image`.
pub fn render_wifi_qr_svg(payload: &str) -> Result<slint::Image> {
    let code = QrCode::new(payload.as_bytes())
        .map_err(|e| MurupError::Ui(format!("QR encode error: {e}")))?;

    let svg_xml = code
        .render::<svg::Color>()
        .min_dimensions(140, 140)
        .quiet_zone(true)
        .dark_color(svg::Color("#111318"))
        .light_color(svg::Color("#FFFFFF"))
        .build();

    slint::Image::load_from_svg_data(svg_xml.as_bytes())
        .map_err(|e| MurupError::Ui(format!("QR SVG load error: {e}")))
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
    fn render_wifi_qr_svg_produces_valid_image() {
        let payload = build_wifi_payload("MurupHotspot", "Murup1234!");
        let img = render_wifi_qr_svg(&payload);
        assert!(img.is_ok());
        if let Ok(loaded) = img {
            assert!(loaded.size().width >= 140);
            assert!(loaded.size().height >= 140);
        }
    }
}
