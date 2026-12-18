//! Macroblock shift and chroma subsampling bleed (JPEG datamosh style).

use image::RgbImage;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Configuration for the datamosh effect.
#[derive(Clone, Debug)]
pub struct DatamoshConfig {
    /// Square macroblock size in pixels (4 - 64).
    pub block_size: u32,
    /// Maximum displacement in pixels (0 - 128).
    pub shift_amount: u32,
    /// Probability that a block is shifted/corrupted (0.0 - 1.0).
    pub shift_prob: f32,
    /// Chroma subsampling / bleed intensity (0.0 - 1.0).
    pub chroma_bleed: f32,
    /// Deterministic seed offset.
    pub seed: u32,
}

impl Default for DatamoshConfig {
    fn default() -> Self {
        Self {
            block_size: 16,
            shift_amount: 24,
            shift_prob: 0.25,
            chroma_bleed: 0.5,
            seed: 1,
        }
    }
}

/// Apply macroblock displacement and horizontal chroma bleed.
pub fn datamosh(image: &RgbImage, config: &DatamoshConfig, seed: u64) -> RgbImage {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let w = width as usize;
    let h = height as usize;
    let block = config.block_size.clamp(4, 64) as usize;
    let max_shift = config.shift_amount.clamp(0, 128) as i32;
    let prob = config.shift_prob.clamp(0.0, 1.0);
    let bleed = config.chroma_bleed.clamp(0.0, 1.0);

    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ (config.seed as u64).wrapping_mul(0x9E37_79B9));
    let src = image.as_raw();
    let mut out = src.clone();

    if max_shift > 0 && prob > 0.0 {
        let cols = (w + block - 1) / block;
        let rows = (h + block - 1) / block;
        for by in 0..rows {
            for bx in 0..cols {
                if rng.gen::<f32>() > prob {
                    continue;
                }
                let dx = rng.gen_range(-max_shift..=max_shift);
                let dy = if rng.gen::<f32>() < 0.35 {
                    rng.gen_range(-(max_shift / 2)..=(max_shift / 2))
                } else {
                    0
                };
                let smear = rng.gen::<f32>() < 0.22;
                let y0 = by * block;
                let y1 = (y0 + block).min(h);
                let x0 = bx * block;
                let x1 = (x0 + block).min(w);

                for y in y0..y1 {
                    let sy = (y as i32 + dy).rem_euclid(h as i32) as usize;
                    for x in x0..x1 {
                        let sx = if smear {
                            (x0 as i32 + dx).rem_euclid(w as i32) as usize
                        } else {
                            (x as i32 + dx).rem_euclid(w as i32) as usize
                        };
                        let di = (y * w + x) * 3;
                        let si = (sy * w + sx) * 3;
                        out[di] = src[si];
                        out[di + 1] = src[si + 1];
                        out[di + 2] = src[si + 2];
                    }
                }
            }
        }
    }

    if bleed > 0.0 {
        let span = ((block as f32 * 0.5).round() as usize).clamp(2, 16);
        let copy = out.clone();
        for y in 0..h {
            for x in (0..w).step_by(span) {
                let x_end = (x + span).min(w);
                let mut sum_cb = 0f32;
                let mut sum_cr = 0f32;
                let count = (x_end - x) as f32;
                for px in x..x_end {
                    let i = (y * w + px) * 3;
                    let r = copy[i] as f32;
                    let g = copy[i + 1] as f32;
                    let b = copy[i + 2] as f32;
                    sum_cb += -0.168_736 * r - 0.331_264 * g + 0.5 * b;
                    sum_cr += 0.5 * r - 0.418_688 * g - 0.081_312 * b;
                }
                let avg_cb = sum_cb / count;
                let avg_cr = sum_cr / count;
                for px in x..x_end {
                    let i = (y * w + px) * 3;
                    let r = copy[i] as f32;
                    let g = copy[i + 1] as f32;
                    let b = copy[i + 2] as f32;
                    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
                    let br = lum + 1.402 * avg_cr;
                    let bg = lum - 0.344_136 * avg_cb - 0.714_136 * avg_cr;
                    let bb = lum + 1.772 * avg_cb;
                    out[i] = (r * (1.0 - bleed) + br * bleed).round().clamp(0.0, 255.0) as u8;
                    out[i + 1] = (g * (1.0 - bleed) + bg * bleed).round().clamp(0.0, 255.0) as u8;
                    out[i + 2] = (b * (1.0 - bleed) + bb * bleed).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    RgbImage::from_raw(width, height, out).expect("valid datamosh output buffer")
}
