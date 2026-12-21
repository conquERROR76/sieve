use qrcode::render::svg;
use qrcode::QrCode;

/// Generates a crisp offline inline SVG QR code for Hotspot PAC/Proxy sharing.
pub fn render_qr_svg(content: &str) -> String {
    let Ok(code) = QrCode::new(content.as_bytes()) else {
        return String::new();
    };
    code.render::<svg::Color>()
        .min_dimensions(180, 180)
        .dark_color(svg::Color("#0B0E14"))
        .light_color(svg::Color("#F8FAFC"))
        .quiet_zone(true)
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_qr_svg_for_hotspot_pac() {
        let svg = render_qr_svg("http://192.168.137.1:8080/sieve.pac");
        assert!(svg.starts_with("<?xml") || svg.starts_with("<svg"));
        assert!(svg.contains("</svg>"));
    }
}
