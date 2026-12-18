//! Blueprint / wireframe contour edge-detection effect.

use super::{luma_plane, Rgb};
use image::RgbImage;
use rayon::prelude::*;

/// Configuration for the blueprint contour effect.
#[derive(Clone, Debug)]
pub struct BlueprintConfig {
    /// Edge magnitude threshold (0 - 255).
    pub threshold: u8,
    /// Line thickness in pixels (1 - 4).
    pub thickness: u32,
    /// Contour line color.
    pub line_color: Rgb,
    /// Background color when not overlaying.
    pub bg_color: Rgb,
    /// Overlay edges onto the original image instead of replacing the background.
    pub overlay: bool,
}

impl Default for BlueprintConfig {
    fn default() -> Self {
        Self {
            threshold: 48,
            thickness: 1,
            line_color: [0x66, 0xE6, 0xFF],
            bg_color: [0x0A, 0x1E, 0x3D],
            overlay: false,
        }
    }
}

/// Render Sobel contours in a technical blueprint or wireframe overlay style.
pub fn blueprint(image: &RgbImage, config: &BlueprintConfig) -> RgbImage {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let w = width as usize;
    let h = height as usize;
    let luma = luma_plane(image);
    let threshold = config.threshold as f32;
    let thickness = config.thickness.clamp(1, 4) as isize;

    // Sobel magnitude normalized to [0, 1].
    let mut edges = vec![0f32; w * h];
    edges
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row)| {
            let ym1 = y.saturating_sub(1);
            let yp1 = (y + 1).min(h - 1);
            for x in 0..w {
                let xm1 = x.saturating_sub(1);
                let xp1 = (x + 1).min(w - 1);
                let gx = -luma[ym1 * w + xm1] + luma[ym1 * w + xp1]
                    - 2.0 * luma[y * w + xm1]
                    + 2.0 * luma[y * w + xp1]
                    - luma[yp1 * w + xm1]
                    + luma[yp1 * w + xp1];
                let gy = -luma[ym1 * w + xm1] - 2.0 * luma[ym1 * w + x] - luma[ym1 * w + xp1]
                    + luma[yp1 * w + xm1]
                    + 2.0 * luma[yp1 * w + x]
                    + luma[yp1 * w + xp1];
                let mag = (gx * gx + gy * gy).sqrt();
                row[x] = if mag >= threshold {
                    ((mag - threshold) / (255.0 - threshold).max(1.0) * 1.4).clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
        });

    let dilated = if thickness > 1 {
        let mut out_edges = vec![0f32; w * h];
        let r = thickness - 1;
        out_edges
            .par_chunks_mut(w)
            .enumerate()
            .for_each(|(y, row)| {
                for x in 0..w {
                    let mut best = 0f32;
                    for dy in -r..=r {
                        let ny = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                        for dx in -r..=r {
                            let nx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                            best = best.max(edges[ny * w + nx]);
                        }
                    }
                    row[x] = best;
                }
            });
        out_edges
    } else {
        edges
    };

    let src = image.as_raw();
    let mut out = RgbImage::new(width, height);
    out.as_mut()
        .par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let src_row = &src[y * w * 3..(y + 1) * w * 3];
            for x in 0..w {
                let e = dilated[y * w + x];
                let base = if config.overlay {
                    [src_row[x * 3], src_row[x * 3 + 1], src_row[x * 3 + 2]]
                } else {
                    // Subtle blueprint grid in the background
                    let grid = if x % 32 == 0 || y % 32 == 0 {
                        14i16
                    } else if x % 8 == 0 || y % 8 == 0 {
                        5i16
                    } else {
                        0i16
                    };
                    [
                        (config.bg_color[0] as i16 + grid).clamp(0, 255) as u8,
                        (config.bg_color[1] as i16 + grid).clamp(0, 255) as u8,
                        (config.bg_color[2] as i16 + grid + grid / 2).clamp(0, 255) as u8,
                    ]
                };
                for c in 0..3 {
                    let v = base[c] as f32 * (1.0 - e) + config.line_color[c] as f32 * e;
                    row[x * 3 + c] = v.round().clamp(0.0, 255.0) as u8;
                }
            }
        });

    out
}
