const BADGE_RGB: [u8; 3] = [0x1E, 0x16, 0x12];
const FLAME_RGB: [u8; 3] = [0xFF, 0x7A, 0x1A];
const CORNER_RATIO: f32 = 7.0 / 26.0;
const FLAME_VIEWBOX_SPAN: f32 = 21.33 / 0.70;
const FLAME_CENTER_X: f32 = 12.0;
const FLAME_CENTER_Y: f32 = (0.67 + 22.0) * 0.5;
const SUBPIXELS: usize = 4;
const BEZIER_STEPS: usize = 16;

type Pt = (f32, f32);

/// Renders the unified Murup rounded-square flame badge as straight RGBA (`size x size x 4`).
pub fn render_badge_rgba(size: usize) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }

    let poly = build_flame_polygon();
    let mut rgba = vec![0u8; size * size * 4];
    let size_f = size as f32;
    let half = size_f * 0.48;
    let radius = (half * 2.0) * CORNER_RATIO;
    let inner_extent = half - radius;
    let total_samples = (SUBPIXELS * SUBPIXELS) as f32;

    for y in 0..size {
        for x in 0..size {
            let mut r_sum = 0.0f32;
            let mut g_sum = 0.0f32;
            let mut b_sum = 0.0f32;
            let mut covered = 0usize;

            for sy in 0..SUBPIXELS {
                let py_px = y as f32 + (sy as f32 + 0.5) / SUBPIXELS as f32;
                let dy = py_px - size_f * 0.5;
                let vy = FLAME_CENTER_Y + (py_px / size_f - 0.5) * FLAME_VIEWBOX_SPAN;

                for sx in 0..SUBPIXELS {
                    let px_px = x as f32 + (sx as f32 + 0.5) / SUBPIXELS as f32;
                    let dx = px_px - size_f * 0.5;

                    let qx = dx.abs() - inner_extent;
                    let qy = dy.abs() - inner_extent;
                    let sdf = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
                    if sdf > 0.0 {
                        continue;
                    }

                    covered += 1;
                    let vx = FLAME_CENTER_X + (px_px / size_f - 0.5) * FLAME_VIEWBOX_SPAN;
                    let in_flame = (4.0..=20.0).contains(&vx)
                        && (0.67..=22.0).contains(&vy)
                        && point_in_polygon(vx, vy, &poly);

                    let [r, g, b] = if in_flame { FLAME_RGB } else { BADGE_RGB };
                    r_sum += r as f32;
                    g_sum += g as f32;
                    b_sum += b as f32;
                }
            }

            if covered > 0 {
                let idx = (y * size + x) * 4;
                let cov_f = covered as f32;
                rgba[idx] = (r_sum / cov_f).round() as u8;
                rgba[idx + 1] = (g_sum / cov_f).round() as u8;
                rgba[idx + 2] = (b_sum / cov_f).round() as u8;
                rgba[idx + 3] = ((cov_f / total_samples) * 255.0).round() as u8;
            }
        }
    }

    rgba
}

/// Samples the exact solid curved flame SVG path from `ui/app.slint` in 24x24 viewBox units.
fn build_flame_polygon() -> Vec<Pt> {
    let mut pts = Vec::with_capacity(BEZIER_STEPS * 7 + 2);
    // M13.5 0.67
    let p0 = (13.5, 0.67);
    pts.push(p0);
    // s0.74 2.65 0.74 4.8 (preceded by M => C1 == P0)
    let p1 = (14.24, 5.47);
    sample_cubic(p0, p0, (14.24, 3.32), p1, &mut pts);
    // c0 2.06-1.35 3.73-3.41 3.73
    let p2 = (10.83, 9.20);
    sample_cubic(p1, (14.24, 7.53), (12.89, 9.20), p2, &mut pts);
    // -2.07 0-3.63-1.67-3.63-3.73
    let p3 = (7.20, 5.47);
    sample_cubic(p2, (8.76, 9.20), (7.20, 7.53), p3, &mut pts);
    // l0.03-0.36
    let p4 = (7.23, 5.11);
    pts.push(p4);
    // C5.21 7.51 4 10.62 4 14
    let p5 = (4.0, 14.0);
    sample_cubic(p4, (5.21, 7.51), (4.0, 10.62), p5, &mut pts);
    // c0 4.42 3.58 8 8 8
    let p6 = (12.0, 22.0);
    sample_cubic(p5, (4.0, 18.42), (7.58, 22.0), p6, &mut pts);
    // s8-3.58 8-8 (reflected C1 from prev C2=(7.58,22.0) => (16.42,22.0))
    let p7 = (20.0, 14.0);
    sample_cubic(p6, (16.42, 22.0), (20.0, 18.42), p7, &mut pts);
    // C20 8.61 17.41 3.8 13.5 0.67z
    sample_cubic(p7, (20.0, 8.61), (17.41, 3.80), p0, &mut pts);
    pts
}

fn sample_cubic(p0: Pt, c1: Pt, c2: Pt, p3: Pt, out: &mut Vec<Pt>) {
    for step in 1..=BEZIER_STEPS {
        let t = step as f32 / BEZIER_STEPS as f32;
        let u = 1.0 - t;
        let u2 = u * u;
        let t2 = t * t;
        let x = u2 * u * p0.0 + 3.0 * u2 * t * c1.0 + 3.0 * u * t2 * c2.0 + t2 * t * p3.0;
        let y = u2 * u * p0.1 + 3.0 * u2 * t * c1.1 + 3.0 * u * t2 * c2.1 + t2 * t * p3.1;
        out.push((x, y));
    }
}

fn point_in_polygon(x: f32, y: f32, poly: &[Pt]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for (i, &(xi, yi)) in poly.iter().enumerate() {
        let (xj, yj) = poly[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_badge_rgba_dimensions_and_colors() {
        let rgba = render_badge_rgba(32);
        assert_eq!(rgba.len(), 32 * 32 * 4);
        let center = (16 * 32 + 16) * 4;
        assert_eq!(&rgba[center..center + 3], &FLAME_RGB);
        assert_eq!(rgba[center + 3], 255);
        assert_eq!(rgba[3], 0);
    }
}
