//! Colour grading effects: saturation, posterization and the gradient map.

use super::{luma_plane, Rgb};
use image::RgbImage;
use rayon::prelude::*;

/// Basic tone adjustment parameters.
#[derive(Clone, Debug)]
pub struct ToneConfig {
    /// Exposure shift in stops (-2.0 - 2.0).
    pub exposure: f32,
    /// Contrast factor (0.2 - 2.5).
    pub contrast: f32,
    /// Gamma exponent (0.3 - 2.5).
    pub gamma: f32,
    /// Warm/cool temperature shift (-1.0 - 1.0).
    pub temperature: f32,
    /// Green/magenta tint shift (-1.0 - 1.0).
    pub tint: f32,
}

impl Default for ToneConfig {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            contrast: 1.0,
            gamma: 1.0,
            temperature: 0.0,
            tint: 0.0,
        }
    }
}

/// Apply exposure, contrast, gamma, temperature, and tint adjustments.
pub fn tone(image: &RgbImage, config: &ToneConfig) -> RgbImage {
    let exposure_gain = 2.0f32.powf(config.exposure.clamp(-2.0, 2.0));
    let contrast = config.contrast.clamp(0.2, 2.5);
    let inv_gamma = 1.0 / config.gamma.clamp(0.3, 2.5);
    let temp = config.temperature.clamp(-1.0, 1.0);
    let tint = config.tint.clamp(-1.0, 1.0);

    let r_wb = 1.0 + temp * 0.25 + tint * 0.12;
    let g_wb = 1.0 - tint * 0.18;
    let b_wb = 1.0 - temp * 0.25 + tint * 0.12;

    let mut out = RgbImage::new(image.width(), image.height());
    let source = image.as_raw();
    let target = out.as_mut();
    target
        .par_chunks_mut(3)
        .zip(source.par_chunks(3))
        .for_each(|(out, pixel)| {
            let gains = [r_wb, g_wb, b_wb];
            for c in 0..3 {
                let mut v = (pixel[c] as f32 / 255.0) * exposure_gain * gains[c];
                v = ((v - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
                if (inv_gamma - 1.0).abs() > 1e-4 {
                    v = v.powf(inv_gamma);
                }
                out[c] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        });
    out
}

/// Adjust the colour saturation by `factor` (1.0 keeps the image).
pub fn saturation(image: &RgbImage, factor: f32) -> RgbImage {
    let factor = factor.clamp(0.0, 5.0);
    if (factor - 1.0).abs() < f32::EPSILON {
        return image.clone();
    }
    let mut out = RgbImage::new(image.width(), image.height());
    let source = image.as_raw();
    let target = out.as_mut();
    target
        .par_chunks_mut(3)
        .zip(source.par_chunks(3))
        .for_each(|(out, pixel)| {
            let gray = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            for channel in 0..3 {
                let value = gray + factor * (pixel[channel] as f32 - gray);
                out[channel] = value.round().clamp(0.0, 255.0) as u8;
            }
        });
    out
}

/// Reduce the colour depth per channel to `bits` (1 - 8).
///
/// Only the `bits` most significant bits of every channel survive, so an
/// 8 bit image collapses to a handful of levels.
pub fn posterize(image: &RgbImage, bits: u8) -> RgbImage {
    let bits = bits.clamp(1, 8);
    let mask: u8 = if bits >= 8 {
        0xFF
    } else {
        (0xFFu16 << (8 - bits)) as u8
    };
    let mut out = RgbImage::new(image.width(), image.height());
    let source = image.as_raw();
    let target = out.as_mut();
    target
        .par_chunks_mut(3)
        .zip(source.par_chunks(3))
        .for_each(|(out, pixel)| {
            for channel in 0..3 {
                out[channel] = pixel[channel] & mask;
            }
        });
    out
}

/// Remap the luminance of the image onto a custom colour ramp.
pub fn gradient_map(image: &RgbImage, stops: &[Rgb]) -> RgbImage {
    if stops.len() < 2 {
        return image.clone();
    }
    let mut lut = vec![[0u8; 3]; 256];
    let segments = stops.len() - 1;
    for (index, slot) in lut.iter_mut().enumerate() {
        let position = index as f32 / 255.0;
        let segment = ((position * segments as f32) as usize).min(segments - 1);
        let t = (position - segment as f32 / segments as f32) * segments as f32;
        let start = stops[segment];
        let end = stops[segment + 1];
        for channel in 0..3 {
            let value = start[channel] as f32 + (end[channel] as f32 - start[channel] as f32) * t;
            slot[channel] = value.round().clamp(0.0, 255.0) as u8;
        }
    }

    let mut out = RgbImage::new(image.width(), image.height());
    let luma = luma_plane(image);
    let target = out.as_mut();
    target
        .par_chunks_mut(3)
        .zip(luma.par_iter())
        .for_each(|(out, luma)| {
            let entry = &lut[luma.round().clamp(0.0, 255.0) as usize];
            out.copy_from_slice(entry);
        });
    out
}
