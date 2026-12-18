//! Colour quantization: palette selection and dithered palette mapping.
//!
//! Five palette selection algorithms are supported. All of them produce a
//! palette of at most `colors` entries; the palette is then applied to the
//! image with the requested dithering algorithm.

use crate::color_space::{oklab_distance_sq, rgb_f32_to_oklab, rgb_to_oklab, Oklab};
use crate::effects::Rgb;
use image::{RgbImage, Rgba, RgbaImage};
use std::collections::HashMap;

/// The dithering algorithm used while mapping pixels onto a palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dither {
    None,
    Floydsteinberg,
    Ordered,
    Bayer2,
    Bayer4,
    Atkinson,
    Stucki,
    JarvisJudiceNinke,
    BlueNoise,
}

impl Dither {
    pub fn parse(value: &str) -> Dither {
        match value.trim().to_ascii_lowercase().as_str() {
            "none" => Dither::None,
            "ordered" | "bayer8" | "bayer_8x8" => Dither::Ordered,
            "bayer2" | "bayer_2x2" => Dither::Bayer2,
            "bayer4" | "bayer_4x4" => Dither::Bayer4,
            "atkinson" => Dither::Atkinson,
            "stucki" => Dither::Stucki,
            "jjn" | "jarvis_judice_ninke" | "jarvis" => Dither::JarvisJudiceNinke,
            "blue_noise" | "bluenoise" => Dither::BlueNoise,
            _ => Dither::Floydsteinberg,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Dither::None => "none",
            Dither::Floydsteinberg => "floydsteinberg",
            Dither::Ordered => "ordered",
            Dither::Bayer2 => "bayer2",
            Dither::Bayer4 => "bayer4",
            Dither::Atkinson => "atkinson",
            Dither::Stucki => "stucki",
            Dither::JarvisJudiceNinke => "jarvis_judice_ninke",
            Dither::BlueNoise => "blue_noise",
        }
    }
}

/// Color distance metric used when mapping pixels to a palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantMetric {
    #[default]
    Redmean,
    Rgb,
    Oklab,
}

impl QuantMetric {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "oklab" | "perceptual" => Self::Oklab,
            "rgb" | "euclidean" => Self::Rgb,
            _ => Self::Redmean,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Redmean => "redmean",
            Self::Rgb => "rgb",
            Self::Oklab => "oklab",
        }
    }
}

/// The palette selection algorithm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantMethod {
    SmartMostUsed,
    MostUsed,
    Auto,
    Median,
    Octree,
}

impl QuantMethod {
    pub fn parse(value: &str) -> QuantMethod {
        match value {
            "most_used" => QuantMethod::MostUsed,
            "median" => QuantMethod::Median,
            "octree" => QuantMethod::Octree,
            "auto" => QuantMethod::Auto,
            _ => QuantMethod::SmartMostUsed,
        }
    }
}

/// A colour with its pixel count, ordered by descending frequency.
type Weighted = (Rgb, u64);

/// Count the occurrences of every colour, keeping first-occurrence order.
fn count_colors(image: &RgbImage) -> Vec<Weighted> {
    let mut order: Vec<Rgb> = Vec::new();
    let mut counts: HashMap<Rgb, u64> = HashMap::new();
    for pixel in image.pixels() {
        let rgb = pixel.0;
        let entry = counts.entry(rgb).or_insert(0);
        if *entry == 0 {
            order.push(rgb);
        }
        *entry += 1;
    }
    let mut weighted: Vec<Weighted> = order
        .into_iter()
        .map(|rgb| {
            let count = counts[&rgb];
            (rgb, count)
        })
        .collect();
    // Stable sort by descending count; ties keep first-occurrence order.
    weighted.sort_by(|a, b| b.1.cmp(&a.1));
    weighted
}

/// A cluster of colours produced by the greedy grouping.
struct Group {
    representative: Rgb,
    total_count: u64,
}

/// Greedy grouping of colours by Euclidean distance.
///
/// The first still unclaimed colour becomes the representative of the next
/// group and claims every unclaimed colour within `threshold`.
fn group_colors(colors: &[Weighted], threshold: f64) -> Vec<Group> {
    let threshold_sq = if threshold >= 0.0 {
        threshold * threshold
    } else {
        -1.0
    };
    let mut groups: Vec<Group> = Vec::new();
    let mut claimed = vec![false; colors.len()];
    let mut remaining: Vec<usize> = (0..colors.len()).collect();

    while !remaining.is_empty() {
        let representative = colors[remaining[0]].0;
        let mut total = 0u64;
        let mut keep: Vec<usize> = Vec::with_capacity(remaining.len());
        for &index in &remaining {
            let color = colors[index].0;
            let dr = color[0] as f64 - representative[0] as f64;
            let dg = color[1] as f64 - representative[1] as f64;
            let db = color[2] as f64 - representative[2] as f64;
            let distance_sq = dr * dr + dg * dg + db * db;
            if distance_sq <= threshold_sq {
                total += colors[index].1;
                claimed[index] = true;
            } else {
                keep.push(index);
            }
        }
        groups.push(Group {
            representative,
            total_count: total,
        });
        remaining = keep;
    }
    groups
}

/// Palette selection by binary searching the grouping threshold.
fn smart_most_used(image: &RgbImage, target: usize) -> Vec<Rgb> {
    let colors = count_colors(image);
    if colors.len() <= target {
        return colors.into_iter().map(|(c, _)| c).collect();
    }

    let (min_threshold, max_threshold) = (5i64, 150i64);
    let mut low = min_threshold;
    let mut high = max_threshold;
    let mut best_groups: Option<Vec<Group>> = None;
    let mut best_diff = f64::INFINITY;

    for _ in 0..20 {
        if low > high {
            break;
        }
        let mid = (low + high) / 2;
        let groups = group_colors(&colors, mid as f64);
        let count = groups.len();
        let diff = (count as i64 - target as i64).unsigned_abs() as f64;

        if diff < best_diff || (diff == best_diff && count >= target) {
            best_diff = diff;
            best_groups = Some(groups);
        }
        if diff <= target as f64 * 0.1 {
            break;
        }
        if count < target {
            // Too few groups: a larger threshold merges more colours.
            low = mid + 1;
        } else {
            // Too many groups: a smaller threshold splits more colours.
            high = mid - 1;
        }
    }

    let mut groups = best_groups.unwrap_or_else(|| group_colors(&colors, max_threshold as f64));
    groups.sort_by(|a, b| b.total_count.cmp(&a.total_count));
    groups
        .into_iter()
        .take(target)
        .map(|g| g.representative)
        .collect()
}

/// Palette selection with a fixed grouping threshold.
fn most_used(image: &RgbImage, target: usize, threshold: f64) -> Vec<Rgb> {
    let colors = count_colors(image);
    let mut groups = group_colors(&colors, threshold);
    groups.sort_by(|a, b| b.total_count.cmp(&a.total_count));
    groups
        .into_iter()
        .take(target)
        .map(|g| g.representative)
        .collect()
}

/// Median cut palette selection.
fn median_cut(image: &RgbImage, target: usize) -> Vec<Rgb> {
    let colors = count_colors(image);
    if colors.is_empty() {
        return Vec::new();
    }
    if colors.len() <= target {
        return colors.into_iter().map(|(c, _)| c).collect();
    }

    // Each box holds a range of entries of `colors` (already sorted by count).
    struct Box {
        indices: Vec<usize>,
    }

    let mut boxes: Vec<Box> = vec![Box {
        indices: (0..colors.len()).collect(),
    }];

    while boxes.len() < target {
        // Split the box with the largest weighted extent.
        let mut best: Option<usize> = None;
        let mut best_score = 0f64;
        for (index, b) in boxes.iter().enumerate() {
            if b.indices.len() < 2 {
                continue;
            }
            let mut lo = [255u8; 3];
            let mut hi = [0u8; 3];
            for &i in &b.indices {
                let c = colors[i].0;
                for ch in 0..3 {
                    lo[ch] = lo[ch].min(c[ch]);
                    hi[ch] = hi[ch].max(c[ch]);
                }
            }
            let score = (0..3)
                .map(|ch| (hi[ch] as f64 - lo[ch] as f64) * (hi[ch] as f64 + lo[ch] as f64 + 1.0))
                .sum::<f64>();
            if score > best_score {
                best_score = score;
                best = Some(index);
            }
        }
        let Some(index) = best else { break };
        let indices = std::mem::take(&mut boxes[index].indices);
        boxes.remove(index);
        let mut sorted = indices;
        // Split along the widest channel at the weighted median.
        let mut lo = [255u8; 3];
        let mut hi = [0u8; 3];
        for &i in &sorted {
            let c = colors[i].0;
            for ch in 0..3 {
                lo[ch] = lo[ch].min(c[ch]);
                hi[ch] = hi[ch].max(c[ch]);
            }
        }
        let mut channel = 0;
        let mut widest = 0f64;
        for ch in 0..3 {
            let extent = (hi[ch] as f64 - lo[ch] as f64) * (hi[ch] as f64 + lo[ch] as f64 + 1.0);
            if extent > widest {
                widest = extent;
                channel = ch;
            }
        }
        sorted.sort_by_key(|&i| colors[i].0[channel]);
        let total: u64 = sorted.iter().map(|&i| colors[i].1).sum();
        let mut acc = 0u64;
        let mut split = 0usize;
        for (position, &i) in sorted.iter().enumerate() {
            acc += colors[i].1;
            if acc * 2 >= total {
                split = (position + 1).min(sorted.len());
                break;
            }
        }
        split = split.clamp(1, sorted.len() - 1);
        let right = sorted.split_off(split);
        boxes.push(Box { indices: sorted });
        boxes.push(Box { indices: right });
    }

    boxes
        .into_iter()
        .map(|b| {
            let mut acc = [0f64; 3];
            let mut total = 0u64;
            for &i in &b.indices {
                let (color, count) = colors[i];
                acc[0] += color[0] as f64 * count as f64;
                acc[1] += color[1] as f64 * count as f64;
                acc[2] += color[2] as f64 * count as f64;
                total += count;
            }
            if total == 0 {
                return [0, 0, 0];
            }
            [
                (acc[0] / total as f64).round() as u8,
                (acc[1] / total as f64).round() as u8,
                (acc[2] / total as f64).round() as u8,
            ]
        })
        .collect()
}

/// Octree palette selection.
fn octree(image: &RgbImage, target: usize) -> Vec<Rgb> {
    let colors = count_colors(image);
    if colors.is_empty() {
        return Vec::new();
    }
    if colors.len() <= target {
        return colors.into_iter().map(|(c, _)| c).collect();
    }

    // Nodes of the octree: children 0..8, colour sums and pixel counts.
    struct Node {
        children: [Option<usize>; 8],
        r: f64,
        g: f64,
        b: f64,
        count: u64,
    }
    impl Node {
        fn new() -> Node {
            Node {
                children: [None; 8],
                r: 0.0,
                g: 0.0,
                b: 0.0,
                count: 0,
            }
        }
    }

    let mut nodes: Vec<Node> = vec![Node::new()];
    let mut leaves: Vec<usize> = Vec::new();

    for (color, count) in &colors {
        let mut index = 0usize;
        for depth in 0..8u8 {
            let shift = 7 - depth;
            let r_bit = ((color[0] >> shift) & 1) as usize;
            let g_bit = ((color[1] >> shift) & 1) as usize;
            let b_bit = ((color[2] >> shift) & 1) as usize;
            let child_index = (r_bit << 2) | (g_bit << 1) | b_bit;
            match nodes[index].children[child_index] {
                Some(child) => index = child,
                None => {
                    nodes.push(Node::new());
                    let child = nodes.len() - 1;
                    nodes[index].children[child_index] = Some(child);
                    index = child;
                }
            }
            let node = &mut nodes[index];
            node.r += color[0] as f64 * *count as f64;
            node.g += color[1] as f64 * *count as f64;
            node.b += color[2] as f64 * *count as f64;
            node.count += *count;
        }
        leaves.push(index);
    }

    // Reduce the tree until only `target` leaves remain: always merge the
    // leaf with the smallest pixel count into its sibling.
    while leaves.len() > target {
        let mut smallest: Option<usize> = None;
        for (position, &leaf) in leaves.iter().enumerate() {
            let count = nodes[leaf].count;
            match smallest {
                Some(current) => {
                    if count < nodes[leaves[current]].count {
                        smallest = Some(position);
                    }
                }
                None => smallest = Some(position),
            }
        }
        let Some(position) = smallest else { break };
        let leaf = leaves.remove(position);
        // Propagate the leaf's colour sums into its parent.
        let (r, g, b, count) = {
            let node = &nodes[leaf];
            (node.r, node.g, node.b, node.count)
        };
        for node in nodes.iter_mut() {
            if node.children.iter().any(|c| *c == Some(leaf)) {
                node.r += r;
                node.g += g;
                node.b += b;
                node.count += count;
                // Remove the leaf from the parent.
                for slot in node.children.iter_mut() {
                    if *slot == Some(leaf) {
                        *slot = None;
                    }
                }
                break;
            }
        }
    }

    leaves
        .into_iter()
        .map(|index| {
            let node = &nodes[index];
            if node.count == 0 {
                return [0, 0, 0];
            }
            [
                (node.r / node.count as f64).round() as u8,
                (node.g / node.count as f64).round() as u8,
                (node.b / node.count as f64).round() as u8,
            ]
        })
        .collect()
}

/// The 2x2 Bayer threshold matrix.
const BAYER_2X2: [[f32; 2]; 2] = [[0.0, 2.0], [3.0, 1.0]];

/// The 4x4 Bayer threshold matrix.
const BAYER_4X4: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

/// The 8x8 Bayer threshold matrix, normalised to 0..1.
const BAYER_8X8: [[f32; 8]; 8] = [
    [0.0, 32.0, 8.0, 40.0, 2.0, 34.0, 10.0, 42.0],
    [48.0, 16.0, 56.0, 24.0, 50.0, 18.0, 58.0, 26.0],
    [12.0, 44.0, 4.0, 36.0, 14.0, 46.0, 6.0, 38.0],
    [60.0, 28.0, 52.0, 20.0, 62.0, 30.0, 54.0, 22.0],
    [3.0, 35.0, 11.0, 43.0, 1.0, 33.0, 9.0, 41.0],
    [51.0, 19.0, 59.0, 27.0, 49.0, 17.0, 57.0, 25.0],
    [15.0, 47.0, 7.0, 39.0, 13.0, 45.0, 5.0, 37.0],
    [63.0, 31.0, 55.0, 23.0, 61.0, 29.0, 53.0, 21.0],
];

/// Deterministic high-frequency interleaved gradient noise (approximates blue noise).
#[inline]
fn blue_noise_threshold(x: u32, y: u32) -> f32 {
    let v = 52.982_918 * ((0.067_110_56 * x as f32 + 0.005_837_15 * y as f32).fract());
    v.fract()
}

/// Find the palette entry closest to `color` using the requested metric.
fn nearest_with_metric(
    palette: &[[u8; 3]],
    palette_lab: &[Oklab],
    color: [f32; 3],
    metric: QuantMetric,
) -> usize {
    match metric {
        QuantMetric::Oklab => {
            let target = rgb_f32_to_oklab(color);
            let mut best = 0usize;
            let mut best_dist = f32::INFINITY;
            for (index, &entry_lab) in palette_lab.iter().enumerate() {
                let d = oklab_distance_sq(target, entry_lab);
                if d < best_dist {
                    best_dist = d;
                    best = index;
                }
            }
            best
        }
        QuantMetric::Rgb => {
            let mut best = 0usize;
            let mut best_dist = f32::INFINITY;
            for (index, entry) in palette.iter().enumerate() {
                let dr = entry[0] as f32 - color[0];
                let dg = entry[1] as f32 - color[1];
                let db = entry[2] as f32 - color[2];
                let d = dr * dr + dg * dg + db * db;
                if d < best_dist {
                    best_dist = d;
                    best = index;
                }
            }
            best
        }
        QuantMetric::Redmean => nearest(palette, color),
    }
}

/// Find the palette entry closest to `color`.
fn nearest(palette: &[[u8; 3]], color: [f32; 3]) -> usize {
    let mut best = 0usize;
    let mut best_distance = f32::INFINITY;
    for (index, entry) in palette.iter().enumerate() {
        let dr = entry[0] as f32 - color[0];
        let dg = entry[1] as f32 - color[1];
        let db = entry[2] as f32 - color[2];
        // Perceptual weighting, close to the classic "redmean" distance.
        let rmean = (entry[0] as f32 + color[0]) * 0.5;
        let distance = (2.0 + rmean / 256.0) * dr * dr
            + 4.0 * dg * dg
            + (2.0 + (255.0 - rmean) / 256.0) * db * db;
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
    }
    best
}

/// Run a generic error-diffusion pass using `(dx, dy, weight)` kernel taps.
fn apply_error_diffusion(
    image: &RgbImage,
    palette: &[[u8; 3]],
    palette_lab: &[Oklab],
    kernel: &[(isize, isize, f32)],
    divisor: f32,
    strength: f32,
    metric: QuantMetric,
) -> RgbImage {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;
    let mut buf: Vec<[f32; 3]> = image
        .pixels()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();
    let mut out = RgbImage::new(width, height);
    let strength = strength.clamp(0.0, 2.0);

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let adjusted = buf[idx];
            let clamped = [
                adjusted[0].clamp(0.0, 255.0),
                adjusted[1].clamp(0.0, 255.0),
                adjusted[2].clamp(0.0, 255.0),
            ];
            let pi = nearest_with_metric(palette, palette_lab, clamped, metric);
            let mapped = palette[pi];
            out.put_pixel(x as u32, y as u32, image::Rgb(mapped));

            let err = [
                (adjusted[0] - mapped[0] as f32) * strength / divisor,
                (adjusted[1] - mapped[1] as f32) * strength / divisor,
                (adjusted[2] - mapped[2] as f32) * strength / divisor,
            ];
            for &(dx, dy, weight) in kernel {
                let nx = x as isize + dx;
                let ny = y as isize + dy;
                if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                    let nidx = ny as usize * w + nx as usize;
                    buf[nidx][0] += err[0] * weight;
                    buf[nidx][1] += err[1] * weight;
                    buf[nidx][2] += err[2] * weight;
                }
            }
        }
    }
    out
}

/// Quantize an image onto a palette, applying the requested dithering.
pub fn apply_palette(image: &RgbImage, palette: &[[u8; 3]], dither: Dither) -> RgbImage {
    apply_palette_ex(image, palette, dither, 1.0, QuantMetric::Redmean)
}

/// Extended palette application with dither strength and distance metric (including Oklab).
pub fn apply_palette_ex(
    image: &RgbImage,
    palette: &[[u8; 3]],
    dither: Dither,
    dither_strength: f32,
    metric: QuantMetric,
) -> RgbImage {
    if palette.is_empty() {
        return image.clone();
    }
    let (width, height) = image.dimensions();
    let palette_lab: Vec<Oklab> = if metric == QuantMetric::Oklab {
        palette.iter().map(|&c| rgb_to_oklab(c)).collect()
    } else {
        Vec::new()
    };
    let strength = dither_strength.clamp(0.0, 2.0);
    if strength <= 0.0 || dither == Dither::None {
        let mut out = RgbImage::new(width, height);
        let mut cache: HashMap<Rgb, [u8; 3]> = HashMap::new();
        for (x, y, pixel) in image.enumerate_pixels() {
            let color = pixel.0;
            let mapped = *cache.entry(color).or_insert_with(|| {
                let index = nearest_with_metric(
                    palette,
                    &palette_lab,
                    [color[0] as f32, color[1] as f32, color[2] as f32],
                    metric,
                );
                palette[index]
            });
            out.put_pixel(x, y, image::Rgb(mapped));
        }
        return out;
    }

    match dither {
        Dither::None => unreachable!(),
        Dither::Bayer2 | Dither::Bayer4 | Dither::Ordered | Dither::BlueNoise => {
            let mut out = RgbImage::new(width, height);
            let spread = 255.0 * 0.35 * strength;
            for (x, y, pixel) in image.enumerate_pixels() {
                let color = pixel.0;
                let threshold = match dither {
                    Dither::Bayer2 => BAYER_2X2[(y % 2) as usize][(x % 2) as usize] / 4.0,
                    Dither::Bayer4 => BAYER_4X4[(y % 4) as usize][(x % 4) as usize] / 16.0,
                    Dither::Ordered => BAYER_8X8[(y % 8) as usize][(x % 8) as usize] / 64.0,
                    Dither::BlueNoise => blue_noise_threshold(x, y),
                    _ => 0.5,
                };
                let delta = (threshold - 0.5) * spread;
                let adjusted = [
                    (color[0] as f32 + delta).clamp(0.0, 255.0),
                    (color[1] as f32 + delta).clamp(0.0, 255.0),
                    (color[2] as f32 + delta).clamp(0.0, 255.0),
                ];
                let index = nearest_with_metric(palette, &palette_lab, adjusted, metric);
                out.put_pixel(x, y, image::Rgb(palette[index]));
            }
            out
        }
        Dither::Floydsteinberg => {
            const KERNEL: &[(isize, isize, f32)] = &[
                (1, 0, 7.0),
                (-1, 1, 3.0),
                (0, 1, 5.0),
                (1, 1, 1.0),
            ];
            apply_error_diffusion(image, palette, &palette_lab, KERNEL, 16.0, strength, metric)
        }
        Dither::Atkinson => {
            // Classic Macintosh Atkinson dithering (divides by 8, discards 2/8 for crisp contrast).
            const KERNEL: &[(isize, isize, f32)] = &[
                (1, 0, 1.0),
                (2, 0, 1.0),
                (-1, 1, 1.0),
                (0, 1, 1.0),
                (1, 1, 1.0),
                (0, 2, 1.0),
            ];
            apply_error_diffusion(image, palette, &palette_lab, KERNEL, 8.0, strength, metric)
        }
        Dither::Stucki => {
            const KERNEL: &[(isize, isize, f32)] = &[
                (1, 0, 8.0),
                (2, 0, 4.0),
                (-2, 1, 2.0),
                (-1, 1, 4.0),
                (0, 1, 8.0),
                (1, 1, 4.0),
                (2, 1, 2.0),
                (-2, 2, 1.0),
                (-1, 2, 2.0),
                (0, 2, 4.0),
                (1, 2, 2.0),
                (2, 2, 1.0),
            ];
            apply_error_diffusion(image, palette, &palette_lab, KERNEL, 42.0, strength, metric)
        }
        Dither::JarvisJudiceNinke => {
            const KERNEL: &[(isize, isize, f32)] = &[
                (1, 0, 7.0),
                (2, 0, 5.0),
                (-2, 1, 3.0),
                (-1, 1, 5.0),
                (0, 1, 7.0),
                (1, 1, 5.0),
                (2, 1, 3.0),
                (-2, 2, 1.0),
                (-1, 2, 3.0),
                (0, 2, 5.0),
                (1, 2, 3.0),
                (2, 2, 1.0),
            ];
            apply_error_diffusion(image, palette, &palette_lab, KERNEL, 48.0, strength, metric)
        }
    }
}

/// Quantize an `RgbaImage` onto an RGB palette while preserving transparent pixels.
pub fn apply_palette_rgba(
    image: &RgbaImage,
    palette: &[[u8; 3]],
    dither: Dither,
    dither_strength: f32,
    metric: QuantMetric,
) -> RgbaImage {
    let (w, h) = image.dimensions();
    let rgb = RgbImage::from_fn(w, h, |x, y| {
        let p = image.get_pixel(x, y).0;
        image::Rgb([p[0], p[1], p[2]])
    });
    let quantized = apply_palette_ex(&rgb, palette, dither, dither_strength, metric);
    RgbaImage::from_fn(w, h, |x, y| {
        let a = image.get_pixel(x, y)[3];
        if a == 0 {
            Rgba([0, 0, 0, 0])
        } else {
            let p = quantized.get_pixel(x, y).0;
            Rgba([p[0], p[1], p[2], a])
        }
    })
}

/// Count unique colors in an `RgbImage`.
pub fn color_count(image: &RgbImage) -> usize {
    let mut set = std::collections::HashSet::new();
    for p in image.pixels() {
        set.insert(p.0);
    }
    set.len()
}

/// Count unique visible colors (alpha > 0) in an `RgbaImage`.
pub fn color_count_rgba(image: &RgbaImage) -> usize {
    let mut set = std::collections::HashSet::new();
    for p in image.pixels() {
        if p[3] > 0 {
            set.insert([p[0], p[1], p[2], p[3]]);
        }
    }
    set.len()
}

/// Quantize an image, selecting the palette with the requested algorithm.
pub fn quantize_image(
    image: &RgbImage,
    colors: usize,
    dither: Dither,
    custom_palette: Option<&[[u8; 3]]>,
    method: QuantMethod,
) -> RgbImage {
    quantize_image_ex(image, colors, dither, 1.0, QuantMetric::Redmean, custom_palette, method)
}

/// Extended image quantization with dither strength and color distance metric.
pub fn quantize_image_ex(
    image: &RgbImage,
    colors: usize,
    dither: Dither,
    dither_strength: f32,
    metric: QuantMetric,
    custom_palette: Option<&[[u8; 3]]>,
    method: QuantMethod,
) -> RgbImage {
    let target = colors.clamp(2, 256);
    if let Some(palette) = custom_palette {
        if palette.is_empty() {
            return image.clone();
        }
        return apply_palette_ex(image, palette, dither, dither_strength, metric);
    }
    let palette = match method {
        QuantMethod::SmartMostUsed | QuantMethod::Auto => smart_most_used(image, target),
        QuantMethod::MostUsed => most_used(image, target, 30.0),
        QuantMethod::Median => median_cut(image, target),
        QuantMethod::Octree => octree(image, target),
    };
    if palette.is_empty() {
        return image.clone();
    }
    apply_palette_ex(image, &palette, dither, dither_strength, metric)
}

/// Render a small preview of a palette (used for the preset thumbnails).
pub fn palette_swatch(palette: &[[u8; 3]], width: u32, height: u32) -> RgbImage {
    let mut out = RgbImage::new(width, height);
    if palette.is_empty() {
        return out;
    }
    let per_row = palette.len().min(16).max(1) as u32;
    let cell_w = (width / per_row).max(1);
    let cell_h = (height / ((palette.len() as u32).div_ceil(per_row)).max(1)).max(1);
    for (index, color) in palette.iter().enumerate() {
        let cx = (index as u32 % per_row) * cell_w;
        let cy = (index as u32 / per_row) * cell_h;
        for y in cy..(cy + cell_h).min(height) {
            for x in cx..(cx + cell_w).min(width) {
                out.put_pixel(x, y, image::Rgb(*color));
            }
        }
    }
    out
}

/// Helper used by the tests: the palette a quantizer would choose.
pub fn palette_for(image: &RgbImage, colors: usize, method: QuantMethod) -> Vec<Rgb> {
    match method {
        QuantMethod::SmartMostUsed | QuantMethod::Auto => smart_most_used(image, colors),
        QuantMethod::MostUsed => most_used(image, colors, 30.0),
        QuantMethod::Median => median_cut(image, colors),
        QuantMethod::Octree => octree(image, colors),
    }
}

