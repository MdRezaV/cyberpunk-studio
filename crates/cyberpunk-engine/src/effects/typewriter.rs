//! Typewriter art: non-grid monospace typographic photo reconstruction.
//!
//! Unlike rigid grid-based ASCII art, characters can be placed freely anywhere
//! in 2D space, follow loose mechanical carriage lines with platen drift, or
//! cluster along contours and tonal masses — layering overlapping overstrikes
//! and matching each glyph's 2D spatial shape and directional stroke orientation
//! (`|`, `I`, `!` for verticals, `-`, `_`, `=` for horizontals, `/`, `\` for
//! diagonals, etc.) to reconstruct the image.

use super::{luma, Rgb};
use image::RgbImage;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::OnceLock;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Angle, Format, Transform};
use swash::FontRef;

const EMBEDDED_PIXEL_FONT: &[u8] =
    include_bytes!("../../../cyberpunk-studio/assets/fonts/GeistPixel-Square.ttf");

static TYPEWRITER_FONT_BYTES: OnceLock<Option<Vec<u8>>> = OnceLock::new();
static MONO_FONT_BYTES: OnceLock<Option<Vec<u8>>> = OnceLock::new();

fn load_first_existing(paths: &[&str]) -> Option<Vec<u8>> {
    for path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            if FontRef::from_index(&bytes, 0).is_some() {
                return Some(bytes);
            }
        }
    }
    None
}

fn font_bytes_for(font: TypewriterFont) -> &'static [u8] {
    match font {
        TypewriterFont::Typewriter => TYPEWRITER_FONT_BYTES
            .get_or_init(|| {
                load_first_existing(&[
                    "/usr/share/fonts/gnu-free/FreeMono.otf",
                    "/usr/share/fonts/TTF/FreeMono.otf",
                    "/usr/share/fonts/truetype/freefont/FreeMono.otf",
                    "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
                    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
                ])
            })
            .as_deref()
            .unwrap_or(EMBEDDED_PIXEL_FONT),
        TypewriterFont::Mono => MONO_FONT_BYTES
            .get_or_init(|| {
                load_first_existing(&[
                    "/usr/share/fonts/liberation/LiberationMono-Regular.ttf",
                    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
                    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
                    "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
                ])
            })
            .as_deref()
            .unwrap_or(EMBEDDED_PIXEL_FONT),
        TypewriterFont::Pixel => EMBEDDED_PIXEL_FONT,
    }
}

/// Placement strategy for typewriter characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypewriterLayout {
    /// Free 2D placement with tonal density clustering and overlapping overstrikes.
    Free,
    /// Loose mechanical typewriter lines with baseline drift and irregular kerning.
    Carriage,
    /// Characters concentrated along image edges, contours, and dense shadows.
    Contour,
}

impl TypewriterLayout {
    pub fn parse(value: &str) -> Self {
        match value {
            "carriage" => Self::Carriage,
            "contour" => Self::Contour,
            _ => Self::Free,
        }
    }
}

/// Monospace font family used for glyph rasterization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypewriterFont {
    Typewriter,
    Mono,
    Pixel,
}

impl TypewriterFont {
    pub fn parse(value: &str) -> Self {
        match value {
            "mono" => Self::Mono,
            "pixel" => Self::Pixel,
            _ => Self::Typewriter,
        }
    }
}

/// How characters are chosen from the character set / text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypewriterTextMode {
    /// Structure-aware matching using 2D 4x4 glyph shape + directional stroke orientation.
    Smart,
    /// Match scalar glyph ink coverage to local tone.
    Density,
    /// Type the user's phrase sequentially while varying density & overstrikes.
    Phrase,
}

impl TypewriterTextMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "density" => Self::Density,
            "phrase" => Self::Phrase,
            _ => Self::Smart,
        }
    }
}

/// Paper and ink color mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypewriterColorMode {
    Classic,
    PhotoPaper,
    PhotoDark,
    Inverted,
}

impl TypewriterColorMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "photo_paper" => Self::PhotoPaper,
            "photo_dark" => Self::PhotoDark,
            "inverted" => Self::Inverted,
            _ => Self::Classic,
        }
    }

    fn is_dark_canvas(self) -> bool {
        matches!(self, Self::PhotoDark | Self::Inverted)
    }

    fn uses_photo_color(self) -> bool {
        matches!(self, Self::PhotoPaper | Self::PhotoDark)
    }
}

/// Full printable typewriter character set (space, symbols, digits, A-Z, a-z).
pub const DEFAULT_TYPEWRITER_CHARS: &str =
    " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
pub const DEFAULT_INK_COLOR: Rgb = [30, 26, 24];
pub const DEFAULT_PAPER_COLOR: Rgb = [242, 236, 225];
pub const DEFAULT_DARK_PAPER_COLOR: Rgb = [18, 16, 20];

/// Full configuration for the typewriter art effect.
#[derive(Clone, Debug, PartialEq)]
pub struct TypewriterConfig {
    pub layout: TypewriterLayout,
    pub font: TypewriterFont,
    pub text_mode: TypewriterTextMode,
    pub chars: String,
    pub size: u32,
    pub density: f32,
    pub whitespace: f32,
    pub color_mode: TypewriterColorMode,
    pub overstrike: f32,
    pub jitter: f32,
    pub tilt: f32,
    pub ink_wear: f32,
    pub ink_color: Rgb,
    pub paper_color: Rgb,
    pub seed: u32,
}

impl Default for TypewriterConfig {
    fn default() -> Self {
        Self {
            layout: TypewriterLayout::Free,
            font: TypewriterFont::Typewriter,
            text_mode: TypewriterTextMode::Smart,
            chars: DEFAULT_TYPEWRITER_CHARS.to_string(),
            size: 16,
            density: 1.0,
            whitespace: 0.35,
            color_mode: TypewriterColorMode::Classic,
            overstrike: 0.55,
            jitter: 0.75,
            tilt: 4.0,
            ink_wear: 0.25,
            ink_color: DEFAULT_INK_COLOR,
            paper_color: DEFAULT_PAPER_COLOR,
            seed: 1,
        }
    }
}

struct CachedGlyph {
    width: u32,
    height: u32,
    left: i32,
    top: i32,
    data: Vec<u8>,
}

/// 2D spatial + directional stroke signature for a single character.
#[derive(Clone)]
struct GlyphSignature {
    /// Normalized 4x4 spatial ink footprint within the character cell.
    spatial: [f32; 16],
    /// Normalized directional stroke distribution `[vert, horiz, slash, bslash]`.
    orient: [f32; 4],
    /// Total mean ink coverage `[0..1]`.
    coverage: f32,
    /// Indices into `GlyphBank::glyphs` for each angle bin.
    bins: Vec<usize>,
}

struct GlyphBank {
    glyphs: Vec<CachedGlyph>,
    /// Unique character signatures.
    signatures: Vec<GlyphSignature>,
    /// Indices into `signatures`, ordered from lightest to heaviest ink coverage.
    density_order: Vec<usize>,
    /// `phrase_glyphs[char_pos][bin] -> glyph_idx`, in the exact order of `chars`.
    phrase_glyphs: Vec<Vec<usize>>,
    angle_bins: usize,
    advance: f32,
    ascent: f32,
    cell_height: f32,
}

impl GlyphBank {
    fn build(font_kind: TypewriterFont, chars: &[char], font_size: f32, max_tilt_deg: f32) -> Self {
        let primary_bytes = font_bytes_for(font_kind);
        let primary_font = FontRef::from_index(primary_bytes, 0)
            .or_else(|| FontRef::from_index(EMBEDDED_PIXEL_FONT, 0))
            .expect("embedded pixel font must parse");
        let fallback_font =
            FontRef::from_index(EMBEDDED_PIXEL_FONT, 0).expect("embedded pixel font must parse");

        let metrics = primary_font.metrics(&[]).scale(font_size);
        let glyph_metrics = primary_font.glyph_metrics(&[]).scale(font_size);
        let ref_gid = primary_font.charmap().map('M');
        let advance = glyph_metrics
            .advance_width(ref_gid)
            .max(font_size * 0.55);
        let ascent = metrics.ascent.max(font_size * 0.72);
        let descent = metrics.descent.abs().max(font_size * 0.18);
        let cell_height = (ascent + descent).max(font_size);

        let angle_bins = if max_tilt_deg <= 0.5 { 1 } else { 9 };
        let mut context = ScaleContext::new();

        let mut unique_chars: Vec<char> = Vec::new();
        let mut char_to_unique: HashMap<char, usize> = HashMap::new();
        for &ch in chars {
            if let std::collections::hash_map::Entry::Vacant(e) = char_to_unique.entry(ch) {
                e.insert(unique_chars.len());
                unique_chars.push(ch);
            }
        }

        let mut glyphs = Vec::with_capacity(unique_chars.len() * angle_bins);
        let mut signatures = Vec::with_capacity(unique_chars.len());
        let mut unique_lookup = vec![vec![0usize; angle_bins]; unique_chars.len()];
        let norm_area = (advance * cell_height).max(1.0) * 255.0;

        for (ui, &ch) in unique_chars.iter().enumerate() {
            let (font, gid) = {
                let g = primary_font.charmap().map(ch);
                if g != 0 || ch == ' ' {
                    (primary_font, g)
                } else {
                    (fallback_font, fallback_font.charmap().map(ch))
                }
            };

            let mut upright_idx = 0usize;
            for (bin, slot) in unique_lookup[ui].iter_mut().enumerate().take(angle_bins) {
                let angle_deg = if angle_bins == 1 {
                    0.0
                } else {
                    let t = bin as f32 / (angle_bins - 1) as f32 * 2.0 - 1.0;
                    t * max_tilt_deg
                };

                let cached = if ch == ' ' || gid == 0 {
                    CachedGlyph {
                        width: 0,
                        height: 0,
                        left: 0,
                        top: 0,
                        data: Vec::new(),
                    }
                } else {
                    let mut scaler = context
                        .builder(font)
                        .size(font_size)
                        .hint(angle_bins == 1)
                        .build();
                    let mut renderer = Render::new(&[Source::Outline]);
                    renderer.format(Format::Alpha);
                    if angle_deg.abs() > 0.1 {
                        renderer.transform(Some(Transform::rotation(Angle::from_degrees(angle_deg))));
                    }
                    if let Some(img) = renderer.render(&mut scaler, gid) {
                        CachedGlyph {
                            width: img.placement.width,
                            height: img.placement.height,
                            left: img.placement.left,
                            top: img.placement.top,
                            data: img.data,
                        }
                    } else {
                        CachedGlyph {
                            width: 0,
                            height: 0,
                            left: 0,
                            top: 0,
                            data: Vec::new(),
                        }
                    }
                };

                let idx = glyphs.len();
                *slot = idx;
                if bin == angle_bins / 2 || angle_bins == 1 {
                    upright_idx = idx;
                }
                glyphs.push(cached);
            }

            let sig = compute_glyph_signature(
                &glyphs[upright_idx],
                advance,
                ascent,
                cell_height,
                norm_area,
                unique_lookup[ui].clone(),
            );
            signatures.push(sig);
        }

        let mut density_order: Vec<usize> = (0..signatures.len()).collect();
        density_order.sort_by(|&a, &b| {
            signatures[a]
                .coverage
                .partial_cmp(&signatures[b].coverage)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let phrase_glyphs = chars
            .iter()
            .map(|ch| unique_lookup[char_to_unique[ch]].clone())
            .collect();

        Self {
            glyphs,
            signatures,
            density_order,
            phrase_glyphs,
            angle_bins,
            advance,
            ascent,
            cell_height,
        }
    }

    /// Find the glyph signature that best matches the remaining 4x4 spatial ink
    /// pattern and local edge orientation `(vert, horiz, slash, bslash)`.
    fn best_smart_match(
        &self,
        rem: &[f32; 16],
        orient: [f32; 4],
        anisotropy: f32,
        jitter: f32,
        allow_empty: bool,
        rng: &mut ChaCha8Rng,
    ) -> (usize, [f32; 16]) {
        let orient_weight = 0.35 + anisotropy * 1.15;
        // On smooth isotropic patches, widen tie jitter so visually similar characters
        // mix organically instead of repeating a single letter (like 'O'); on crisp
        // edges keep jitter tiny so directional strokes lock onto contours.
        let flat_mix = (1.0 - (anisotropy * 3.0).clamp(0.0, 1.0)).powf(1.5) * 0.045 + 0.003;
        let noise_span = flat_mix * jitter;
        let has_non_empty = self.signatures.iter().any(|s| s.coverage >= 0.005);

        let mut best_idx = 0usize;
        let mut best_score = f32::INFINITY;

        for (si, sig) in self.signatures.iter().enumerate() {
            if !allow_empty && has_non_empty && sig.coverage < 0.005 {
                continue;
            }
            let mut spatial_err = 0.0f32;
            for i in 0..16 {
                let d = rem[i] - sig.spatial[i];
                // Penalize overfilling bright spaces slightly more than underfilling.
                let w = if sig.spatial[i] > rem[i] { 1.2 } else { 1.0 };
                spatial_err += d * d * w;
            }
            spatial_err /= 16.0;

            let dir_dot = orient[0] * sig.orient[0]
                + orient[1] * sig.orient[1]
                + orient[2] * sig.orient[2]
                + orient[3] * sig.orient[3];
            let dir_err = if anisotropy > 0.12 {
                if sig.coverage >= 0.005 {
                    (1.0 - dir_dot).max(0.0) * orient_weight * 0.20
                } else {
                    orient_weight * 0.25
                }
            } else {
                0.0
            };

            let tie_jitter = if noise_span > 0.0 {
                rng.gen_range(0.0..noise_span)
            } else {
                0.0
            };

            let score = spatial_err + dir_err + tie_jitter;
            if score < best_score {
                best_score = score;
                best_idx = si;
            }
        }

        let matched_spatial = self.signatures[best_idx].spatial;
        (best_idx, matched_spatial)
    }
}

fn compute_glyph_signature(
    g: &CachedGlyph,
    advance: f32,
    ascent: f32,
    cell_height: f32,
    norm_area: f32,
    bins: Vec<usize>,
) -> GlyphSignature {
    let mut spatial = [0.0f32; 16];
    let mut orient = [0.0f32; 4];

    if g.width == 0 || g.height == 0 {
        return GlyphSignature {
            spatial,
            orient,
            coverage: 0.0,
            bins,
        };
    }

    let gw = g.width as usize;
    let gh = g.height as usize;
    let mut sum_alpha = 0u64;
    let cell_area = (advance * cell_height / 16.0).max(1.0) * 255.0;

    for gy in 0..gh {
        let cy = (ascent - g.top as f32 + gy as f32) / cell_height;
        let by = (cy * 4.0).floor().clamp(0.0, 3.0) as usize;
        for gx in 0..gw {
            let a = g.data[gy * gw + gx];
            if a > 0 {
                sum_alpha += a as u64;
                let cx = (g.left as f32 + gx as f32) / advance;
                let bx = (cx * 4.0).floor().clamp(0.0, 3.0) as usize;
                spatial[by * 4 + bx] += a as f32;
            }
        }
    }

    for slot in &mut spatial {
        // Gentle stroke-fill compensation so thin line glyphs match crisp edges.
        *slot = ((*slot / cell_area) * 1.45).clamp(0.0, 1.0);
    }

    // Pad 1px border around glyph alpha to compute directional gradients cleanly.
    let pw = gw + 2;
    let ph = gh + 2;
    let mut pad = vec![0.0f32; pw * ph];
    for gy in 0..gh {
        for gx in 0..gw {
            pad[(gy + 1) * pw + (gx + 1)] = g.data[gy * gw + gx] as f32 / 255.0;
        }
    }

    let mut sum_v = 0.0f32;
    let mut sum_h = 0.0f32;
    let mut sum_s = 0.0f32;
    let mut sum_b = 0.0f32;
    for y in 1..=gh {
        for x in 1..=gw {
            let gx_grad = (pad[y * pw + x + 1] - pad[y * pw + x - 1]).abs();
            let gy_grad = (pad[(y + 1) * pw + x] - pad[(y - 1) * pw + x]).abs();
            let d_slash = (pad[(y + 1) * pw + x + 1] - pad[(y - 1) * pw + x - 1]).abs();
            let d_bslash = (pad[(y - 1) * pw + x + 1] - pad[(y + 1) * pw + x - 1]).abs();
            sum_v += gx_grad;
            sum_h += gy_grad;
            sum_s += d_slash;
            sum_b += d_bslash;
        }
    }

    let norm = (sum_v * sum_v + sum_h * sum_h + sum_s * sum_s + sum_b * sum_b)
        .sqrt()
        .max(1e-5);
    orient = [sum_v / norm, sum_h / norm, sum_s / norm, sum_b / norm];

    GlyphSignature {
        spatial,
        orient,
        coverage: (sum_alpha as f32) / norm_area,
        bins,
    }
}

/// Summed-area tables for O(1) 4x4 patch tone + directional energy queries.
struct PatchTables {
    w: usize,
    h: usize,
    stride: usize,
    sum_tone: Vec<f32>,
    sum_v: Vec<f32>,
    sum_h: Vec<f32>,
    sum_s: Vec<f32>,
    sum_b: Vec<f32>,
}

impl PatchTables {
    fn build(
        width: u32,
        height: u32,
        tone_map: &[f32],
        luma_map: &[f32],
    ) -> Self {
        let w = width as usize;
        let h = height as usize;
        let stride = w + 1;
        let len = stride * (h + 1);
        let mut sum_tone = vec![0.0f32; len];
        let mut sum_v = vec![0.0f32; len];
        let mut sum_h = vec![0.0f32; len];
        let mut sum_s = vec![0.0f32; len];
        let mut sum_b = vec![0.0f32; len];

        for y in 0..h {
            let ym = y.saturating_sub(1);
            let yp = (y + 1).min(h - 1);
            let mut rt = 0.0f32;
            let mut rv = 0.0f32;
            let mut rh = 0.0f32;
            let mut rs = 0.0f32;
            let mut rb = 0.0f32;
            let row_off = (y + 1) * stride;
            let prev_off = y * stride;

            for x in 0..w {
                let xm = x.saturating_sub(1);
                let xp = (x + 1).min(w - 1);

                let gv = (luma_map[y * w + xp] - luma_map[y * w + xm]).abs();
                let gh = (luma_map[yp * w + x] - luma_map[ym * w + x]).abs();
                let gs = (luma_map[yp * w + xp] - luma_map[ym * w + xm]).abs();
                let gb = (luma_map[ym * w + xp] - luma_map[yp * w + xm]).abs();

                let edge = ((gv + gh) * 0.5).clamp(0.0, 1.0);
                let t = (tone_map[y * w + x] + edge * 0.45).clamp(0.0, 1.0);

                rt += t;
                rv += gv;
                rh += gh;
                rs += gs;
                rb += gb;

                let dst = row_off + x + 1;
                let above = prev_off + x + 1;
                sum_tone[dst] = sum_tone[above] + rt;
                sum_v[dst] = sum_v[above] + rv;
                sum_h[dst] = sum_h[above] + rh;
                sum_s[dst] = sum_s[above] + rs;
                sum_b[dst] = sum_b[above] + rb;
            }
        }

        Self {
            w,
            h,
            stride,
            sum_tone,
            sum_v,
            sum_h,
            sum_s,
            sum_b,
        }
    }

    #[inline]
    fn rect_avg(&self, table: &[f32], x0: i32, y0: i32, x1: i32, y1: i32) -> f32 {
        let cx0 = x0.clamp(0, self.w as i32) as usize;
        let cy0 = y0.clamp(0, self.h as i32) as usize;
        let cx1 = x1.clamp(cx0 as i32, self.w as i32) as usize;
        let cy1 = y1.clamp(cy0 as i32, self.h as i32) as usize;
        let area = (cx1 - cx0) * (cy1 - cy0);
        if area == 0 {
            return 0.0;
        }
        let s = self.stride;
        let sum = table[cy1 * s + cx1] + table[cy0 * s + cx0]
            - table[cy0 * s + cx1]
            - table[cy1 * s + cx0];
        (sum / area as f32).max(0.0)
    }

    /// Sample the 4x4 target spatial ink grid and normalized edge orientation
    /// `(vert, horiz, slash, bslash)` + anisotropy over a box `[x0..x1, y0..y1]`.
    fn sample_patch(&self, x0: f32, y0: f32, box_w: f32, box_h: f32) -> ([f32; 16], [f32; 4], f32) {
        let mut spatial = [0.0f32; 16];
        let step_x = (box_w / 4.0).max(1.0);
        let step_y = (box_h / 4.0).max(1.0);
        for by in 0..4 {
            let sy0 = (y0 + by as f32 * step_y).round() as i32;
            let sy1 = (y0 + (by + 1) as f32 * step_y).round().max(sy0 as f32 + 1.0) as i32;
            for bx in 0..4 {
                let sx0 = (x0 + bx as f32 * step_x).round() as i32;
                let sx1 = (x0 + (bx + 1) as f32 * step_x).round().max(sx0 as f32 + 1.0) as i32;
                spatial[by * 4 + bx] = self.rect_avg(&self.sum_tone, sx0, sy0, sx1, sy1);
            }
        }

        let ix0 = x0.round() as i32;
        let iy0 = y0.round() as i32;
        let ix1 = (x0 + box_w).round().max(ix0 as f32 + 1.0) as i32;
        let iy1 = (y0 + box_h).round().max(iy0 as f32 + 1.0) as i32;

        let ev = self.rect_avg(&self.sum_v, ix0, iy0, ix1, iy1);
        let eh = self.rect_avg(&self.sum_h, ix0, iy0, ix1, iy1);
        let es = self.rect_avg(&self.sum_s, ix0, iy0, ix1, iy1);
        let eb = self.rect_avg(&self.sum_b, ix0, iy0, ix1, iy1);

        let norm = (ev * ev + eh * eh + es * es + eb * eb).sqrt();
        if norm <= 1e-4 {
            return (spatial, [0.0; 4], 0.0);
        }
        let dir = [ev / norm, eh / norm, es / norm, eb / norm];
        let max_d = ev.max(eh).max(es).max(eb);
        let min_d = ev.min(eh).min(es).min(eb);
        let anisotropy = ((max_d - min_d) / (max_d + 1e-4)).clamp(0.0, 1.0) * (norm * 2.5).clamp(0.0, 1.0);
        (spatial, dir, anisotropy)
    }
}

#[derive(Clone, Copy)]
struct Stamp {
    glyph_idx: usize,
    x: i32,
    y: i32,
    color: Rgb,
    opacity: f32,
}

/// Render the typewriter art reconstruction of `image`.
pub fn typewriter(image: &RgbImage, config: &TypewriterConfig, pipeline_seed: u64) -> RgbImage {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }

    let font_size = (config.size.clamp(6, 128)) as f32;
    let density = config.density.clamp(0.1, 2.5);
    let whitespace = config.whitespace.clamp(0.0, 1.0);
    let overstrike = config.overstrike.clamp(0.0, 1.0);
    let jitter = config.jitter.clamp(0.0, 1.0);
    let tilt = config.tilt.clamp(0.0, 45.0);
    let ink_wear = config.ink_wear.clamp(0.0, 1.0);

    // Cutoff & smooth sparsity curve so light/flat regions automatically leave clean empty pixels.
    let empty_cutoff = 0.05 + whitespace * 0.48;
    let keep_site = |need: f32, edge: f32, rng: &mut ChaCha8Rng| -> bool {
        let imp = (need * 0.85 + edge * 0.65).clamp(0.0, 1.0);
        if imp < empty_cutoff {
            return false;
        }
        // In smooth low-edge regions, gently thin out characters near the cutoff
        // so empty paper pixels blend naturally with typed text.
        if edge < 0.16 && whitespace > 0.01 {
            let span = (0.18 + whitespace * 0.30).max(0.05);
            let prob = ((imp - empty_cutoff) / span).clamp(0.0, 1.0);
            if rng.gen::<f32>() > prob.powf(0.85) {
                return false;
            }
        }
        true
    };

    let raw_chars: Vec<char> = if config.chars.is_empty() {
        DEFAULT_TYPEWRITER_CHARS.chars().collect()
    } else {
        config.chars.chars().collect()
    };

    let bank = GlyphBank::build(config.font, &raw_chars, font_size, tilt);

    let w = width as usize;
    let h = height as usize;
    let src = image.as_raw();
    let dark_canvas = config.color_mode.is_dark_canvas();
    let uses_photo = config.color_mode.uses_photo_color();

    let mut luma_map = vec![0.0f32; w * h];
    let mut tone_map = vec![0.0f32; w * h];
    for i in 0..w * h {
        let p = [src[i * 3], src[i * 3 + 1], src[i * 3 + 2]];
        let l = luma(p) / 255.0;
        luma_map[i] = l;
        let max_c = p[0].max(p[1]).max(p[2]) as f32;
        let min_c = p[0].min(p[1]).min(p[2]) as f32;
        let sat = if max_c > 0.0 {
            (max_c - min_c) / 255.0
        } else {
            0.0
        };
        tone_map[i] = if dark_canvas {
            l.powf(0.85)
        } else if uses_photo {
            ((1.0 - l) * 0.80 + sat * 0.38).clamp(0.0, 1.0)
        } else {
            (1.0 - l).powf(0.88)
        };
    }

    let tables = PatchTables::build(width, height, &tone_map, &luma_map);
    let mut edge_map = vec![0.0f32; w * h];
    for y in 0..h {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(h - 1);
        for x in 0..w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(w - 1);
            let gx = (luma_map[y * w + xp] - luma_map[y * w + xm]).abs();
            let gy = (luma_map[yp * w + x] - luma_map[ym * w + x]).abs();
            edge_map[y * w + x] = (gx + gy).min(1.0);
        }
    }

    let paper_rgb = if dark_canvas && config.paper_color == DEFAULT_PAPER_COLOR {
        DEFAULT_DARK_PAPER_COLOR
    } else {
        config.paper_color
    };

    let seed = pipeline_seed
        ^ (config.seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ 0x7479_7065_7772_6974;
    let mut rng = ChaCha8Rng::seed_from_u64(seed);

    let mut stamps: Vec<Stamp> = Vec::new();
    let mut phrase_cursor = 0usize;

    let sample_at = |x: f32, y: f32| -> (f32, f32, Rgb) {
        let ix = (x.round() as i32).clamp(0, width as i32 - 1) as usize;
        let iy = (y.round() as i32).clamp(0, height as i32 - 1) as usize;
        let idx = iy * w + ix;
        let e = edge_map[idx];
        let need = (tone_map[idx] + e * 0.45).clamp(0.0, 1.0);
        let rgb = [src[idx * 3], src[idx * 3 + 1], src[idx * 3 + 2]];
        (need, e, rgb)
    };

    let pick_color = |rgb: Rgb| -> Rgb {
        match config.color_mode {
            TypewriterColorMode::Classic => config.ink_color,
            TypewriterColorMode::Inverted => {
                if config.ink_color == DEFAULT_INK_COLOR {
                    [235, 226, 208]
                } else {
                    config.ink_color
                }
            }
            TypewriterColorMode::PhotoPaper => [
                (rgb[0] as f32 * 0.90).round().clamp(0.0, 255.0) as u8,
                (rgb[1] as f32 * 0.90).round().clamp(0.0, 255.0) as u8,
                (rgb[2] as f32 * 0.90).round().clamp(0.0, 255.0) as u8,
            ],
            TypewriterColorMode::PhotoDark => [
                (rgb[0] as f32 * 1.12).round().clamp(0.0, 255.0) as u8,
                (rgb[1] as f32 * 1.12).round().clamp(0.0, 255.0) as u8,
                (rgb[2] as f32 * 1.12).round().clamp(0.0, 255.0) as u8,
            ],
        }
    };

    let mut emit_glyph_idx = |glyph_idx: usize,
                              need: f32,
                              center_align: bool,
                              px: f32,
                              py: f32,
                              rgb: Rgb,
                              rng: &mut ChaCha8Rng| {
        let g = &bank.glyphs[glyph_idx];
        if g.width == 0 || g.height == 0 {
            return;
        }
        let (draw_x, draw_y) = if center_align {
            (
                (px - g.width as f32 * 0.5).round() as i32,
                (py - g.height as f32 * 0.5).round() as i32,
            )
        } else {
            (
                (px + g.left as f32).round() as i32,
                (py + bank.ascent - g.top as f32).round() as i32,
            )
        };
        let wear = if ink_wear > 0.0 {
            1.0 - rng.gen_range(0.0..(ink_wear * 0.45))
        } else {
            1.0
        };
        let opacity = if config.text_mode == TypewriterTextMode::Phrase {
            (wear * (0.35 + 0.65 * need)).clamp(0.18, 1.0)
        } else {
            wear.clamp(0.22, 1.0)
        };
        stamps.push(Stamp {
            glyph_idx,
            x: draw_x,
            y: draw_y,
            color: pick_color(rgb),
            opacity,
        });
    };

    let mut choose_and_stamp_site = |px: f32,
                                     py: f32,
                                     center_align: bool,
                                     max_hits: usize,
                                     need: f32,
                                     rgb: Rgb,
                                     rng: &mut ChaCha8Rng| {
        let (box_x0, box_y0) = if center_align {
            (px - bank.advance * 0.5, py - bank.cell_height * 0.5)
        } else {
            (px, py)
        };
        let (mut rem, orient, anisotropy) =
            tables.sample_patch(box_x0, box_y0, bank.advance, bank.cell_height);

        for hit in 0..max_hits {
            let (hx, hy) = if hit == 0 {
                (px, py)
            } else {
                let micro = font_size * (0.14 + 0.24 * jitter);
                (
                    px + rng.gen_range(-micro..=micro),
                    py + rng.gen_range(-micro..=micro),
                )
            };
            let bin = if bank.angle_bins <= 1 {
                0
            } else if anisotropy > 0.4 && config.text_mode == TypewriterTextMode::Smart {
                // Keep strong edge-aligned characters upright so `|`/`-`/`/`/`\` keep their angle.
                bank.angle_bins / 2
            } else {
                rng.gen_range(0..bank.angle_bins)
            };

            let glyph_idx = match config.text_mode {
                TypewriterTextMode::Smart => {
                    let allow_empty = hit > 0 || (anisotropy < 0.15 && need < empty_cutoff + 0.14);
                    let (sig_idx, matched_spatial) = bank.best_smart_match(
                        &rem,
                        orient,
                        anisotropy,
                        jitter,
                        allow_empty,
                        rng,
                    );
                    if bank.signatures[sig_idx].coverage < 0.005 {
                        break;
                    }
                    for i in 0..16 {
                        rem[i] = (rem[i] - matched_spatial[i] * 0.85).max(0.0);
                    }
                    bank.signatures[sig_idx].bins[bin]
                }
                TypewriterTextMode::Density => {
                    let n = bank.density_order.len();
                    let target = (need * (n.saturating_sub(1)) as f32)
                        + rng.gen_range(-0.65..=0.65);
                    let pos = (target.round() as isize).clamp(0, n as isize - 1) as usize;
                    let sig_idx = bank.density_order[pos];
                    bank.signatures[sig_idx].bins[bin]
                }
                TypewriterTextMode::Phrase => {
                    let mut tries = 0;
                    let mut ci = phrase_cursor % raw_chars.len();
                    while raw_chars[ci] == ' ' && tries < raw_chars.len() {
                        phrase_cursor += 1;
                        ci = phrase_cursor % raw_chars.len();
                        tries += 1;
                    }
                    phrase_cursor += 1;
                    bank.phrase_glyphs[ci][bin]
                }
            };

            let h_rgb = if hit == 0 {
                rgb
            } else {
                sample_at(hx, hy).2
            };
            emit_glyph_idx(glyph_idx, need, center_align, hx, hy, h_rgb, rng);

            if config.text_mode == TypewriterTextMode::Smart {
                let remaining_mean: f32 = rem.iter().sum::<f32>() / 16.0;
                if remaining_mean < 0.09 {
                    break;
                }
            }
        }
    };

    match config.layout {
        TypewriterLayout::Free => {
            let step = (font_size * 0.62 / density.sqrt()).max(2.5);
            let cols = (width as f32 / step).ceil() as usize + 1;
            let rows = (height as f32 / step).ceil() as usize + 1;
            let spread = step * (0.35 + 0.75 * jitter);

            for r in 0..rows {
                for c in 0..cols {
                    let bx = c as f32 * step + step * 0.5;
                    let by = r as f32 * step + step * 0.5;
                    let px = bx + rng.gen_range(-spread..=spread);
                    let py = by + rng.gen_range(-spread..=spread);
                    if px < -font_size
                        || py < -font_size
                        || px >= width as f32 + font_size
                        || py >= height as f32 + font_size
                    {
                        continue;
                    }
                    let (need, edge, rgb) = sample_at(px, py);
                    if !keep_site(need, edge, &mut rng) {
                        continue;
                    }
                    let max_hits = if overstrike > 0.01 {
                        1 + ((need * (1.0 + edge) * overstrike * 2.4).round() as usize).min(4)
                    } else {
                        1
                    };
                    choose_and_stamp_site(px, py, true, max_hits, need, rgb, &mut rng);
                }
            }

            // Shuffle scatter order so overstrikes don't bias top-to-bottom.
            for i in (1..stamps.len()).rev() {
                let j = rng.gen_range(0..=i);
                stamps.swap(i, j);
            }
        }
        TypewriterLayout::Carriage => {
            let line_h = (font_size * 0.92 / density.sqrt().clamp(0.7, 1.5)).max(3.0);
            let passes = if overstrike > 0.35 && density >= 0.8 {
                2
            } else {
                1
            };

            for pass in 0..passes {
                let y_offset = if pass == 0 { 0.0 } else { line_h * 0.48 };
                let mut y = y_offset;
                let mut line_phase = rng.gen_range(0.0..std::f32::consts::TAU);
                while y < height as f32 {
                    let drift_amp = font_size * 0.30 * jitter;
                    let mut x = rng.gen_range(-bank.advance * 0.5..=bank.advance * 0.25);
                    line_phase += rng.gen_range(0.4..1.4);

                    while x < width as f32 {
                        let wave = (x * 0.015 + line_phase).sin() * drift_amp;
                        let key_dy = rng.gen_range(-0.18..=0.18) * font_size * jitter;
                        let py = y + wave + key_dy;
                        let (need, edge, rgb) =
                            sample_at(x + bank.advance * 0.5, py + font_size * 0.5);

                        if keep_site(need, edge, &mut rng)
                            && (pass == 0 || need > empty_cutoff + 0.22 || edge > 0.25)
                        {
                            let strikes = if overstrike > 0.05 && need > 0.45 {
                                (1 + ((need - 0.40) * overstrike * 3.0).round() as usize).min(3)
                            } else {
                                1
                            };
                            choose_and_stamp_site(x, py, false, strikes, need, rgb, &mut rng);
                        }

                        let step_scale = 1.0 + rng.gen_range(-0.26..=0.26) * jitter;
                        x += (bank.advance * step_scale / density.clamp(0.5, 1.8)).max(2.0);
                    }
                    y += line_h;
                }
            }
        }
        TypewriterLayout::Contour => {
            let step = (font_size * 0.55 / density.sqrt()).max(2.0);
            let cols = (width as f32 / step).ceil() as usize + 1;
            let rows = (height as f32 / step).ceil() as usize + 1;
            let spread = step * (0.45 + 0.65 * jitter);

            for r in 0..rows {
                for c in 0..cols {
                    let px = c as f32 * step + rng.gen_range(-spread..=spread);
                    let py = r as f32 * step + rng.gen_range(-spread..=spread);
                    if px < -font_size
                        || py < -font_size
                        || px >= width as f32 + font_size
                        || py >= height as f32 + font_size
                    {
                        continue;
                    }
                    let (need, edge, rgb) = sample_at(px, py);
                    let priority = (edge * 1.45 + need * 0.55).clamp(0.0, 1.0);
                    let contour_cutoff = (0.14 + whitespace * 0.36).clamp(0.10, 0.70);
                    if priority < contour_cutoff || rng.gen::<f32>() > priority.powf(0.85) {
                        continue;
                    }
                    let hits = 1 + ((priority * overstrike * 2.6).round() as usize).min(3);
                    choose_and_stamp_site(px, py, true, hits, priority.max(need), rgb, &mut rng);
                }
            }
        }
    }

    // Fill canvas with paper background (+ subtle tactile paper grain).
    let mut out = RgbImage::new(width, height);
    let grain_amp = ink_wear * 9.0;
    out.as_mut()
        .par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| {
            let mut row_rng = ChaCha8Rng::seed_from_u64(
                seed ^ (y as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9),
            );
            for x in 0..w {
                let g = if grain_amp > 0.1 {
                    row_rng.gen_range(-grain_amp..=grain_amp)
                } else {
                    0.0
                };
                row[x * 3] = (paper_rgb[0] as f32 + g).round().clamp(0.0, 255.0) as u8;
                row[x * 3 + 1] = (paper_rgb[1] as f32 + g).round().clamp(0.0, 255.0) as u8;
                row[x * 3 + 2] = (paper_rgb[2] as f32 + g).round().clamp(0.0, 255.0) as u8;
            }
        });

    // Stamp all glyphs deterministically in parallel horizontal bands.
    let num_bands = rayon::current_num_threads().clamp(1, h.max(1));
    let band_height = h.div_ceil(num_bands).max(1);

    out.as_mut()
        .par_chunks_mut(w * band_height * 3)
        .enumerate()
        .for_each(|(band_idx, band_buf)| {
            let y_start = band_idx * band_height;
            let actual_rows = band_buf.len() / (w * 3);
            let y_end = y_start + actual_rows;

            for stamp in &stamps {
                let glyph = &bank.glyphs[stamp.glyph_idx];
                let gw = glyph.width as i32;
                let gh = glyph.height as i32;
                if gw <= 0 || gh <= 0 {
                    continue;
                }
                if stamp.y + gh <= y_start as i32 || stamp.y >= y_end as i32 {
                    continue;
                }
                if stamp.x + gw <= 0 || stamp.x >= width as i32 {
                    continue;
                }

                let gy0 = (y_start as i32 - stamp.y).max(0);
                let gy1 = (y_end as i32 - stamp.y).min(gh);
                let gx0 = (-stamp.x).max(0);
                let gx1 = (width as i32 - stamp.x).min(gw);

                let ir = stamp.color[0] as f32;
                let ig = stamp.color[1] as f32;
                let ib = stamp.color[2] as f32;
                let scale = stamp.opacity / 255.0;

                for gy in gy0..gy1 {
                    let dy = (stamp.y + gy) as usize - y_start;
                    let row = &mut band_buf[dy * w * 3..(dy + 1) * w * 3];
                    let g_row = &glyph.data[gy as usize * glyph.width as usize..];
                    for gx in gx0..gx1 {
                        let mask = g_row[gx as usize];
                        if mask == 0 {
                            continue;
                        }
                        let a = (mask as f32 * scale).clamp(0.0, 1.0);
                        let inv = 1.0 - a;
                        let dx = (stamp.x + gx) as usize * 3;
                        row[dx] = (row[dx] as f32 * inv + ir * a).round().clamp(0.0, 255.0) as u8;
                        row[dx + 1] =
                            (row[dx + 1] as f32 * inv + ig * a).round().clamp(0.0, 255.0) as u8;
                        row[dx + 2] =
                            (row[dx + 2] as f32 * inv + ib * a).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        });

    out
}
