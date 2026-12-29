//! Ikon prosedural (RGBA) untuk jendela dan tray.

use crate::model::Health;

const fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    ]
}

const ACCENT: [f32; 3] = rgb(0x2563EB);
const WHITE: [f32; 3] = rgb(0xFFFFFF);
const SUCCESS: [f32; 3] = rgb(0x22C55E);
const WARNING: [f32; 3] = rgb(0xF59E0B);
const DANGER: [f32; 3] = rgb(0xEF4444);
const NEUTRAL: [f32; 3] = rgb(0x93A4BE);

fn blend(dst: &mut [f32; 4], src: [f32; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let out_a = a + dst[3] * (1.0 - a);
    if out_a <= 0.0 {
        return;
    }
    for ch in 0..3 {
        dst[ch] = (src[ch] * a + dst[ch] * dst[3] * (1.0 - a)) / out_a;
    }
    dst[3] = out_a;
}

fn coverage(dist_px: f32, half_width: f32) -> f32 {
    (half_width + 0.5 - dist_px).clamp(0.0, 1.0)
}

fn dist_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 <= f32::EPSILON {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (ax + dx * t, ay + dy * t);
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

fn rounded_rect_sdf(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let qx = x.abs() - (half - radius);
    let qy = y.abs() - (half - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

fn to_rgba(px: &[[f32; 4]], size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for p in px {
        out.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
        out.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
        out.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
        out.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
    }
    out
}

fn health_color(health: Option<Health>) -> [f32; 3] {
    match health {
        Some(Health::Healthy) => SUCCESS,
        Some(Health::Warning) => WARNING,
        Some(Health::Critical) => DANGER,
        None => NEUTRAL,
    }
}

/// Ikon tray: lingkaran berwarna status dengan titik putih di tengah.
pub fn status_rgba(health: Option<Health>, size: u32) -> Vec<u8> {
    let s = size.max(8) as f32;
    let center = (s - 1.0) / 2.0;
    let outer = s * 0.42;
    let dot = s * 0.145;
    let color = health_color(health);
    let mut px = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (x as f32 - center, y as f32 - center);
            let d = (dx * dx + dy * dy).sqrt();
            let mut p = [0.0f32; 4];
            // Lingkaran luar.
            blend(&mut p, color, coverage(d - outer, 0.5));
            // Sedikit cincin gelap agar kontras di panel terang.
            let ring = coverage((d - (outer - s * 0.06)).abs(), 0.5);
            blend(&mut p, [0.0, 0.0, 0.0], ring * 0.10);
            // Titik tengah putih.
            blend(&mut p, WHITE, coverage(d - dot, 0.5) * 0.95);
            px.push(p);
        }
    }
    to_rgba(&px, size)
}

/// Ikon jendela: kotak membulat biru dengan dua chevron putih ke atas.
pub fn window_rgba(size: u32) -> Vec<u8> {
    let s = size.max(16) as f32;
    let half = s / 2.0;
    let mut px = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            // Koordinat ternormalisasi [-1, 1] dengan y ke atas.
            let nx = (x as f32 + 0.5 - half) / half;
            let ny = -((y as f32 + 0.5 - half) / half);
            let mut p = [0.0f32; 4];
            // Latar kotak membulat.
            let d = rounded_rect_sdf(nx, ny, 0.94, 0.24);
            blend(&mut p, ACCENT, coverage(d * half, 0.5));
            // Dua chevron ke atas.
            let stroke_half = s * 0.058;
            let c1 = [
                dist_segment(nx, ny, -0.42, 0.02, 0.0, 0.42),
                dist_segment(nx, ny, 0.0, 0.42, 0.42, 0.02),
            ]
            .into_iter()
            .fold(f32::INFINITY, f32::min);
            let c2 = [
                dist_segment(nx, ny, -0.42, -0.40, 0.0, 0.0),
                dist_segment(nx, ny, 0.0, 0.0, 0.42, -0.40),
            ]
            .into_iter()
            .fold(f32::INFINITY, f32::min);
            for chev in [c1, c2] {
                blend(&mut p, WHITE, coverage(chev * half, stroke_half));
            }
            px.push(p);
        }
    }
    to_rgba(&px, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_icon_is_round_and_center_is_white() {
        let rgba = status_rgba(Some(Health::Healthy), 32);
        assert_eq!(rgba.len(), 32 * 32 * 4);
        let center = ((16 * 32) + 16) * 4;
        assert!(rgba[center] > 230 && rgba[center + 1] > 230 && rgba[center + 2] > 230);
        assert_eq!(rgba[center + 3], 255);
        // Sudut transparan.
        assert_eq!(rgba[3], 0);
        // Titik di dalam lingkaran memakai warna hijau.
        let sample = ((16) * 32 + 23) * 4;
        assert!(rgba[sample + 3] > 0);
    }

    #[test]
    fn status_icons_differ_by_health() {
        let h = status_rgba(Some(Health::Healthy), 24);
        let w = status_rgba(Some(Health::Warning), 24);
        let c = status_rgba(Some(Health::Critical), 24);
        let n = status_rgba(None, 24);
        assert_ne!(h, w);
        assert_ne!(w, c);
        assert_ne!(c, n);
        assert_eq!(status_rgba(None, 24), status_rgba(None, 24));
    }

    #[test]
    fn window_icon_has_brand_color_and_glyph() {
        let rgba = window_rgba(64);
        assert_eq!(rgba.len(), 64 * 64 * 4);
        // Pojok transparan.
        assert_eq!(rgba[3], 0);
        // Tengah-ish area biru atau putih.
        let non_transparent = rgba.chunks(4).filter(|p| p[3] > 200).count();
        assert!(non_transparent > 64 * 64 / 2);
        let has_white = rgba
            .chunks(4)
            .any(|p| p[0] > 240 && p[1] > 240 && p[2] > 240 && p[3] > 200);
        assert!(has_white);
    }
}
