//! Glow effects: the neon edge light and the bloom halo.

use super::{gaussian_blur, luma_plane, screen_blend, blend, Rgb};
use image::RgbImage;
use rayon::prelude::*;

/// Detect the edges of the image with a Laplacian kernel and overlay a
/// blurred, neon coloured glow.
pub fn neon_edge(image: &RgbImage, color: Rgb, threshold: u8, radius: u32) -> RgbImage {
    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let height_usize = height as usize;
    let luma = luma_plane(image);

    // Edge detection on the luma plane: 8 * centre - sum of the neighbours.
    let mut mask = vec![0u8; width_usize * height_usize];
    mask.par_chunks_mut(width_usize)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..width_usize {
                let mut sum = 0f32;
                let mut count = 0u32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let sy = (y as i32 + dy).clamp(0, height_usize as i32 - 1) as usize;
                        let sx = (x as i32 + dx).clamp(0, width_usize as i32 - 1) as usize;
                        sum += luma[sy * width_usize + sx];
                        count += 1;
                    }
                }
                let value = (luma[y * width_usize + x] * count as f32 - sum).max(0.0);
                row[x] = if value > threshold as f32 { 255 } else { 0 };
            }
        });

    // The glow is the neon colour, masked by the edges, blurred.
    let mut glow = RgbImage::new(width, height);
    glow.as_mut()
        .par_chunks_mut(width_usize * 3)
        .zip(mask.par_chunks(width_usize))
        .for_each(|(out, row)| {
            for x in 0..width_usize {
                let color = if row[x] > 0 { color } else { [0, 0, 0] };
                out[x * 3] = color[0];
                out[x * 3 + 1] = color[1];
                out[x * 3 + 2] = color[2];
            }
        });

    let glow = gaussian_blur(&glow, radius.max(1) as f32);
    screen_blend(image, &glow)
}

/// Extract the bright areas, blur them and blend the halo back into the image.
pub fn bloom(image: &RgbImage, threshold: u8, radius: u32, intensity: f32) -> RgbImage {
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.0 {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let luma = luma_plane(image);

    let mut bright = RgbImage::new(width, height);
    let source = image.as_raw();
    bright
        .as_mut()
        .par_chunks_mut(width_usize * 3)
        .zip(source.par_chunks(width_usize * 3))
        .zip(luma.par_chunks(width_usize))
        .for_each(|((out, src), row)| {
            for x in 0..width_usize {
                if row[x] > threshold as f32 {
                    out[x * 3] = src[x * 3];
                    out[x * 3 + 1] = src[x * 3 + 1];
                    out[x * 3 + 2] = src[x * 3 + 2];
                }
            }
        });

    let glow = gaussian_blur(&bright, radius.max(1) as f32);
    // Brighten the halo by 1.5x, then screen it onto the image.
    let mut halo = RgbImage::new(width, height);
    halo.as_mut()
        .par_chunks_mut(3)
        .zip(glow.as_raw().par_chunks(3))
        .for_each(|(out, src)| {
            for channel in 0..3 {
                out[channel] = (src[channel] as f32 * 1.5).round().clamp(0.0, 255.0) as u8;
            }
        });

    let result = screen_blend(image, &halo);
    if intensity < 1.0 {
        blend(image, &result, intensity)
    } else {
        result
    }
}
