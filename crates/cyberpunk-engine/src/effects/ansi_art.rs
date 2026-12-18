//! Braille dot-matrix, block-density, and half-block ANSI pixel art renderer.

use super::{luma, Rgb};
use image::RgbImage;
use rayon::prelude::*;

/// Rendering style for ANSI / Braille art.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnsiMode {
    Braille,
    Blocks,
    HalfBlock,
}

impl AnsiMode {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "blocks" | "block" | "shade" => Self::Blocks,
            "halfblock" | "half_block" | "half" => Self::HalfBlock,
            _ => Self::Braille,
        }
    }
}

/// Configuration for the ANSI / Braille art effect.
#[derive(Clone, Debug)]
pub struct AnsiArtConfig {
    pub mode: AnsiMode,
    /// Cell width in pixels (4 - 32).
    pub cell_size: u32,
    /// Threshold for Braille dots (0 - 255).
    pub threshold: u8,
    /// Invert foreground/background mapping.
    pub invert: bool,
    /// Preserve cell color (`true`) or use monochrome ink/bg (`false`).
    pub color: bool,
    /// Ink color when monochrome.
    pub ink_color: Rgb,
    /// Background color.
    pub bg_color: Rgb,
}

impl Default for AnsiArtConfig {
    fn default() -> Self {
        Self {
            mode: AnsiMode::Braille,
            cell_size: 10,
            threshold: 120,
            invert: false,
            color: true,
            ink_color: [0x6C, 0xFF, 0x8F],
            bg_color: [0x0A, 0x0C, 0x10],
        }
    }
}

/// Render an image as Braille dot-matrix, shade blocks, or half-block ANSI art.
pub fn ansi_art(image: &RgbImage, config: &AnsiArtConfig) -> RgbImage {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }
    let w = width as usize;
    let h = height as usize;
    let cell_w = config.cell_size.clamp(4, 32) as usize;
    let cell_h = match config.mode {
        AnsiMode::Braille => (cell_w * 2).max(8),
        AnsiMode::Blocks | AnsiMode::HalfBlock => cell_w,
    };
    let src = image.as_raw();
    let mut out = vec![0u8; w * h * 3];

    let threshold = config.threshold as f32;

    out.par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let cy = (y / cell_h) * cell_h;
            let cy_end = (cy + cell_h).min(h);
            let local_y = y - cy;
            for x in 0..w {
                let cx = (x / cell_w) * cell_w;
                let cx_end = (cx + cell_w).min(w);
                let local_x = x - cx;

                let rgb = match config.mode {
                    AnsiMode::Braille => {
                        // 2x4 sub-dot grid per cell
                        let dx = (local_x * 2) / cell_w.max(1);
                        let dy = (local_y * 4) / cell_h.max(1);
                        let sub_x0 = cx + (dx * cell_w) / 2;
                        let sub_x1 = (cx + ((dx + 1) * cell_w) / 2).max(sub_x0 + 1).min(w);
                        let sub_y0 = cy + (dy * cell_h) / 4;
                        let sub_y1 = (cy + ((dy + 1) * cell_h) / 4).max(sub_y0 + 1).min(h);

                        let (mut sr, mut sg, mut sb, mut n) = (0f32, 0f32, 0f32, 0f32);
                        for sy in sub_y0..sub_y1 {
                            for sx in sub_x0..sub_x1 {
                                let i = (sy * w + sx) * 3;
                                sr += src[i] as f32;
                                sg += src[i + 1] as f32;
                                sb += src[i + 2] as f32;
                                n += 1.0;
                            }
                        }
                        let avg = [sr / n, sg / n, sb / n];
                        let lum = luma([avg[0] as u8, avg[1] as u8, avg[2] as u8]);
                        let active = if config.invert { lum < threshold } else { lum >= threshold };

                        // Draw a crisp circular/rounded dot inside each 2x4 subcell
                        let u = (local_x as f32 + 0.5) / cell_w as f32 * 2.0 - dx as f32;
                        let v = (local_y as f32 + 0.5) / cell_h as f32 * 4.0 - dy as f32;
                        let dist2 = (u - 0.5) * (u - 0.5) + (v - 0.5) * (v - 0.5);
                        if active && dist2 <= 0.14 {
                            if config.color {
                                [
                                    avg[0].round().clamp(0.0, 255.0) as u8,
                                    avg[1].round().clamp(0.0, 255.0) as u8,
                                    avg[2].round().clamp(0.0, 255.0) as u8,
                                ]
                            } else {
                                config.ink_color
                            }
                        } else {
                            config.bg_color
                        }
                    }
                    AnsiMode::Blocks => {
                        // Ordered 4x4 Bayer-like block shade inside cell
                        let (mut sr, mut sg, mut sb, mut n) = (0f32, 0f32, 0f32, 0f32);
                        for sy in cy..cy_end {
                            for sx in cx..cx_end {
                                let i = (sy * w + sx) * 3;
                                sr += src[i] as f32;
                                sg += src[i + 1] as f32;
                                sb += src[i + 2] as f32;
                                n += 1.0;
                            }
                        }
                        let avg = [sr / n, sg / n, sb / n];
                        let mut density = luma([avg[0] as u8, avg[1] as u8, avg[2] as u8]) / 255.0;
                        if config.invert {
                            density = 1.0 - density;
                        }
                        const BAYER: [[u8; 4]; 4] = [
                            [0, 8, 2, 10],
                            [12, 4, 14, 6],
                            [3, 11, 1, 9],
                            [15, 7, 13, 5],
                        ];
                        let bx = (local_x * 4 / cell_w.max(1)).min(3);
                        let by = (local_y * 4 / cell_h.max(1)).min(3);
                        let level = (BAYER[by][bx] as f32 + 0.5) / 16.0;
                        if density >= level {
                            if config.color {
                                [
                                    avg[0].round().clamp(0.0, 255.0) as u8,
                                    avg[1].round().clamp(0.0, 255.0) as u8,
                                    avg[2].round().clamp(0.0, 255.0) as u8,
                                ]
                            } else {
                                config.ink_color
                            }
                        } else {
                            config.bg_color
                        }
                    }
                    AnsiMode::HalfBlock => {
                        let upper = local_y * 2 < cell_h;
                        let sy0 = if upper { cy } else { cy + cell_h / 2 };
                        let sy1 = if upper {
                            (cy + cell_h / 2).max(sy0 + 1).min(h)
                        } else {
                            cy_end
                        };
                        let (mut sr, mut sg, mut sb, mut n) = (0f32, 0f32, 0f32, 0f32);
                        for sy in sy0..sy1 {
                            for sx in cx..cx_end {
                                let i = (sy * w + sx) * 3;
                                sr += src[i] as f32;
                                sg += src[i + 1] as f32;
                                sb += src[i + 2] as f32;
                                n += 1.0;
                            }
                        }
                        if config.color {
                            [
                                (sr / n).round().clamp(0.0, 255.0) as u8,
                                (sg / n).round().clamp(0.0, 255.0) as u8,
                                (sb / n).round().clamp(0.0, 255.0) as u8,
                            ]
                        } else {
                            let lum = luma([(sr / n) as u8, (sg / n) as u8, (sb / n) as u8]);
                            let on = if config.invert { lum < threshold } else { lum >= threshold };
                            if on { config.ink_color } else { config.bg_color }
                        }
                    }
                };
                row[x * 3] = rgb[0];
                row[x * 3 + 1] = rgb[1];
                row[x * 3 + 2] = rgb[2];
            }
        });

    RgbImage::from_raw(width, height, out).expect("valid ansi_art output buffer")
}
