//! Colour grading effects: saturation, posterization and the gradient map.

use super::{luma_plane, Rgb};
use image::RgbImage;
use rayon::prelude::*;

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
