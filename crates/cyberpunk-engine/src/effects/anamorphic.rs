//! Horizontal anamorphic lens flare / streak effect.

use super::{luma, screen, Rgb};
use image::RgbImage;
use rayon::prelude::*;

/// Configuration for anamorphic highlight streaks.
#[derive(Clone, Debug)]
pub struct AnamorphicConfig {
    /// Highlight threshold (0 - 255).
    pub threshold: u8,
    /// Horizontal streak radius in pixels.
    pub length: u32,
    /// Streak intensity (0.0 - 1.0).
    pub intensity: f32,
    /// Tint color for the flare streak.
    pub tint: Rgb,
}

impl Default for AnamorphicConfig {
    fn default() -> Self {
        Self {
            threshold: 205,
            length: 48,
            intensity: 0.75,
            tint: [0x38, 0xE8, 0xFF],
        }
    }
}

/// Add horizontal anamorphic streaks from bright pixels, screen-blended onto `image`.
pub fn anamorphic(image: &RgbImage, config: &AnamorphicConfig) -> RgbImage {
    let intensity = config.intensity.clamp(0.0, 1.0);
    let length = config.length.clamp(1, 256) as usize;
    if intensity <= 0.0 || image.width() == 0 || image.height() == 0 {
        return image.clone();
    }

    let (width, height) = image.dimensions();
    let w = width as usize;
    let src = image.as_raw();
    let threshold = config.threshold as f32;
    let inv_range = (255.0 - threshold).max(1.0);
    let tint_r = config.tint[0] as f32 / 255.0;
    let tint_g = config.tint[1] as f32 / 255.0;
    let tint_b = config.tint[2] as f32 / 255.0;

    // Exponential decay per pixel step so the streak reaches ~2% at `length`.
    let decay = (-3.9 / length as f32).exp();

    let mut out = RgbImage::new(width, height);
    out.as_mut()
        .par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let src_row = &src[y * w * 3..(y + 1) * w * 3];
            let mut streak = vec![0f32; w];

            // Forward pass (left -> right)
            let mut acc = 0f32;
            for x in 0..w {
                let p = x * 3;
                let lum = luma([src_row[p], src_row[p + 1], src_row[p + 2]]);
                let bright = ((lum - threshold) / inv_range).clamp(0.0, 1.0);
                acc = (acc * decay).max(bright);
                streak[x] = streak[x].max(acc);
            }

            // Backward pass (right -> left)
            let mut acc = 0f32;
            for x in (0..w).rev() {
                let p = x * 3;
                let lum = luma([src_row[p], src_row[p + 1], src_row[p + 2]]);
                let bright = ((lum - threshold) / inv_range).clamp(0.0, 1.0);
                acc = (acc * decay).max(bright);
                streak[x] = streak[x].max(acc);
            }

            for x in 0..w {
                let s = streak[x] * intensity * 255.0;
                let p = x * 3;
                let fr = (s * tint_r).round().clamp(0.0, 255.0) as u8;
                let fg = (s * tint_g).round().clamp(0.0, 255.0) as u8;
                let fb = (s * tint_b).round().clamp(0.0, 255.0) as u8;
                row[p] = screen(src_row[p], fr);
                row[p + 1] = screen(src_row[p + 1], fg);
                row[p + 2] = screen(src_row[p + 2], fb);
            }
        });

    out
}
