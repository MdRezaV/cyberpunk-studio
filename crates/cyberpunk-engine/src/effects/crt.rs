//! CRT curvature, phosphor aperture/shadow mask, and rounded tube corners.

use image::RgbImage;
use rayon::prelude::*;

/// Phosphor subpixel mask geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrtMask {
    None,
    Grille,
    Shadow,
    Slot,
}

impl CrtMask {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "grille" | "aperture" => Self::Grille,
            "shadow" | "triad" => Self::Shadow,
            "slot" => Self::Slot,
            _ => Self::None,
        }
    }
}

/// Configuration for the CRT effect.
#[derive(Clone, Debug)]
pub struct CrtConfig {
    /// Barrel distortion strength (0.0 - 1.0).
    pub curvature: f32,
    /// Phosphor mask pattern.
    pub mask: CrtMask,
    /// Phosphor mask darkness strength (0.0 - 1.0).
    pub mask_strength: f32,
    /// Rounded bezel corner radius (0.0 - 0.5 normalized).
    pub corner_radius: f32,
    /// Brightness compensation (0.5 - 1.8).
    pub brightness: f32,
}

impl Default for CrtConfig {
    fn default() -> Self {
        Self {
            curvature: 0.25,
            mask: CrtMask::Grille,
            mask_strength: 0.35,
            corner_radius: 0.06,
            brightness: 1.15,
        }
    }
}

#[inline]
fn sample_bilinear(src: &[u8], w: usize, h: usize, u: f32, v: f32) -> [f32; 3] {
    let x = u * (w as f32 - 1.0);
    let y = v * (h as f32 - 1.0);
    let x0 = x.floor().clamp(0.0, (w - 1) as f32) as usize;
    let y0 = y.floor().clamp(0.0, (h - 1) as f32) as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let idx = |px: usize, py: usize| (py * w + px) * 3;
    let p00 = idx(x0, y0);
    let p10 = idx(x1, y0);
    let p01 = idx(x0, y1);
    let p11 = idx(x1, y1);

    let mut out = [0f32; 3];
    for c in 0..3 {
        let top = src[p00 + c] as f32 * (1.0 - fx) + src[p10 + c] as f32 * fx;
        let bot = src[p01 + c] as f32 * (1.0 - fx) + src[p11 + c] as f32 * fx;
        out[c] = top * (1.0 - fy) + bot * fy;
    }
    out
}

#[inline]
fn mask_gain(x: usize, y: usize, mask: CrtMask, strength: f32) -> [f32; 3] {
    if strength <= 0.0 || mask == CrtMask::None {
        return [1.0, 1.0, 1.0];
    }
    let dim = 1.0 - strength.clamp(0.0, 1.0);
    match mask {
        CrtMask::None => [1.0, 1.0, 1.0],
        CrtMask::Grille => match x % 3 {
            0 => [1.0, dim, dim],
            1 => [dim, 1.0, dim],
            _ => [dim, dim, 1.0],
        },
        CrtMask::Shadow => {
            let shifted = (x + if (y / 2) % 2 == 1 { 1 } else { 0 }) % 3;
            let row_dim = if y % 2 == 1 { 1.0 - strength * 0.25 } else { 1.0 };
            let g = match shifted {
                0 => [1.0, dim, dim],
                1 => [dim, 1.0, dim],
                _ => [dim, dim, 1.0],
            };
            [g[0] * row_dim, g[1] * row_dim, g[2] * row_dim]
        }
        CrtMask::Slot => {
            let col = x % 3;
            let stagger = if (x / 3) % 2 == 1 { 2 } else { 0 };
            let gap = if (y + stagger) % 4 == 0 {
                1.0 - strength * 0.65
            } else {
                1.0
            };
            let g = match col {
                0 => [1.0, dim, dim],
                1 => [dim, 1.0, dim],
                _ => [dim, dim, 1.0],
            };
            [g[0] * gap, g[1] * gap, g[2] * gap]
        }
    }
}

/// Apply CRT barrel distortion, phosphor mask, and bezel corner falloff.
pub fn crt(image: &RgbImage, config: &CrtConfig) -> RgbImage {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let w = width as usize;
    let h = height as usize;
    let src = image.as_raw();
    let mut out = RgbImage::new(width, height);
    let curvature = config.curvature.clamp(0.0, 1.0) * 0.55;
    let mask_strength = config.mask_strength.clamp(0.0, 1.0);
    let radius = config.corner_radius.clamp(0.0, 0.45);
    let brightness = config.brightness.clamp(0.3, 2.0);
    let aspect = w as f32 / h as f32;

    out.as_mut()
        .par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let ny = ((y as f32 + 0.5) / h as f32) * 2.0 - 1.0;
            for x in 0..w {
                let nx = ((x as f32 + 0.5) / w as f32) * 2.0 - 1.0;
                // Barrel warp in normalized [-1, 1] space
                let r2 = nx * nx + ny * ny;
                let warp = 1.0 + curvature * r2;
                let wx = nx * warp;
                let wy = ny * warp;

                let u = wx * 0.5 + 0.5;
                let v = wy * 0.5 + 0.5;

                if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                    row[x * 3] = 0;
                    row[x * 3 + 1] = 0;
                    row[x * 3 + 2] = 0;
                    continue;
                }

                // Rounded bezel corner mask in warped coordinates
                let edge_alpha = if radius > 0.001 {
                    let bx = (1.0 - radius / aspect.max(1.0)).max(0.01);
                    let by = (1.0 - radius).max(0.01);
                    let dx = (wx.abs() - bx).max(0.0) * aspect.max(1.0);
                    let dy = (wy.abs() - by).max(0.0);
                    let d = (dx * dx + dy * dy).sqrt();
                    let fade = 0.015;
                    if d <= radius - fade {
                        1.0
                    } else if d >= radius {
                        0.0
                    } else {
                        1.0 - (d - (radius - fade)) / fade
                    }
                } else {
                    1.0
                };

                if edge_alpha <= 0.0 {
                    row[x * 3] = 0;
                    row[x * 3 + 1] = 0;
                    row[x * 3 + 2] = 0;
                    continue;
                }

                let rgb = sample_bilinear(src, w, h, u, v);
                let gain = mask_gain(x, y, config.mask, mask_strength);
                for c in 0..3 {
                    let value = rgb[c] * gain[c] * brightness * edge_alpha;
                    row[x * 3 + c] = value.round().clamp(0.0, 255.0) as u8;
                }
            }
        });

    out
}
