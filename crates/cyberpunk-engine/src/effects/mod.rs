//! Shared helpers for the image effects.

use image::RgbImage;
use rayon::prelude::*;

pub mod anamorphic;
pub mod ansi_art;
pub mod blueprint;
pub mod color;
pub mod color_theme;
pub mod crt;
pub mod datamosh;
pub mod geometry;
pub mod glow;
pub mod halftone;
pub mod irregular_pixels;
pub mod noise;
pub mod pixel_art;
pub mod pixel_sort;
pub mod typewriter;

/// Blend mode used when compositing an effect stage over its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BlendMode {
    #[default]
    Normal,
    Screen,
    Overlay,
    Multiply,
    Difference,
}

impl BlendMode {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "screen" => Self::Screen,
            "overlay" => Self::Overlay,
            "multiply" => Self::Multiply,
            "difference" | "diff" => Self::Difference,
            _ => Self::Normal,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Multiply => "multiply",
            Self::Difference => "difference",
        }
    }
}

/// Composite `top` over `base` using `mode` and `mix` (0.0 - 1.0).
pub fn composite(base: &RgbImage, top: &RgbImage, mode: BlendMode, mix: f32) -> RgbImage {
    let mix = mix.clamp(0.0, 1.0);
    if base.dimensions() != top.dimensions() {
        return top.clone();
    }
    if mix <= 0.0 {
        return base.clone();
    }
    if mix >= 1.0 && mode == BlendMode::Normal {
        return top.clone();
    }
    let mut out = RgbImage::new(base.width(), base.height());
    let base_raw = base.as_raw();
    let top_raw = top.as_raw();
    out.as_mut()
        .par_chunks_mut(3)
        .zip(base_raw.par_chunks(3))
        .zip(top_raw.par_chunks(3))
        .for_each(|((dst, b), t)| {
            for c in 0..3 {
                let bf = b[c] as f32 / 255.0;
                let tf = t[c] as f32 / 255.0;
                let blended = match mode {
                    BlendMode::Normal => tf,
                    BlendMode::Screen => 1.0 - (1.0 - bf) * (1.0 - tf),
                    BlendMode::Multiply => bf * tf,
                    BlendMode::Overlay => {
                        if bf < 0.5 {
                            2.0 * bf * tf
                        } else {
                            1.0 - 2.0 * (1.0 - bf) * (1.0 - tf)
                        }
                    }
                    BlendMode::Difference => (bf - tf).abs(),
                };
                let value = bf * (1.0 - mix) + blended * mix;
                dst[c] = (value * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        });
    out
}

/// An RGB triplet.
pub type Rgb = [u8; 3];

/// ITU-R 601-2 luma of an RGB triplet (0 - 255).
#[inline]
pub fn luma(color: Rgb) -> f32 {
    0.299 * color[0] as f32 + 0.587 * color[1] as f32 + 0.114 * color[2] as f32
}

/// The luma of every pixel, row major.
pub fn luma_plane(image: &RgbImage) -> Vec<f32> {
    image
        .as_raw()
        .par_chunks(3)
        .map(|p| luma([p[0], p[1], p[2]]))
        .collect()
}

/// `a` screen-blended with `b` (1 - (1-a)(1-b)).
#[inline]
pub fn screen(a: u8, b: u8) -> u8 {
    let value = 255 - ((255 - a as u32) * (255 - b as u32) / 255) as u32;
    value.min(255) as u8
}

/// Screen blend two images.
pub fn screen_blend(base: &RgbImage, blend: &RgbImage) -> RgbImage {
    let mut out = RgbImage::new(base.width(), base.height());
    let base_raw = base.as_raw();
    let blend_raw = blend.as_raw();
    let out_raw = out.as_mut();
    out_raw
        .par_chunks_mut(3)
        .zip(base_raw.par_chunks(3))
        .zip(blend_raw.par_chunks(3))
        .for_each(|((out, base), blend)| {
            for channel in 0..3 {
                out[channel] = screen(base[channel], blend[channel]);
            }
        });
    out
}

/// Blend two images with an alpha factor (0 - 1).
pub fn blend(base: &RgbImage, other: &RgbImage, alpha: f32) -> RgbImage {
    let mut out = RgbImage::new(base.width(), base.height());
    let base_raw = base.as_raw();
    let other_raw = other.as_raw();
    let out_raw = out.as_mut();
    out_raw
        .par_chunks_mut(3)
        .zip(base_raw.par_chunks(3))
        .zip(other_raw.par_chunks(3))
        .for_each(|((out, base), other)| {
            for channel in 0..3 {
                let value = base[channel] as f32 * (1.0 - alpha) + other[channel] as f32 * alpha;
                out[channel] = value.round().clamp(0.0, 255.0) as u8;
            }
        });
    out
}

/// Separable Gaussian blur with replicated borders.
///
/// `sigma` is the standard deviation of the kernel; the kernel support is
/// three sigma on each side.
pub fn gaussian_blur(image: &RgbImage, sigma: f32) -> RgbImage {
    if sigma <= 0.05 {
        return image.clone();
    }
    let support = (sigma * 3.0).ceil().max(1.0) as usize;
    let mut kernel = vec![0f32; support * 2 + 1];
    let mut sum = 0f32;
    for (index, slot) in kernel.iter_mut().enumerate() {
        let distance = index as f32 - support as f32;
        let value = (-distance * distance / (2.0 * sigma * sigma)).exp();
        *slot = value;
        sum += value;
    }
    for slot in kernel.iter_mut() {
        *slot /= sum;
    }

    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let mut horizontal = vec![0f32; width_usize * height as usize * 3];
    horizontal
        .par_chunks_mut(width_usize * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let source = &image.as_raw()[y * width_usize * 3..(y + 1) * width_usize * 3];
            for x in 0..width_usize {
                for channel in 0..3 {
                    let mut accumulator = 0f32;
                    for (offset, weight) in kernel.iter().enumerate() {
                        let sample = (x as isize + offset as isize - support as isize)
                            .clamp(0, width_usize as isize - 1) as usize;
                        accumulator += source[sample * 3 + channel] as f32 * weight;
                    }
                    row[x * 3 + channel] = accumulator;
                }
            }
        });

    let mut out = RgbImage::new(width, height);
    let out_raw = out.as_mut();
    out_raw
        .par_chunks_mut(width_usize * 3)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..width_usize {
                for channel in 0..3 {
                    let mut accumulator = 0f32;
                    for (offset, weight) in kernel.iter().enumerate() {
                        let sample = (y as isize + offset as isize - support as isize)
                            .clamp(0, height as isize - 1) as usize;
                        accumulator += horizontal[sample * width_usize * 3 + x * 3 + channel] * weight;
                    }
                    row[x * 3 + channel] = accumulator.round().clamp(0.0, 255.0) as u8;
                }
            }
        });
    out
}

/// Draw a filled circle of `radius` around `(cx, cy)` into `image`.
///
/// The circle is not anti-aliased, matching the print-like look of the
/// halftone screen.
pub fn draw_circle(image: &mut RgbImage, cx: f32, cy: f32, radius: f32, color: Rgb) {
    if radius <= 0.0 {
        return;
    }
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return;
    }
    // The centre may lie outside the image, so the bounds are clamped with
    // signed arithmetic - a negative bound must never wrap around.
    let min_x = ((cx - radius).floor() as i64).clamp(0, width as i64 - 1) as u32;
    let max_x = ((cx + radius).ceil() as i64).clamp(0, width as i64 - 1) as u32;
    let min_y = ((cy - radius).floor() as i64).clamp(0, height as i64 - 1) as u32;
    let max_y = ((cy + radius).ceil() as i64).clamp(0, height as i64 - 1) as u32;
    let radius_sq = radius * radius;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= radius_sq {
                image.put_pixel(x, y, image::Rgb(color));
            }
        }
    }
}
