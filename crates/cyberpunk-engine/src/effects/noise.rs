//! Randomised effects: film grain, glitch blocks and VHS tracking errors.

use image::RgbImage;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

/// A small, fast, reproducible random generator.
type Rng8 = ChaCha8Rng;

/// A generator seeded for one row / band, so the effects stay reproducible
/// and can be evaluated in parallel.
fn row_rng(seed: u64, index: u64) -> Rng8 {
    let mut hasher = seed ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    hasher = hasher.wrapping_add(0x1234_5678_9ABC_DEF0);
    Rng8::seed_from_u64(hasher)
}

/// A standard normal sample (Box-Muller).
fn gaussian(rng: &mut Rng8) -> f32 {
    let u1: f32 = rng.gen_range(f32::MIN_POSITIVE..1.0);
    let u2: f32 = rng.gen_range(0.0..std::f32::consts::TAU);
    (-2.0 * u1.ln()).sqrt() * (u2).cos()
}

/// Add monochrome Gaussian grain to the image.
pub fn gaussian_noise(image: &RgbImage, intensity: f32, seed: u64) -> RgbImage {
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.0 {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let std = intensity * 255.0;
    let mut out = RgbImage::new(width, height);
    let source = image.as_raw();
    let target = out.as_mut();
    target
        .par_chunks_mut(width_usize * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let src = &source[y * width_usize * 3..(y + 1) * width_usize * 3];
            let mut rng = row_rng(seed, y as u64);
            for x in 0..width_usize {
                let noise = gaussian(&mut rng) * std;
                for channel in 0..3 {
                    let value = src[x * 3 + channel] as f32 + noise;
                    row[x * 3 + channel] = value.round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    out
}

/// Tear random horizontal bands of the image sideways.
pub fn glitch(image: &RgbImage, intensity: f32, seed: u64) -> RgbImage {
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.0 {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    if height < 3 {
        return image.clone();
    }
    let mut out = image.clone();
    let width_usize = width as usize;
    let height_usize = height as usize;
    let mut rng = row_rng(seed, 0xFFFF_FFFF);
    let iterations = (height as f32 * intensity * 2.0) as usize;
    let magnitude = ((width as f32 * 0.1) as i32).max(1);

    for _ in 0..iterations {
        let start = rng.gen_range(0..height_usize - 2);
        let end = rng.gen_range(1..height_usize);
        let shift = rng.gen_range(-magnitude..magnitude);
        if shift == 0 {
            continue;
        }
        let band = height_usize - start;
        let source = out.as_raw().clone();
        let target = out.as_mut();
        for y in start..end {
            let src = &source[y * width_usize * 3..(y + 1) * width_usize * 3];
            for x in 0..width_usize {
                let shifted = (x as i32 + shift).rem_euclid(width as i32) as usize;
                target[y * width_usize * 3 + x * 3] = src[shifted * 3];
                target[y * width_usize * 3 + x * 3 + 1] = src[shifted * 3 + 1];
                target[y * width_usize * 3 + x * 3 + 2] = src[shifted * 3 + 2];
            }
        }
        let _ = band;
    }
    out
}

/// Simulate analog VHS tracking errors with a sine wave displacement.
pub fn vhs_tracking(image: &RgbImage, intensity: f32, wave_freq: f64, seed: u64) -> RgbImage {
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.0 {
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
            let mut rng = row_rng(seed, y as u64);
            let wave = wave_freq * y as f64;
            let offset = (wave.sin() * 0.5
                + (wave * 2.3).sin() * 0.3
                + (wave * 0.7).sin() * 0.2)
                * (width as f64 * 0.05)
                * intensity as f64;
            let jitter: f64 = rng.gen_range(-1.0..1.0) * intensity as f64 * 3.0;
            let shift = (offset + jitter) as i32;
            for x in 0..width_usize {
                let shifted = (x as i32 + shift).rem_euclid(width as i32) as usize;
                row[x * 3] = src[shifted * 3];
                row[x * 3 + 1] = src[shifted * 3 + 1];
                row[x * 3 + 2] = src[shifted * 3 + 2];
            }
        });

    if intensity > 0.5 {
        let bleed = ((intensity - 0.5) * 4.0) as u32;
        if bleed > 0 {
            super::geometry::bleed_channel(&mut out, 0, bleed);
        }
    }
    out
}
