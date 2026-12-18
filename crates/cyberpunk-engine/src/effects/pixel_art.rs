//! Pixel-art specialized effects and utilities:
//! - Alpha-aware auto-outline (4-way, 8-way, inner 4-way, inner 8-way)
//! - Orphan / stray pixel cleanup
//! - Alpha de-fringing
//! - Smart pixelation (Nearest, Average, Mode, K-Means, Edge-Aware)
//! - Automatic pixel-grid detection (de-mixeling)
//! - Pixel-art upscalers (Nearest integer, Scale2x/EPX, Scale3x/AdvMAME)

use crate::color_space::{oklab_distance_sq, rgb_to_oklab, Oklab};
use crate::effects::Rgb;
use image::{RgbImage, Rgba, RgbaImage};
use std::collections::HashMap;

/// Outline connectivity and placement mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutlineMode {
    #[default]
    FourWay,
    EightWay,
    InnerFour,
    InnerEight,
}

impl OutlineMode {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "eight_way" | "8way" | "eight" => Self::EightWay,
            "inner_four" | "inner_4way" | "inner" => Self::InnerFour,
            "inner_eight" | "inner_8way" => Self::InnerEight,
            _ => Self::FourWay,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::FourWay => "four_way",
            Self::EightWay => "eight_way",
            Self::InnerFour => "inner_four",
            Self::InnerEight => "inner_eight",
        }
    }
}

/// Apply an alpha-aware pixel outline around opaque regions of `image`.
pub fn auto_outline(
    image: &RgbaImage,
    color: [u8; 4],
    mode: OutlineMode,
    alpha_threshold: u8,
) -> RgbaImage {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return image.clone();
    }
    let mut out = image.clone();
    let is_opaque = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return false;
        }
        image.get_pixel(x as u32, y as u32)[3] > alpha_threshold
    };

    let dirs_4: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    let dirs_8: [(i32, i32); 8] = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];

    match mode {
        OutlineMode::FourWay | OutlineMode::EightWay => {
            let dirs: &[(i32, i32)] = if matches!(mode, OutlineMode::FourWay) {
                &dirs_4
            } else {
                &dirs_8
            };
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    if is_opaque(x, y) {
                        continue;
                    }
                    if dirs.iter().any(|&(dx, dy)| is_opaque(x + dx, y + dy)) {
                        out.put_pixel(x as u32, y as u32, Rgba(color));
                    }
                }
            }
        }
        OutlineMode::InnerFour | OutlineMode::InnerEight => {
            let dirs: &[(i32, i32)] = if matches!(mode, OutlineMode::InnerFour) {
                &dirs_4
            } else {
                &dirs_8
            };
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    if !is_opaque(x, y) {
                        continue;
                    }
                    if dirs.iter().any(|&(dx, dy)| !is_opaque(x + dx, y + dy)) {
                        out.put_pixel(x as u32, y as u32, Rgba(color));
                    }
                }
            }
        }
    }

    out
}

/// Remove isolated single opaque pixels (no opaque 4-neighbors).
/// Useful for cleaning up stray speckles after downscaling or hand-editing.
pub fn cleanup_orphans(image: &RgbaImage, alpha_threshold: u8) -> RgbaImage {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return image.clone();
    }
    let mut out = image.clone();
    let is_opaque = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return false;
        }
        image.get_pixel(x as u32, y as u32)[3] > alpha_threshold
    };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            if !is_opaque(x, y) {
                continue;
            }
            let has_neighbor = is_opaque(x - 1, y)
                || is_opaque(x + 1, y)
                || is_opaque(x, y - 1)
                || is_opaque(x, y + 1);
            if !has_neighbor {
                out.put_pixel(x as u32, y as u32, Rgba([0, 0, 0, 0]));
            }
        }
    }
    out
}

/// Remove semi-transparent background fringe pixels close to `bg_color`.
pub fn defringe_alpha(image: &RgbaImage, bg_color: Rgb, threshold: u8) -> RgbaImage {
    let (w, h) = image.dimensions();
    let mut out = image.clone();
    let thr_sq = (threshold as i32) * (threshold as i32);
    for y in 0..h {
        for x in 0..w {
            let p = image.get_pixel(x, y).0;
            if p[3] == 0 {
                continue;
            }
            if p[3] < 250 {
                let dr = p[0] as i32 - bg_color[0] as i32;
                let dg = p[1] as i32 - bg_color[1] as i32;
                let db = p[2] as i32 - bg_color[2] as i32;
                if dr * dr + dg * dg + db * db <= thr_sq {
                    out.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                } else {
                    out.put_pixel(x, y, Rgba([p[0], p[1], p[2], 255]));
                }
            }
        }
    }
    out
}

/// Strategy used when downsampling blocks during smart pixelation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PixelizeMethod {
    #[default]
    Nearest,
    Average,
    Mode,
    KMeans,
    EdgeAware,
}

impl PixelizeMethod {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "average" | "area" | "box" => Self::Average,
            "mode" | "majority" => Self::Mode,
            "kmeans" | "k_means" => Self::KMeans,
            "edge_aware" | "edge" => Self::EdgeAware,
            _ => Self::Nearest,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Average => "average",
            Self::Mode => "mode",
            Self::KMeans => "kmeans",
            Self::EdgeAware => "edge_aware",
        }
    }
}

/// Compute a single representative RGB color for a rectangular block.
fn sample_block_rgb(image: &RgbImage, x0: u32, y0: u32, x1: u32, y1: u32, method: PixelizeMethod) -> Rgb {
    match method {
        PixelizeMethod::Nearest => {
            let cx = (x0 + x1) / 2;
            let cy = (y0 + y1) / 2;
            image.get_pixel(cx.min(image.width() - 1), cy.min(image.height() - 1)).0
        }
        PixelizeMethod::Average => {
            let mut sum = [0u64; 3];
            let mut count = 0u64;
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = image.get_pixel(x, y).0;
                    sum[0] += p[0] as u64;
                    sum[1] += p[1] as u64;
                    sum[2] += p[2] as u64;
                    count += 1;
                }
            }
            if count == 0 {
                [0, 0, 0]
            } else {
                [(sum[0] / count) as u8, (sum[1] / count) as u8, (sum[2] / count) as u8]
            }
        }
        PixelizeMethod::Mode => {
            let mut counts: HashMap<[u8; 3], u32> = HashMap::new();
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = image.get_pixel(x, y).0;
                    // Bucket lightly so tiny JPEG noise still shares a mode
                    let bucket = [p[0] & 0xF8, p[1] & 0xF8, p[2] & 0xF8];
                    *counts.entry(bucket).or_insert(0) += 1;
                }
            }
            counts
                .into_iter()
                .max_by_key(|&(_, c)| c)
                .map(|(rgb, _)| rgb)
                .unwrap_or([0, 0, 0])
        }
        PixelizeMethod::KMeans => {
            // Fast 2-cluster Oklab k-means inside the block, pick dominant cluster center.
            let mut samples: Vec<(Rgb, Oklab)> = Vec::new();
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = image.get_pixel(x, y).0;
                    samples.push((p, rgb_to_oklab(p)));
                }
            }
            if samples.is_empty() {
                return [0, 0, 0];
            }
            let mut c0 = samples[0].1;
            let mut c1 = samples.iter().max_by(|a, b| {
                oklab_distance_sq(c0, a.1)
                    .partial_cmp(&oklab_distance_sq(c0, b.1))
                    .unwrap_or(std::cmp::Ordering::Equal)
            }).unwrap().1;

            let mut count0 = 0usize;
            let mut count1 = 0usize;
            let mut avg0 = [0f32; 3];
            let mut avg1 = [0f32; 3];
            for _ in 0..4 {
                count0 = 0;
                count1 = 0;
                let mut sum0 = Oklab { l: 0.0, a: 0.0, b: 0.0 };
                let mut sum1 = Oklab { l: 0.0, a: 0.0, b: 0.0 };
                avg0 = [0.0; 3];
                avg1 = [0.0; 3];
                for &(rgb, lab) in &samples {
                    if oklab_distance_sq(lab, c0) <= oklab_distance_sq(lab, c1) {
                        count0 += 1;
                        sum0.l += lab.l;
                        sum0.a += lab.a;
                        sum0.b += lab.b;
                        avg0[0] += rgb[0] as f32;
                        avg0[1] += rgb[1] as f32;
                        avg0[2] += rgb[2] as f32;
                    } else {
                        count1 += 1;
                        sum1.l += lab.l;
                        sum1.a += lab.a;
                        sum1.b += lab.b;
                        avg1[0] += rgb[0] as f32;
                        avg1[1] += rgb[1] as f32;
                        avg1[2] += rgb[2] as f32;
                    }
                }
                if count0 > 0 {
                    c0 = Oklab { l: sum0.l / count0 as f32, a: sum0.a / count0 as f32, b: sum0.b / count0 as f32 };
                }
                if count1 > 0 {
                    c1 = Oklab { l: sum1.l / count1 as f32, a: sum1.a / count1 as f32, b: sum1.b / count1 as f32 };
                }
            }
            if count0 >= count1 && count0 > 0 {
                [(avg0[0] / count0 as f32).round() as u8, (avg0[1] / count0 as f32).round() as u8, (avg0[2] / count0 as f32).round() as u8]
            } else if count1 > 0 {
                [(avg1[0] / count1 as f32).round() as u8, (avg1[1] / count1 as f32).round() as u8, (avg1[2] / count1 as f32).round() as u8]
            } else {
                samples[0].0
            }
        }
        PixelizeMethod::EdgeAware => {
            // Pick the pixel closest in luminance to the dominant extremum or median
            // weighted away from blended edge midpoints.
            let mut sum = [0f32; 3];
            let mut count = 0f32;
            let mut lumas: Vec<(f32, Rgb)> = Vec::new();
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = image.get_pixel(x, y).0;
                    sum[0] += p[0] as f32;
                    sum[1] += p[1] as f32;
                    sum[2] += p[2] as f32;
                    count += 1.0;
                    let lum = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
                    lumas.push((lum, p));
                }
            }
            if lumas.is_empty() {
                return [0, 0, 0];
            }
            let mean = [sum[0] / count, sum[1] / count, sum[2] / count];
            let mean_lum = 0.299 * mean[0] + 0.587 * mean[1] + 0.114 * mean[2];
            let max_lum = lumas.iter().map(|v| v.0).fold(f32::MIN, f32::max);
            let min_lum = lumas.iter().map(|v| v.0).fold(f32::MAX, f32::min);
            if max_lum - min_lum < 25.0 {
                return [mean[0].round() as u8, mean[1].round() as u8, mean[2].round() as u8];
            }
            let target_lum = if (max_lum - mean_lum) < (mean_lum - min_lum) {
                min_lum
            } else {
                max_lum
            };
            // Return the pixel in the block closest to the crisper side of the edge
            let mid = lumas
                .iter()
                .min_by(|a, b| {
                    (a.0 - target_lum)
                        .abs()
                        .partial_cmp(&(b.0 - target_lum).abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap()
                .1;
            let _ = mean_lum;
            mid
        }
    }
}

/// Smart pixelate an `RgbImage` using the chosen downsampling strategy.
pub fn smart_pixelate(image: &RgbImage, block: u32, method: PixelizeMethod) -> RgbImage {
    let block = block.max(1);
    if block <= 1 {
        return image.clone();
    }
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return image.clone();
    }
    if method == PixelizeMethod::Nearest {
        return crate::effects::geometry::pixelate(image, block);
    }
    let mut out = RgbImage::new(w, h);
    let mut y0 = 0;
    while y0 < h {
        let y1 = (y0 + block).min(h);
        let mut x0 = 0;
        while x0 < w {
            let x1 = (x0 + block).min(w);
            let color = sample_block_rgb(image, x0, y0, x1, y1, method);
            for y in y0..y1 {
                for x in x0..x1 {
                    out.put_pixel(x, y, image::Rgb(color));
                }
            }
            x0 = x1;
        }
        y0 = y1;
    }
    out
}

/// Alpha-aware smart pixelation for `RgbaImage`.
pub fn smart_pixelate_rgba(image: &RgbaImage, block: u32, method: PixelizeMethod) -> RgbaImage {
    let block = block.max(1);
    if block <= 1 {
        return image.clone();
    }
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return image.clone();
    }
    let mut out = RgbaImage::new(w, h);
    let mut y0 = 0;
    while y0 < h {
        let y1 = (y0 + block).min(h);
        let mut x0 = 0;
        while x0 < w {
            let x1 = (x0 + block).min(w);
            let mut opaque_count = 0u64;
            let mut total_count = 0u64;
            let mut sum = [0u64; 3];
            let mut alpha_sum = 0u64;
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = image.get_pixel(x, y).0;
                    total_count += 1;
                    alpha_sum += p[3] as u64;
                    if p[3] > 16 {
                        opaque_count += 1;
                        sum[0] += p[0] as u64;
                        sum[1] += p[1] as u64;
                        sum[2] += p[2] as u64;
                    }
                }
            }
            let out_px = if opaque_count * 2 < total_count {
                Rgba([0, 0, 0, 0])
            } else {
                let rgb = match method {
                    PixelizeMethod::Nearest => {
                        let cx = ((x0 + x1) / 2).min(w - 1);
                        let cy = ((y0 + y1) / 2).min(h - 1);
                        let p = image.get_pixel(cx, cy).0;
                        if p[3] > 16 {
                            [p[0], p[1], p[2]]
                        } else {
                            [(sum[0] / opaque_count) as u8, (sum[1] / opaque_count) as u8, (sum[2] / opaque_count) as u8]
                        }
                    }
                    _ => [
                        (sum[0] / opaque_count) as u8,
                        (sum[1] / opaque_count) as u8,
                        (sum[2] / opaque_count) as u8,
                    ],
                };
                let avg_a = (alpha_sum / total_count).max(128).min(255) as u8;
                let a = if avg_a > 200 { 255 } else { avg_a };
                Rgba([rgb[0], rgb[1], rgb[2], a])
            };
            for y in y0..y1 {
                for x in x0..x1 {
                    out.put_pixel(x, y, out_px);
                }
            }
            x0 = x1;
        }
        y0 = y1;
    }
    out
}

/// Detect the most likely integer pixel block size (1..=16) in an image by
/// measuring periodic edge spikes along rows and columns.
pub fn detect_pixel_grid(image: &RgbImage) -> u32 {
    let (w, h) = image.dimensions();
    if w < 16 || h < 16 {
        return 1;
    }
    // Accumulate horizontal and vertical gradient energy per offset
    let mut col_diff = vec![0f64; w as usize];
    let mut row_diff = vec![0f64; h as usize];
    for y in 0..h {
        for x in 1..w {
            let a = image.get_pixel(x - 1, y).0;
            let b = image.get_pixel(x, y).0;
            let d = ((a[0] as f64 - b[0] as f64).abs()
                + (a[1] as f64 - b[1] as f64).abs()
                + (a[2] as f64 - b[2] as f64).abs())
                / 3.0;
            col_diff[x as usize] += d;
        }
    }
    for y in 1..h {
        for x in 0..w {
            let a = image.get_pixel(x, y - 1).0;
            let b = image.get_pixel(x, y).0;
            let d = ((a[0] as f64 - b[0] as f64).abs()
                + (a[1] as f64 - b[1] as f64).abs()
                + (a[2] as f64 - b[2] as f64).abs())
                / 3.0;
            row_diff[y as usize] += d;
        }
    }

    let max_k = 16usize.min((w.min(h) / 4) as usize).max(2);
    let mut best_k = 1u32;
    let mut best_score = 1.35f64; // Must clearly beat uniform baseline

    for k in 2..=max_k {
        let mut on_grid = 0f64;
        let mut on_count = 0f64;
        let mut off_grid = 0f64;
        let mut off_count = 0f64;

        for x in 1..w as usize {
            if x % k == 0 {
                on_grid += col_diff[x];
                on_count += 1.0;
            } else {
                off_grid += col_diff[x];
                off_count += 1.0;
            }
        }
        for y in 1..h as usize {
            if y % k == 0 {
                on_grid += row_diff[y];
                on_count += 1.0;
            } else {
                off_grid += row_diff[y];
                off_count += 1.0;
            }
        }

        if on_count > 0.0 && off_count > 0.0 {
            let on_avg = on_grid / on_count;
            let off_avg = (off_grid / off_count).max(0.01);
            let ratio = on_avg / off_avg;
            if ratio > best_score {
                best_score = ratio;
                best_k = k as u32;
            }
        }
    }
    best_k
}

/// Strictly nearest-neighbor integer upscale for RGB images.
pub fn scale_nearest_rgb(image: &RgbImage, factor: u32) -> RgbImage {
    let f = factor.max(1);
    if f == 1 {
        return image.clone();
    }
    let (w, h) = image.dimensions();
    let mut out = RgbImage::new(w * f, h * f);
    for y in 0..h {
        for x in 0..w {
            let px = *image.get_pixel(x, y);
            for dy in 0..f {
                for dx in 0..f {
                    out.put_pixel(x * f + dx, y * f + dy, px);
                }
            }
        }
    }
    out
}

/// Strictly nearest-neighbor integer upscale for RGBA images.
pub fn scale_nearest_rgba(image: &RgbaImage, factor: u32) -> RgbaImage {
    let f = factor.max(1);
    if f == 1 {
        return image.clone();
    }
    let (w, h) = image.dimensions();
    let mut out = RgbaImage::new(w * f, h * f);
    for y in 0..h {
        for x in 0..w {
            let px = *image.get_pixel(x, y);
            for dy in 0..f {
                for dx in 0..f {
                    out.put_pixel(x * f + dx, y * f + dy, px);
                }
            }
        }
    }
    out
}

#[inline]
fn get_clamped(image: &RgbaImage, x: i32, y: i32) -> Rgba<u8> {
    let cx = x.clamp(0, image.width() as i32 - 1) as u32;
    let cy = y.clamp(0, image.height() as i32 - 1) as u32;
    *image.get_pixel(cx, cy)
}

/// Scale2x (EPX / AdvMAME2x) pixel-art upscaler preserving crisp diagonals.
pub fn scale2x_rgba(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return image.clone();
    }
    let mut out = RgbaImage::new(w * 2, h * 2);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let p = get_clamped(image, x, y);
            let b = get_clamped(image, x, y - 1);
            let d = get_clamped(image, x - 1, y);
            let f = get_clamped(image, x + 1, y);
            let hh = get_clamped(image, x, y + 1);

            let (mut p1, mut p2, mut p3, mut p4) = (p, p, p, p);
            if b != hh && d != f {
                if d == b {
                    p1 = d;
                }
                if b == f {
                    p2 = f;
                }
                if d == hh {
                    p3 = d;
                }
                if hh == f {
                    p4 = f;
                }
            }

            let ox = (x * 2) as u32;
            let oy = (y * 2) as u32;
            out.put_pixel(ox, oy, p1);
            out.put_pixel(ox + 1, oy, p2);
            out.put_pixel(ox, oy + 1, p3);
            out.put_pixel(ox + 1, oy + 1, p4);
        }
    }
    out
}

/// Scale3x (AdvMAME3x) pixel-art upscaler preserving crisp diagonals.
pub fn scale3x_rgba(image: &RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return image.clone();
    }
    let mut out = RgbaImage::new(w * 3, h * 3);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let a = get_clamped(image, x - 1, y - 1);
            let b = get_clamped(image, x, y - 1);
            let c = get_clamped(image, x + 1, y - 1);
            let d = get_clamped(image, x - 1, y);
            let e = get_clamped(image, x, y);
            let f = get_clamped(image, x + 1, y);
            let g = get_clamped(image, x - 1, y + 1);
            let hh = get_clamped(image, x, y + 1);
            let i = get_clamped(image, x + 1, y + 1);

            let mut e0 = e;
            let mut e1 = e;
            let mut e2 = e;
            let mut e3 = e;
            let mut e4 = e;
            let mut e5 = e;
            let mut e6 = e;
            let mut e7 = e;
            let mut e8 = e;

            if b != hh && d != f {
                if d == b { e0 = d; }
                if (d == b && e != c) || (b == f && e != a) { e1 = b; }
                if b == f { e2 = f; }
                if (d == b && e != g) || (d == hh && e != a) { e3 = d; }
                e4 = e;
                if (b == f && e != i) || (hh == f && e != c) { e5 = f; }
                if d == hh { e6 = d; }
                if (d == hh && e != i) || (hh == f && e != g) { e7 = hh; }
                if hh == f { e8 = f; }
            }

            let ox = (x * 3) as u32;
            let oy = (y * 3) as u32;
            out.put_pixel(ox, oy, e0);
            out.put_pixel(ox + 1, oy, e1);
            out.put_pixel(ox + 2, oy, e2);
            out.put_pixel(ox, oy + 1, e3);
            out.put_pixel(ox + 1, oy + 1, e4);
            out.put_pixel(ox + 2, oy + 1, e5);
            out.put_pixel(ox, oy + 2, e6);
            out.put_pixel(ox + 1, oy + 2, e7);
            out.put_pixel(ox + 2, oy + 2, e8);
        }
    }
    out
}
