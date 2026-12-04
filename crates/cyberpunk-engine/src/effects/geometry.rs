//! Geometry and tone effects: pixelation, chromatic aberration, scanlines
//! and the radial vignette.

use image::imageops::FilterType;
use image::RgbImage;
use rayon::prelude::*;

/// Pixelate the image by downscaling and upscaling with nearest neighbour.
pub fn pixelate(image: &RgbImage, block: u32) -> RgbImage {
    let block = block.max(1);
    if block <= 1 {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let scaled_width = (width / block).max(1);
    let scaled_height = (height / block).max(1);
    let small = image::imageops::resize(image, scaled_width, scaled_height, FilterType::Nearest);
    image::imageops::resize(&small, width, height, FilterType::Nearest)
}

/// Split the red and blue channels horizontally by `offset` pixels.
pub fn chromatic_aberration(image: &RgbImage, offset: i32) -> RgbImage {
    if offset == 0 {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let mut out = RgbImage::new(width, height);
    let source = image.as_raw();
    let target = out.as_mut();
    target
        .par_chunks_mut(width_usize * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let src = &source[y * width_usize * 3..(y + 1) * width_usize * 3];
            for x in 0..width_usize {
                let red = src[((x as i32 + offset) as usize).rem_euclid(width_usize) * 3];
                let green = src[x * 3 + 1];
                let blue = src[((x as i32 - offset) as usize).rem_euclid(width_usize) * 3 + 2];
                row[x * 3] = red;
                row[x * 3 + 1] = green;
                row[x * 3 + 2] = blue;
            }
        });
    out
}

/// Darken every second image row (CRT scanlines).
pub fn scanlines(image: &RgbImage, intensity: f32) -> RgbImage {
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.0 {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let mut out = RgbImage::new(width, height);
    let source = image.as_raw();
    let target = out.as_mut();
    let keep = 1.0 - intensity;
    target
        .par_chunks_mut(width_usize * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let src = &source[y * width_usize * 3..(y + 1) * width_usize * 3];
            if y % 2 == 0 {
                row.copy_from_slice(src);
            } else {
                for (index, value) in src.iter().enumerate() {
                    row[index] = (*value as f32 * keep).round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    out
}

/// Darken the corners of the image towards the centre.
pub fn vignette(image: &RgbImage, strength: f32) -> RgbImage {
    let strength = strength.clamp(0.0, 1.0);
    if strength <= 0.0 {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let cx = width as f32 / 2.0;
    let cy = height as f32 / 2.0;
    let max_distance = (cx * cx + cy * cy).sqrt();
    let mut out = RgbImage::new(width, height);
    let source = image.as_raw();
    let target = out.as_mut();
    let width_usize = width as usize;
    target
        .par_chunks_mut(width_usize * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let src = &source[y * width_usize * 3..(y + 1) * width_usize * 3];
            let dy = y as f32 + 0.5 - cy;
            for x in 0..width_usize {
                let dx = x as f32 + 0.5 - cx;
                let distance = (dx * dx + dy * dy).sqrt() / max_distance;
                let factor = (1.0 - distance * strength).clamp(0.0, 1.0);
                for channel in 0..3 {
                    row[x * 3 + channel] =
                        (src[x * 3 + channel] as f32 * factor).round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    out
}

/// Shift the red channel of the image to the right (used by the VHS bleed).
pub fn bleed_channel(image: &mut RgbImage, channel: usize, amount: u32) {
    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let mut source = image.as_raw().clone();
    for y in 0..height as usize {
        let row = &mut source[y * width_usize * 3..(y + 1) * width_usize * 3];
        let original: Vec<u8> = row.iter().copied().collect();
        for x in 0..width_usize {
            let shifted = (x + amount as usize) % width_usize;
            let value = original[x * 3 + channel] as f32 * 0.9
                + original[shifted * 3 + channel] as f32 * 0.1;
            row[x * 3 + channel] = value.round().clamp(0.0, 255.0) as u8;
        }
    }
    let slice: &mut [u8] = image.as_mut();
    slice.copy_from_slice(&source);
}
