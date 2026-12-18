//! Irregular pixels: non-grid mosaic with detail-adaptive variable pixel sizes
//! and complex geometric / organic tiling modes.
//!
//! Supports minimum pixel sizes down to 1 px in high-detail areas while keeping
//! broad, smooth regions coarse, across seven distinct adaptive modes:
//! Voronoi Polygons, Adaptive Blocks, Adaptive Triangles, Adaptive Hexagons,
//! Diamond Facets, Crystal Shards, and Adaptive Bubbles.

use image::RgbImage;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;

/// Shape / tiling strategy for irregular pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrregularMode {
    /// Organic gridless polygon cells (exact L2 Voronoi).
    Voronoi,
    /// Detail-adaptive rectangles with jittered off-grid splits.
    Blocks,
    /// Asymmetric adaptive triangles generated from off-grid cells.
    Triangles,
    /// Multi-scale adaptive honeycomb hexagons.
    Hexagons,
    /// Stepped / angled cells (exact L1 Manhattan Voronoi).
    Diamond,
    /// Elongated, rotated crystalline Voronoi shards.
    Crystals,
    /// Multi-scale packed circular bubble pixels.
    Circles,
}

impl IrregularMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "blocks" => Self::Blocks,
            "triangles" => Self::Triangles,
            "hexagons" => Self::Hexagons,
            "diamond" => Self::Diamond,
            "crystals" => Self::Crystals,
            "circles" => Self::Circles,
            _ => Self::Voronoi,
        }
    }
}

/// Parameters controlling irregular pixelation.
#[derive(Clone, Debug, PartialEq)]
pub struct IrregularPixelsConfig {
    pub mode: IrregularMode,
    pub min_size: u32,
    pub max_size: u32,
    pub detail: f32,
    pub jitter: f32,
    pub randomness: f32,
    pub outline: f32,
    pub angle: f32,
    pub stretch: f32,
    pub edge_boost: f32,
    pub seed: u32,
}

impl Default for IrregularPixelsConfig {
    fn default() -> Self {
        Self {
            mode: IrregularMode::Voronoi,
            min_size: 4,
            max_size: 48,
            detail: 0.65,
            jitter: 0.75,
            randomness: 0.25,
            outline: 0.0,
            angle: 25.0,
            stretch: 2.2,
            edge_boost: 0.5,
            seed: 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl Rect {
    #[inline]
    fn width(self) -> u32 {
        self.x1 - self.x0
    }

    #[inline]
    fn height(self) -> u32 {
        self.y1 - self.y0
    }
}

/// Summed-area tables for O(1) region mean, variance, and edge density queries.
struct IntegralTables {
    stride: usize,
    sum_r: Vec<u64>,
    sum_g: Vec<u64>,
    sum_b: Vec<u64>,
    sum_sq: Vec<u64>,
    sum_edge: Vec<u64>,
}

impl IntegralTables {
    fn build(image: &RgbImage) -> Self {
        let (width, height) = image.dimensions();
        let w = width as usize;
        let h = height as usize;
        let stride = w + 1;
        let len = stride * (h + 1);
        let mut sum_r = vec![0u64; len];
        let mut sum_g = vec![0u64; len];
        let mut sum_b = vec![0u64; len];
        let mut sum_sq = vec![0u64; len];
        let mut sum_edge = vec![0u64; len];
        let raw = image.as_raw();

        for y in 0..h {
            let mut row_r = 0u64;
            let mut row_g = 0u64;
            let mut row_b = 0u64;
            let mut row_sq = 0u64;
            let mut row_edge = 0u64;
            let row_off = (y + 1) * stride;
            let prev_off = y * stride;

            for x in 0..w {
                let idx = (y * w + x) * 3;
                let r = raw[idx] as u64;
                let g = raw[idx + 1] as u64;
                let b = raw[idx + 2] as u64;

                let left_idx = if x > 0 { (y * w + x - 1) * 3 } else { idx };
                let up_idx = if y > 0 { ((y - 1) * w + x) * 3 } else { idx };
                let gx = (raw[idx] as i32 - raw[left_idx] as i32).abs()
                    + (raw[idx + 1] as i32 - raw[left_idx + 1] as i32).abs()
                    + (raw[idx + 2] as i32 - raw[left_idx + 2] as i32).abs();
                let gy = (raw[idx] as i32 - raw[up_idx] as i32).abs()
                    + (raw[idx + 1] as i32 - raw[up_idx + 1] as i32).abs()
                    + (raw[idx + 2] as i32 - raw[up_idx + 2] as i32).abs();
                // Ignore subtle sensor noise (< 12) so smooth areas stay large.
                let edge = ((gx + gy) / 3 - 12).max(0) as u64;

                row_r += r;
                row_g += g;
                row_b += b;
                row_sq += r * r + g * g + b * b;
                row_edge += edge;

                let dst = row_off + x + 1;
                let above = prev_off + x + 1;
                sum_r[dst] = sum_r[above] + row_r;
                sum_g[dst] = sum_g[above] + row_g;
                sum_b[dst] = sum_b[above] + row_b;
                sum_sq[dst] = sum_sq[above] + row_sq;
                sum_edge[dst] = sum_edge[above] + row_edge;
            }
        }

        Self {
            stride,
            sum_r,
            sum_g,
            sum_b,
            sum_sq,
            sum_edge,
        }
    }

    #[inline]
    fn query(&self, table: &[u64], rect: Rect) -> u64 {
        let s = self.stride;
        let x0 = rect.x0 as usize;
        let y0 = rect.y0 as usize;
        let x1 = rect.x1 as usize;
        let y1 = rect.y1 as usize;
        table[y1 * s + x1] + table[y0 * s + x0] - table[y0 * s + x1] - table[y1 * s + x0]
    }

    #[inline]
    fn mean_rgb(&self, rect: Rect) -> [u8; 3] {
        let area = (rect.width() as u64 * rect.height() as u64).max(1);
        let r = (self.query(&self.sum_r, rect) + area / 2) / area;
        let g = (self.query(&self.sum_g, rect) + area / 2) / area;
        let b = (self.query(&self.sum_b, rect) + area / 2) / area;
        [r.min(255) as u8, g.min(255) as u8, b.min(255) as u8]
    }

    /// Normalised local detail score combining RGB standard deviation and edge energy.
    #[inline]
    fn detail_score(&self, rect: Rect, edge_boost: f64) -> f64 {
        let w = rect.width() as f64;
        let h = rect.height() as f64;
        let area = (w * h).max(1.0);
        let sr = self.query(&self.sum_r, rect) as f64;
        let sg = self.query(&self.sum_g, rect) as f64;
        let sb = self.query(&self.sum_b, rect) as f64;
        let ssq = self.query(&self.sum_sq, rect) as f64;
        let se = self.query(&self.sum_edge, rect) as f64;

        let mean_sq_sum = (sr * sr + sg * sg + sb * sb) / (area * area);
        let var_sum = (ssq / area - mean_sq_sum).max(0.0);
        let color_std = (var_sum / 3.0).sqrt() / 255.0;

        let edge_weight = 0.25 + edge_boost * 0.90;
        let edge_score = (se / ((w + h) * 255.0)).min(1.0);
        color_std.max(edge_score * edge_weight)
    }
}

#[inline]
fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[inline]
fn pick_split(len: u32, min_child: u32, jitter: f32, rng: &mut ChaCha8Rng) -> u32 {
    if len <= 1 {
        return 0;
    }
    let min_c = min_child.clamp(1, len / 2);
    let max_c = len - min_c;
    if min_c >= max_c || jitter <= 0.0 {
        return len / 2;
    }
    let mid = len as f32 * 0.5;
    let max_dev = (mid - min_c as f32).min(len as f32 * 0.28) * jitter.clamp(0.0, 1.0);
    let offset = rng.gen_range(-max_dev..=max_dev);
    (mid + offset).round().clamp(min_c as f32, max_c as f32) as u32
}

struct SubdivisionCtx<'a> {
    tables: &'a IntegralTables,
    min_size: u32,
    max_size: u32,
    detail_threshold: f64,
    edge_boost: f64,
    jitter: f32,
    randomness: f32,
    leaves: Vec<Rect>,
}

impl<'a> SubdivisionCtx<'a> {
    fn subdivide(&mut self, rect: Rect, path_hash: u64) {
        let w = rect.width();
        let h = rect.height();
        if w == 0 || h == 0 {
            return;
        }

        let mut rng = ChaCha8Rng::seed_from_u64(path_hash);
        let force_x = w > self.max_size;
        let force_y = h > self.max_size;

        if force_x || force_y {
            let split_x = force_x || (w >= self.min_size * 2 && w * 2 > h * 3);
            let split_y = force_y || (h >= self.min_size * 2 && h * 2 > w * 3);
            self.split_rect(rect, split_x, split_y, 1, path_hash, &mut rng);
            return;
        }

        let can_x = w >= self.min_size * 2;
        let can_y = h >= self.min_size * 2;
        if !can_x && !can_y {
            self.leaves.push(rect);
            return;
        }

        let detail_hit = self.detail_threshold.is_finite()
            && self.tables.detail_score(rect, self.edge_boost) > self.detail_threshold;

        let size_ratio = ((w.max(h) as f32 - self.min_size as f32)
            / (self.max_size.saturating_sub(self.min_size).max(1) as f32))
            .clamp(0.0, 1.0);
        let random_prob = self.randomness.clamp(0.0, 1.0) * 0.42 * (0.25 + 0.75 * size_ratio);
        let random_hit = random_prob > 0.0 && rng.gen::<f32>() < random_prob;

        if !detail_hit && !random_hit {
            self.leaves.push(rect);
            return;
        }

        let split_x = can_x && (!can_y || w * 3 >= h * 2);
        let split_y = can_y && (!can_x || h * 3 >= w * 2);
        self.split_rect(rect, split_x, split_y, self.min_size, path_hash, &mut rng);
    }

    fn split_rect(
        &mut self,
        rect: Rect,
        split_x: bool,
        split_y: bool,
        min_child: u32,
        path_hash: u64,
        rng: &mut ChaCha8Rng,
    ) {
        let w = rect.width();
        let h = rect.height();
        let dx = if split_x && w >= 2 {
            pick_split(w, min_child, self.jitter, rng)
        } else {
            0
        };
        let dy = if split_y && h >= 2 {
            pick_split(h, min_child, self.jitter, rng)
        } else {
            0
        };

        let children: [Option<Rect>; 4] = match (dx > 0 && dx < w, dy > 0 && dy < h) {
            (true, true) => {
                let mx = rect.x0 + dx;
                let my = rect.y0 + dy;
                [
                    Some(Rect { x0: rect.x0, y0: rect.y0, x1: mx, y1: my }),
                    Some(Rect { x0: mx, y0: rect.y0, x1: rect.x1, y1: my }),
                    Some(Rect { x0: rect.x0, y0: my, x1: mx, y1: rect.y1 }),
                    Some(Rect { x0: mx, y0: my, x1: rect.x1, y1: rect.y1 }),
                ]
            }
            (true, false) => {
                let mx = rect.x0 + dx;
                [
                    Some(Rect { x0: rect.x0, y0: rect.y0, x1: mx, y1: rect.y1 }),
                    Some(Rect { x0: mx, y0: rect.y0, x1: rect.x1, y1: rect.y1 }),
                    None,
                    None,
                ]
            }
            (false, true) => {
                let my = rect.y0 + dy;
                [
                    Some(Rect { x0: rect.x0, y0: rect.y0, x1: rect.x1, y1: my }),
                    Some(Rect { x0: rect.x0, y0: my, x1: rect.x1, y1: rect.y1 }),
                    None,
                    None,
                ]
            }
            (false, false) => {
                self.leaves.push(rect);
                return;
            }
        };

        for (idx, child) in children.into_iter().enumerate() {
            if let Some(child_rect) = child {
                let child_hash =
                    mix64(path_hash ^ ((idx as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
                self.subdivide(child_rect, child_hash);
            }
        }
    }
}

/// Apply the irregular pixels effect to `image`.
pub fn irregular_pixels(
    image: &RgbImage,
    config: &IrregularPixelsConfig,
    pipeline_seed: u64,
) -> RgbImage {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }

    let min_size = config.min_size.clamp(1, 256);
    let max_size = config.max_size.clamp(min_size, 512);
    let detail = config.detail.clamp(0.0, 1.0);
    let jitter = config.jitter.clamp(0.0, 1.0);
    let randomness = config.randomness.clamp(0.0, 1.0);
    let outline = config.outline.clamp(0.0, 1.0);
    let angle = config.angle.rem_euclid(360.0);
    let stretch = config.stretch.clamp(1.0, 4.0);
    let edge_boost = config.edge_boost.clamp(0.0, 1.0) as f64;

    let detail_threshold = if detail <= 0.001 {
        f64::INFINITY
    } else {
        0.014 + (1.0 - detail as f64).powf(2.2) * 0.45
    };

    let tables = IntegralTables::build(image);
    let root_seed = mix64(
        pipeline_seed ^ (config.seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15),
    );

    // Multi-scale geometric tilers (Hexagons & Circles) build their own adaptive lattices.
    match config.mode {
        IrregularMode::Hexagons => {
            return render_hexagons(
                image,
                &tables,
                min_size,
                max_size,
                detail_threshold,
                edge_boost,
                jitter,
                randomness,
                outline,
                angle,
                root_seed,
            );
        }
        IrregularMode::Circles => {
            return render_circles(
                image,
                &tables,
                min_size,
                max_size,
                detail_threshold,
                edge_boost,
                jitter,
                randomness,
                outline,
                root_seed,
            );
        }
        _ => {}
    }

    let mut ctx = SubdivisionCtx {
        tables: &tables,
        min_size,
        max_size,
        detail_threshold,
        edge_boost,
        jitter,
        randomness,
        leaves: Vec::new(),
    };
    ctx.subdivide(
        Rect {
            x0: 0,
            y0: 0,
            x1: width,
            y1: height,
        },
        root_seed,
    );

    let leaves = ctx.leaves;
    if leaves.is_empty() {
        return image.clone();
    }

    match config.mode {
        IrregularMode::Blocks => render_blocks(width, height, &tables, &leaves, outline),
        IrregularMode::Triangles => render_triangles(image, &leaves, jitter, outline, root_seed),
        IrregularMode::Crystals => {
            render_crystals(image, &leaves, jitter, outline, angle, stretch, root_seed)
        }
        IrregularMode::Voronoi | IrregularMode::Diamond => {
            render_voronoi(image, &leaves, config.mode, jitter, outline, root_seed)
        }
        IrregularMode::Hexagons | IrregularMode::Circles => unreachable!(),
    }
}

fn render_blocks(
    width: u32,
    height: u32,
    tables: &IntegralTables,
    leaves: &[Rect],
    outline: f32,
) -> RgbImage {
    if outline <= 0.0 {
        let mut out = RgbImage::new(width, height);
        let w = width as usize;
        let raw = out.as_mut();
        for rect in leaves {
            let color = tables.mean_rgb(*rect);
            for y in rect.y0 as usize..rect.y1 as usize {
                let row = &mut raw[y * w * 3..(y + 1) * w * 3];
                for x in rect.x0 as usize..rect.x1 as usize {
                    row[x * 3] = color[0];
                    row[x * 3 + 1] = color[1];
                    row[x * 3 + 2] = color[2];
                }
            }
        }
        return out;
    }

    let w = width as usize;
    let h = height as usize;
    let mut cell_ids = vec![0u32; w * h];
    let mut colors = Vec::with_capacity(leaves.len());
    for (id, rect) in leaves.iter().enumerate() {
        colors.push(tables.mean_rgb(*rect));
        let id_u32 = id as u32;
        for y in rect.y0 as usize..rect.y1 as usize {
            let row = &mut cell_ids[y * w..(y + 1) * w];
            row[rect.x0 as usize..rect.x1 as usize].fill(id_u32);
        }
    }
    paint_cells(width, height, &cell_ids, &colors, outline)
}

fn render_triangles(
    image: &RgbImage,
    leaves: &[Rect],
    jitter: f32,
    outline: f32,
    seed: u64,
) -> RgbImage {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;
    let mut cell_ids = vec![0u32; w * h];
    let mut next_id = 0u32;

    for (idx, &rect) in leaves.iter().enumerate() {
        let rw = rect.width();
        let rh = rect.height();
        if rw * rh <= 2 {
            let id = next_id;
            next_id += 1;
            for y in rect.y0 as usize..rect.y1 as usize {
                cell_ids[y * w + rect.x0 as usize..y * w + rect.x1 as usize].fill(id);
            }
            continue;
        }

        let mut rng = ChaCha8Rng::seed_from_u64(
            mix64(seed ^ ((idx as u64 + 1).wrapping_mul(0xbf58_476d_1ce4_e5b9))),
        );

        if rw < 3 || rh < 3 {
            // Split narrow strip along a diagonal into 2 triangles.
            let id0 = next_id;
            let id1 = next_id + 1;
            next_id += 2;
            let slash = rng.gen_bool(0.5);
            let x0 = rect.x0 as f32;
            let y0 = rect.y0 as f32;
            let rwf = rw as f32;
            let rhf = rh as f32;
            for y in rect.y0..rect.y1 {
                let fy = (y as f32 + 0.5 - y0) / rhf;
                let row = &mut cell_ids[y as usize * w..];
                for x in rect.x0..rect.x1 {
                    let fx = (x as f32 + 0.5 - x0) / rwf;
                    let first = if slash { fx + fy <= 1.0 } else { fx <= fy };
                    row[x as usize] = if first { id0 } else { id1 };
                }
            }
            continue;
        }

        // Split rectangle into 4 asymmetrical triangles meeting at a jittered interior point P.
        let id_top = next_id;
        let id_right = next_id + 1;
        let id_bottom = next_id + 2;
        let id_left = next_id + 3;
        next_id += 4;

        let x0 = rect.x0 as f32;
        let y0 = rect.y0 as f32;
        let x1 = rect.x1 as f32;
        let y1 = rect.y1 as f32;
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let jx = (rw as f32 * 0.34 * jitter).max(0.0);
        let jy = (rh as f32 * 0.34 * jitter).max(0.0);
        let px = cx + if jx > 0.0 { rng.gen_range(-jx..=jx) } else { 0.0 };
        let py = cy + if jy > 0.0 { rng.gen_range(-jy..=jy) } else { 0.0 };

        let v_tl = (x0 - px, y0 - py);
        let v_tr = (x1 - px, y0 - py);
        let v_br = (x1 - px, y1 - py);
        let v_bl = (x0 - px, y1 - py);

        #[inline]
        fn cross(a: (f32, f32), b: (f32, f32)) -> f32 {
            a.0 * b.1 - a.1 * b.0
        }

        for y in rect.y0..rect.y1 {
            let dy = y as f32 + 0.5 - py;
            let row = &mut cell_ids[y as usize * w..];
            for x in rect.x0..rect.x1 {
                let d = (x as f32 + 0.5 - px, dy);
                let id = if cross(v_tl, d) >= 0.0 && cross(d, v_tr) >= 0.0 {
                    id_top
                } else if cross(v_tr, d) >= 0.0 && cross(d, v_br) >= 0.0 {
                    id_right
                } else if cross(v_br, d) >= 0.0 && cross(d, v_bl) >= 0.0 {
                    id_bottom
                } else {
                    id_left
                };
                row[x as usize] = id;
            }
        }
    }

    let colors = average_cell_colors(image, &cell_ids, next_id as usize);
    paint_cells(width, height, &cell_ids, &colors, outline)
}

#[allow(clippy::too_many_arguments)]
fn render_hexagons(
    image: &RgbImage,
    tables: &IntegralTables,
    min_size: u32,
    max_size: u32,
    detail_threshold: f64,
    edge_boost: f64,
    jitter: f32,
    randomness: f32,
    outline: f32,
    angle_deg: f32,
    seed: u64,
) -> RgbImage {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;
    const UNASSIGNED: u32 = u32::MAX;
    let mut cell_ids = vec![UNASSIGNED; w * h];
    let mut next_id = 0u32;

    let min_r = (min_size as f32 * 0.58).max(0.8);
    let max_r = (max_size as f32 * 0.58).max(min_r);
    let mut radii = Vec::new();
    let mut r = max_r;
    while r > min_r * 1.35 {
        radii.push(r);
        r *= 0.55;
    }
    radii.push(min_r);

    let rad = angle_deg.to_radians();
    let (sin_a, cos_a) = (rad.sin(), rad.cos());
    let cx_img = width as f32 * 0.5;
    let cy_img = height as f32 * 0.5;
    let diag = ((width as f32).powi(2) + (height as f32).powi(2)).sqrt() * 0.5 + max_r * 2.0;

    for (level, &radius) in radii.iter().enumerate() {
        let is_finest = level + 1 == radii.len();
        let step_x = 1.732_050_8 * radius;
        let step_y = 1.5 * radius;
        let cols = (diag * 2.0 / step_x).ceil() as i32 + 2;
        let rows = (diag * 2.0 / step_y).ceil() as i32 + 2;

        for row in -rows..=rows {
            for col in -cols..=cols {
                let lx = (col as f32 + if row.rem_euclid(2) != 0 { 0.5 } else { 0.0 }) * step_x;
                let ly = row as f32 * step_y;
                let mut hx = cx_img + lx * cos_a - ly * sin_a;
                let mut hy = cy_img + lx * sin_a + ly * cos_a;

                let cell_hash = mix64(
                    seed ^ ((level as u64 + 1) << 40)
                        ^ ((row as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
                        ^ (col as i64 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9),
                );
                let mut rng = ChaCha8Rng::seed_from_u64(cell_hash);
                let j_amp = radius * 0.24 * jitter;
                if j_amp > 0.0 {
                    hx += rng.gen_range(-j_amp..=j_amp);
                    hy += rng.gen_range(-j_amp..=j_amp);
                }

                if hx < -radius || hy < -radius || hx > width as f32 + radius || hy > height as f32 + radius {
                    continue;
                }

                let ix = (hx.round() as i32).clamp(0, width as i32 - 1) as usize;
                let iy = (hy.round() as i32).clamp(0, height as i32 - 1) as usize;
                if cell_ids[iy * w + ix] != UNASSIGNED {
                    continue;
                }

                let rx0 = ((hx - radius).floor() as i32).clamp(0, width as i32 - 1) as u32;
                let ry0 = ((hy - radius).floor() as i32).clamp(0, height as i32 - 1) as u32;
                let rx1 = ((hx + radius).ceil() as i32).clamp(rx0 as i32 + 1, width as i32) as u32;
                let ry1 = ((hy + radius).ceil() as i32).clamp(ry0 as i32 + 1, height as i32) as u32;
                let bbox = Rect { x0: rx0, y0: ry0, x1: rx1, y1: ry1 };

                if !is_finest {
                    let detail_hit = detail_threshold.is_finite()
                        && tables.detail_score(bbox, edge_boost) > detail_threshold;
                    let random_hit = randomness > 0.0 && rng.gen::<f32>() < randomness * 0.35;
                    if detail_hit || random_hit {
                        continue;
                    }
                }

                let id = next_id;
                next_id += 1;
                let draw_r = radius * (1.0 + 0.04 * jitter);
                let max_x = draw_r * 0.866_025_4;

                for y in ry0..ry1 {
                    let dy = y as f32 + 0.5 - hy;
                    let row_slice = &mut cell_ids[y as usize * w..];
                    for x in rx0..rx1 {
                        if row_slice[x as usize] != UNASSIGNED {
                            continue;
                        }
                        let dx = x as f32 + 0.5 - hx;
                        let ux = (dx * cos_a + dy * sin_a).abs();
                        let uy = (-dx * sin_a + dy * cos_a).abs();
                        if ux <= max_x && (uy + ux * 0.577_350_26) <= draw_r {
                            row_slice[x as usize] = id;
                        }
                    }
                }
            }
        }
    }

    fill_unassigned_gaps(width, height, &mut cell_ids, &mut next_id, min_size == 1);
    let colors = average_cell_colors(image, &cell_ids, next_id as usize);
    paint_cells(width, height, &cell_ids, &colors, outline)
}

#[allow(clippy::too_many_arguments)]
fn render_circles(
    image: &RgbImage,
    tables: &IntegralTables,
    min_size: u32,
    max_size: u32,
    detail_threshold: f64,
    edge_boost: f64,
    jitter: f32,
    randomness: f32,
    outline: f32,
    seed: u64,
) -> RgbImage {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;
    const UNASSIGNED: u32 = u32::MAX;
    let mut cell_ids = vec![UNASSIGNED; w * h];
    let mut next_id = 0u32;

    let min_r = (min_size as f32 * 0.5).max(0.6);
    let max_r = (max_size as f32 * 0.5).max(min_r);
    let mut radii = Vec::new();
    let mut r = max_r;
    while r > min_r * 1.35 {
        radii.push(r);
        r *= 0.55;
    }
    radii.push(min_r);

    for (level, &radius) in radii.iter().enumerate() {
        let is_finest = level + 1 == radii.len();
        let step_x = radius * 1.95;
        let step_y = radius * 1.72;
        let rows = (height as f32 / step_y).ceil() as i32 + 2;
        let cols = (width as f32 / step_x).ceil() as i32 + 2;

        for row in -1..=rows {
            for col in -1..=cols {
                let mut cx = (col as f32 + if row.rem_euclid(2) != 0 { 0.5 } else { 0.0 }) * step_x;
                let mut cy = row as f32 * step_y;

                let cell_hash = mix64(
                    seed ^ ((level as u64 + 1) << 40)
                        ^ ((row as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
                        ^ (col as i64 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9),
                );
                let mut rng = ChaCha8Rng::seed_from_u64(cell_hash);
                let j_amp = radius * 0.35 * jitter;
                if j_amp > 0.0 {
                    cx += rng.gen_range(-j_amp..=j_amp);
                    cy += rng.gen_range(-j_amp..=j_amp);
                }

                if cx < -radius || cy < -radius || cx > width as f32 + radius || cy > height as f32 + radius {
                    continue;
                }
                let ix = (cx.round() as i32).clamp(0, width as i32 - 1) as usize;
                let iy = (cy.round() as i32).clamp(0, height as i32 - 1) as usize;
                if cell_ids[iy * w + ix] != UNASSIGNED {
                    continue;
                }

                let rx0 = ((cx - radius).floor() as i32).clamp(0, width as i32 - 1) as u32;
                let ry0 = ((cy - radius).floor() as i32).clamp(0, height as i32 - 1) as u32;
                let rx1 = ((cx + radius).ceil() as i32).clamp(rx0 as i32 + 1, width as i32) as u32;
                let ry1 = ((cy + radius).ceil() as i32).clamp(ry0 as i32 + 1, height as i32) as u32;
                let bbox = Rect { x0: rx0, y0: ry0, x1: rx1, y1: ry1 };

                if !is_finest {
                    let detail_hit = detail_threshold.is_finite()
                        && tables.detail_score(bbox, edge_boost) > detail_threshold;
                    let random_hit = randomness > 0.0 && rng.gen::<f32>() < randomness * 0.35;
                    if detail_hit || random_hit {
                        continue;
                    }
                }

                let id = next_id;
                next_id += 1;
                let r_sq = radius * radius;
                for y in ry0..ry1 {
                    let dy = y as f32 + 0.5 - cy;
                    let row_slice = &mut cell_ids[y as usize * w..];
                    for x in rx0..rx1 {
                        if row_slice[x as usize] != UNASSIGNED {
                            continue;
                        }
                        let dx = x as f32 + 0.5 - cx;
                        if dx * dx + dy * dy <= r_sq {
                            row_slice[x as usize] = id;
                        }
                    }
                }
            }
        }
    }

    // Compute colors for circles, and render interstitial background cleanly.
    let colors = average_cell_colors(image, &cell_ids, next_id as usize);
    let mut out = RgbImage::new(width, height);
    let src = image.as_raw();
    let grout_dim = 1.0 - (0.28 + outline * 0.65).clamp(0.0, 0.95);
    let border_keep = 1.0 - outline * 0.85;

    out.as_mut()
        .par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, out_row)| {
            let id_row = &cell_ids[y * w..(y + 1) * w];
            let next_row = if y + 1 < h {
                Some(&cell_ids[(y + 1) * w..(y + 2) * w])
            } else {
                None
            };
            let src_row = &src[y * w * 3..(y + 1) * w * 3];
            for x in 0..w {
                let cid = id_row[x];
                let color = if cid == UNASSIGNED {
                    [
                        (src_row[x * 3] as f32 * grout_dim).round().clamp(0.0, 255.0) as u8,
                        (src_row[x * 3 + 1] as f32 * grout_dim).round().clamp(0.0, 255.0) as u8,
                        (src_row[x * 3 + 2] as f32 * grout_dim).round().clamp(0.0, 255.0) as u8,
                    ]
                } else {
                    let mut c = colors[cid as usize];
                    if outline > 0.0 {
                        let right_diff = x + 1 < w && id_row[x + 1] != cid;
                        let down_diff = next_row.is_some_and(|nr| nr[x] != cid);
                        if right_diff || down_diff {
                            c = [
                                (c[0] as f32 * border_keep).round().clamp(0.0, 255.0) as u8,
                                (c[1] as f32 * border_keep).round().clamp(0.0, 255.0) as u8,
                                (c[2] as f32 * border_keep).round().clamp(0.0, 255.0) as u8,
                            ];
                        }
                    }
                    c
                };
                out_row[x * 3] = color[0];
                out_row[x * 3 + 1] = color[1];
                out_row[x * 3 + 2] = color[2];
            }
        });
    out
}

fn fill_unassigned_gaps(
    width: u32,
    height: u32,
    cell_ids: &mut [u32],
    next_id: &mut u32,
    pixel_exact: bool,
) {
    let w = width as usize;
    let h = height as usize;
    const UNASSIGNED: u32 = u32::MAX;

    if pixel_exact {
        for slot in cell_ids.iter_mut() {
            if *slot == UNASSIGNED {
                *slot = *next_id;
                *next_id += 1;
            }
        }
        return;
    }

    // Fast 2-pass directional sweep assigns any jittered gap pixels to an adjacent cell.
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if cell_ids[idx] != UNASSIGNED {
                continue;
            }
            if x > 0 && cell_ids[idx - 1] != UNASSIGNED {
                cell_ids[idx] = cell_ids[idx - 1];
            } else if y > 0 && cell_ids[idx - w] != UNASSIGNED {
                cell_ids[idx] = cell_ids[idx - w];
            }
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let idx = y * w + x;
            if cell_ids[idx] != UNASSIGNED {
                continue;
            }
            if x + 1 < w && cell_ids[idx + 1] != UNASSIGNED {
                cell_ids[idx] = cell_ids[idx + 1];
            } else if y + 1 < h && cell_ids[idx + w] != UNASSIGNED {
                cell_ids[idx] = cell_ids[idx + w];
            } else {
                cell_ids[idx] = *next_id;
                *next_id += 1;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct SeedPoint {
    x: u32,
    y: u32,
    id: u32,
}

fn generate_leaf_seeds(leaves: &[Rect], jitter: f32, seed: u64) -> Vec<(u32, u32)> {
    let mut pts = Vec::with_capacity(leaves.len());
    for (idx, rect) in leaves.iter().enumerate() {
        let mut rng = ChaCha8Rng::seed_from_u64(
            mix64(seed ^ ((idx as u64 + 1).wrapping_mul(0xbf58_476d_1ce4_e5b9))),
        );
        let cx = (rect.x0 + rect.x1 - 1) as f32 * 0.5;
        let cy = (rect.y0 + rect.y1 - 1) as f32 * 0.5;
        let rx = (rect.width().saturating_sub(1) as f32) * 0.45 * jitter;
        let ry = (rect.height().saturating_sub(1) as f32) * 0.45 * jitter;
        let sx = (cx + if rx > 0.0 { rng.gen_range(-rx..=rx) } else { 0.0 })
            .round()
            .clamp(rect.x0 as f32, (rect.x1 - 1) as f32) as u32;
        let sy = (cy + if ry > 0.0 { rng.gen_range(-ry..=ry) } else { 0.0 })
            .round()
            .clamp(rect.y0 as f32, (rect.y1 - 1) as f32) as u32;
        pts.push((sx, sy));
    }
    pts
}

fn render_voronoi(
    image: &RgbImage,
    leaves: &[Rect],
    mode: IrregularMode,
    jitter: f32,
    outline: f32,
    seed: u64,
) -> RgbImage {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;

    let raw_pts = generate_leaf_seeds(leaves, jitter, seed);
    let mut occupied = vec![false; w * h];
    let mut seeds = Vec::with_capacity(raw_pts.len());
    for (sx, sy) in raw_pts {
        let flat = sy as usize * w + sx as usize;
        if !occupied[flat] {
            occupied[flat] = true;
            seeds.push(SeedPoint {
                x: sx,
                y: sy,
                id: seeds.len() as u32,
            });
        }
    }

    if seeds.is_empty() {
        return image.clone();
    }

    let cell_ids = compute_voronoi_grid(width, height, &seeds, mode == IrregularMode::Diamond);
    let colors = average_cell_colors(image, &cell_ids, seeds.len());
    paint_cells(width, height, &cell_ids, &colors, outline)
}

fn render_crystals(
    image: &RgbImage,
    leaves: &[Rect],
    jitter: f32,
    outline: f32,
    angle_deg: f32,
    stretch: f32,
    seed: u64,
) -> RgbImage {
    let (width, height) = image.dimensions();
    let w = width as usize;
    let h = height as usize;
    let raw_pts = generate_leaf_seeds(leaves, jitter, seed);
    if raw_pts.is_empty() {
        return image.clone();
    }

    let rad = angle_deg.to_radians();
    let (sin_a, cos_a) = (rad.sin(), rad.cos());
    let s = stretch.clamp(1.0, 4.0).sqrt();
    let mut u_scale = 1.0 / s;
    let mut v_scale = s;

    // Bounding box of transformed image corners.
    let corners = [
        (0.0f32, 0.0f32),
        (width as f32, 0.0f32),
        (0.0f32, height as f32),
        (width as f32, height as f32),
    ];
    let project = |x: f32, y: f32, us: f32, vs: f32| -> (f32, f32) {
        let rx = x * cos_a + y * sin_a;
        let ry = -x * sin_a + y * cos_a;
        (rx * us, ry * vs)
    };

    let mut min_u = f32::INFINITY;
    let mut max_u = f32::NEG_INFINITY;
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &(cx, cy) in &corners {
        let (u, v) = project(cx, cy, u_scale, v_scale);
        min_u = min_u.min(u);
        max_u = max_u.max(u);
        min_v = min_v.min(v);
        max_v = max_v.max(v);
    }

    let mut tw = ((max_u - min_u).ceil() as usize).max(2);
    let mut th = ((max_v - min_v).ceil() as usize).max(2);
    let max_area = (w * h * 2).max(256 * 256);
    if tw * th > max_area {
        let down = (max_area as f32 / (tw * th) as f32).sqrt();
        u_scale *= down;
        v_scale *= down;
        min_u *= down;
        max_u *= down;
        min_v *= down;
        max_v *= down;
        tw = ((max_u - min_u).ceil() as usize).max(2);
        th = ((max_v - min_v).ceil() as usize).max(2);
    }

    let mut occupied = vec![false; tw * th];
    let mut seeds = Vec::with_capacity(raw_pts.len());
    for (sx, sy) in raw_pts {
        let (u, v) = project(sx as f32 + 0.5, sy as f32 + 0.5, u_scale, v_scale);
        let ux = ((u - min_u).floor() as i32).clamp(0, tw as i32 - 1) as u32;
        let vy = ((v - min_v).floor() as i32).clamp(0, th as i32 - 1) as u32;
        let flat = vy as usize * tw + ux as usize;
        if !occupied[flat] {
            occupied[flat] = true;
            seeds.push(SeedPoint {
                x: ux,
                y: vy,
                id: seeds.len() as u32,
            });
        }
    }

    if seeds.is_empty() {
        return image.clone();
    }

    let voronoi_uv = compute_voronoi_grid(tw as u32, th as u32, &seeds, false);
    let mut cell_ids = vec![0u32; w * h];
    cell_ids
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, row)| {
            let yf = y as f32 + 0.5;
            for (x, slot) in row.iter_mut().enumerate() {
                let xf = x as f32 + 0.5;
                let (u, v) = project(xf, yf, u_scale, v_scale);
                let ux = ((u - min_u).floor() as i32).clamp(0, tw as i32 - 1) as usize;
                let vy = ((v - min_v).floor() as i32).clamp(0, th as i32 - 1) as usize;
                *slot = voronoi_uv[vy * tw + ux];
            }
        });

    let colors = average_cell_colors(image, &cell_ids, seeds.len());
    paint_cells(width, height, &cell_ids, &colors, outline)
}

fn compute_voronoi_grid(width: u32, height: u32, seeds: &[SeedPoint], manhattan: bool) -> Vec<u32> {
    let w = width as usize;
    let h = height as usize;

    let mut row_seeds: Vec<Vec<(u32, u32)>> = vec![Vec::new(); h];
    for s in seeds {
        row_seeds[s.y as usize].push((s.x, s.id));
    }
    for row in &mut row_seeds {
        row.sort_unstable_by_key(|&(x, _)| x);
    }

    const INF_DIST: u32 = u32::MAX / 4;
    let mut row_dist = vec![INF_DIST; w * h];
    let mut row_id = vec![u32::MAX; w * h];

    row_dist
        .par_chunks_mut(w)
        .zip(row_id.par_chunks_mut(w))
        .zip(row_seeds.par_iter())
        .for_each(|((dists, ids), s_list)| {
            if s_list.is_empty() {
                return;
            }
            let mut si = 0usize;
            for x in 0..w {
                let xu = x as u32;
                while si + 1 < s_list.len() {
                    let d_cur = xu.abs_diff(s_list[si].0);
                    let d_next = xu.abs_diff(s_list[si + 1].0);
                    if d_next <= d_cur {
                        si += 1;
                    } else {
                        break;
                    }
                }
                dists[x] = xu.abs_diff(s_list[si].0);
                ids[x] = s_list[si].1;
            }
        });

    let mut cell_ids = vec![0u32; w * h];
    if manhattan {
        voronoi_vertical_l1(w, h, &row_dist, &row_id, &mut cell_ids);
    } else {
        voronoi_vertical_l2(w, h, &row_dist, &row_id, &mut cell_ids);
    }
    cell_ids
}

fn average_cell_colors(image: &RgbImage, cell_ids: &[u32], num_cells: usize) -> Vec<[u8; 3]> {
    let mut sum_r = vec![0u32; num_cells];
    let mut sum_g = vec![0u32; num_cells];
    let mut sum_b = vec![0u32; num_cells];
    let mut counts = vec![0u32; num_cells];

    let src = image.as_raw();
    for (idx, &cid) in cell_ids.iter().enumerate() {
        let c = cid as usize;
        if c >= num_cells {
            continue;
        }
        let p = idx * 3;
        sum_r[c] += src[p] as u32;
        sum_g[c] += src[p + 1] as u32;
        sum_b[c] += src[p + 2] as u32;
        counts[c] += 1;
    }

    let mut colors = vec![[0u8; 3]; num_cells];
    for c in 0..num_cells {
        let n = counts[c].max(1);
        colors[c] = [
            ((sum_r[c] + n / 2) / n).min(255) as u8,
            ((sum_g[c] + n / 2) / n).min(255) as u8,
            ((sum_b[c] + n / 2) / n).min(255) as u8,
        ];
    }
    colors
}

/// Exact O(W*H) vertical pass for Euclidean (L2) Voronoi using Felzenszwalb-Huttenlocher
/// 1D parabola lower envelope.
fn voronoi_vertical_l2(
    w: usize,
    h: usize,
    row_dist: &[u32],
    row_id: &[u32],
    cell_ids: &mut [u32],
) {
    let col_winners: Vec<Vec<u32>> = (0..w)
        .into_par_iter()
        .map(|x| {
            let mut v = Vec::with_capacity(h.min(64));
            let mut z = Vec::with_capacity(h.min(64) + 1);

            for q in 0..h {
                let idx = q * w + x;
                if row_id[idx] == u32::MAX {
                    continue;
                }
                let fq = (row_dist[idx] as f64) * (row_dist[idx] as f64);
                let qf = q as f64;
                if v.is_empty() {
                    v.push(q);
                    z.push(f64::NEG_INFINITY);
                    z.push(f64::INFINITY);
                    continue;
                }

                let mut s;
                loop {
                    let vk = *v.last().unwrap();
                    let vkf = vk as f64;
                    let fvk = (row_dist[vk * w + x] as f64) * (row_dist[vk * w + x] as f64);
                    s = ((fq + qf * qf) - (fvk + vkf * vkf)) / (2.0 * qf - 2.0 * vkf);
                    if s <= *z.get(v.len() - 1).unwrap() {
                        v.pop();
                        z.pop();
                        if v.is_empty() {
                            break;
                        }
                    } else {
                        break;
                    }
                }

                if v.is_empty() {
                    v.push(q);
                    z.clear();
                    z.push(f64::NEG_INFINITY);
                    z.push(f64::INFINITY);
                } else {
                    v.push(q);
                    *z.last_mut().unwrap() = s;
                    z.push(f64::INFINITY);
                }
            }

            let mut col = vec![0u32; h];
            let mut k = 0usize;
            for (y, slot) in col.iter_mut().enumerate() {
                let yf = y as f64;
                while z[k + 1] < yf {
                    k += 1;
                }
                let win_r = v[k];
                *slot = row_id[win_r * w + x];
            }
            col
        })
        .collect();

    cell_ids
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row)| {
            for (x, slot) in out_row.iter_mut().enumerate() {
                *slot = col_winners[x][y];
            }
        });
}

/// Exact O(W*H) vertical pass for Manhattan (L1) Voronoi.
fn voronoi_vertical_l1(
    w: usize,
    h: usize,
    row_dist: &[u32],
    row_id: &[u32],
    cell_ids: &mut [u32],
) {
    const INF: u32 = u32::MAX / 2;
    let col_winners: Vec<Vec<u32>> = (0..w)
        .into_par_iter()
        .map(|x| {
            let mut best_d = vec![INF; h];
            let mut best_id = vec![0u32; h];

            let mut cur_d = INF;
            let mut cur_id = 0u32;
            for y in 0..h {
                cur_d = cur_d.saturating_add(1);
                let idx = y * w + x;
                if row_id[idx] != u32::MAX && row_dist[idx] <= cur_d {
                    cur_d = row_dist[idx];
                    cur_id = row_id[idx];
                }
                best_d[y] = cur_d;
                best_id[y] = cur_id;
            }

            cur_d = INF;
            for y in (0..h).rev() {
                cur_d = cur_d.saturating_add(1);
                let idx = y * w + x;
                if row_id[idx] != u32::MAX && row_dist[idx] <= cur_d {
                    cur_d = row_dist[idx];
                    cur_id = row_id[idx];
                }
                if cur_d < best_d[y] {
                    best_d[y] = cur_d;
                    best_id[y] = cur_id;
                }
            }
            best_id
        })
        .collect();

    cell_ids
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(y, out_row)| {
            for (x, slot) in out_row.iter_mut().enumerate() {
                *slot = col_winners[x][y];
            }
        });
}

fn paint_cells(
    width: u32,
    height: u32,
    cell_ids: &[u32],
    colors: &[[u8; 3]],
    outline: f32,
) -> RgbImage {
    let w = width as usize;
    let h = height as usize;
    let mut out = RgbImage::new(width, height);
    let edge_keep = 1.0 - outline * 0.85;

    out.as_mut()
        .par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let id_row = &cell_ids[y * w..(y + 1) * w];
            let next_row = if y + 1 < h {
                Some(&cell_ids[(y + 1) * w..(y + 2) * w])
            } else {
                None
            };
            for x in 0..w {
                let cid = id_row[x];
                let mut color = colors[cid as usize];
                if outline > 0.0 {
                    let right_diff = x + 1 < w && id_row[x + 1] != cid;
                    let down_diff = next_row.is_some_and(|nr| nr[x] != cid);
                    if right_diff || down_diff {
                        color = [
                            (color[0] as f32 * edge_keep).round().clamp(0.0, 255.0) as u8,
                            (color[1] as f32 * edge_keep).round().clamp(0.0, 255.0) as u8,
                            (color[2] as f32 * edge_keep).round().clamp(0.0, 255.0) as u8,
                        ];
                    }
                }
                row[x * 3] = color[0];
                row[x * 3 + 1] = color[1];
                row[x * 3 + 2] = color[2];
            }
        });
    out
}
