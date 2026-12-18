//! Typewriter art: non-grid monospace typographic photo reconstruction.
//!
//! Unlike rigid grid-based ASCII art, characters can be placed freely anywhere
//! in 2D space, follow loose mechanical carriage lines with platen drift, or
//! cluster along contours and tonal masses — layering overlapping overstrikes
//! and ink-weight variations to reconstruct the image.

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

/// How characters are chosen from the user's text / character set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypewriterTextMode {
    /// Match glyph ink coverage to local brightness / edge density.
    Density,
    /// Type the user's phrase sequentially while varying density & overstrikes.
    Phrase,
}

impl TypewriterTextMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "phrase" => Self::Phrase,
            _ => Self::Density,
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

pub const DEFAULT_TYPEWRITER_CHARS: &str = " .:-=+*#%@MW";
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
            text_mode: TypewriterTextMode::Density,
            chars: DEFAULT_TYPEWRITER_CHARS.to_string(),
            size: 16,
            density: 1.0,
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

struct GlyphBank {
    glyphs: Vec<CachedGlyph>,
    /// `density_glyphs[rank][bin] -> glyph_idx`, ordered from lightest to heaviest ink coverage.
    density_glyphs: Vec<Vec<usize>>,
    /// `phrase_glyphs[char_pos][bin] -> glyph_idx`, in the exact order of `chars`.
    phrase_glyphs: Vec<Vec<usize>>,
    angle_bins: usize,
    advance: f32,
    ascent: f32,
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
        let space_gid = primary_font.charmap().map('M');
        let advance = glyph_metrics
            .advance_width(space_gid)
            .max(font_size * 0.5);
        let ascent = metrics.ascent.max(font_size * 0.72);

        let angle_bins = if max_tilt_deg <= 0.5 { 1 } else { 9 };
        let mut context = ScaleContext::new();

        // Deduplicate characters while preserving order for `lookup`.
        let mut unique_chars: Vec<char> = Vec::new();
        let mut char_to_unique: HashMap<char, usize> = HashMap::new();
        for &ch in chars {
            if let std::collections::hash_map::Entry::Vacant(e) = char_to_unique.entry(ch) {
                e.insert(unique_chars.len());
                unique_chars.push(ch);
            }
        }

        let mut glyphs = Vec::with_capacity(unique_chars.len() * angle_bins);
        let mut unique_coverages = Vec::with_capacity(unique_chars.len());
        let mut unique_lookup = vec![vec![0usize; angle_bins]; unique_chars.len()];
        let norm_area = (advance * font_size).max(1.0) * 255.0;

        for (ui, &ch) in unique_chars.iter().enumerate() {
            let (font, gid) = {
                let g = primary_font.charmap().map(ch);
                if g != 0 || ch == ' ' {
                    (primary_font, g)
                } else {
                    (fallback_font, fallback_font.charmap().map(ch))
                }
            };

            let mut zero_cov = 0.0f32;
            for (bin, slot) in unique_lookup[ui].iter_mut().enumerate().take(angle_bins) {
                let angle_deg = if angle_bins == 1 {
                    0.0
                } else {
                    let t = bin as f32 / (angle_bins - 1) as f32 * 2.0 - 1.0;
                    t * max_tilt_deg
                };

                let mut cached = if ch == ' ' || gid == 0 {
                    CachedGlyph {
                        width: 0,
                        height: 0,
                        left: 0,
                        top: 0,
                        data: Vec::new(),
                    }
                } else {
                    let mut scaler = context.builder(font).size(font_size).hint(angle_bins == 1).build();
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

                if bin == angle_bins / 2 || angle_bins == 1 {
                    let sum: u64 = cached.data.iter().map(|&v| v as u64).sum();
                    zero_cov = (sum as f32) / norm_area;
                }
                let idx = glyphs.len();
                *slot = idx;
                let _ = &mut cached;
                glyphs.push(cached);
            }
            unique_coverages.push((ui, zero_cov));
        }

        // Order unique glyphs by ink coverage.
        unique_coverages.sort_by(|a, b| {
            a.1.partial_cmp(&b.1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let density_glyphs: Vec<Vec<usize>> = unique_coverages
            .into_iter()
            .map(|(ui, _)| unique_lookup[ui].clone())
            .collect();

        let phrase_glyphs = chars
            .iter()
            .map(|ch| unique_lookup[char_to_unique[ch]].clone())
            .collect();

        Self {
            glyphs,
            density_glyphs,
            phrase_glyphs,
            angle_bins,
            advance,
            ascent,
        }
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
    let overstrike = config.overstrike.clamp(0.0, 1.0);
    let jitter = config.jitter.clamp(0.0, 1.0);
    let tilt = config.tilt.clamp(0.0, 45.0);
    let ink_wear = config.ink_wear.clamp(0.0, 1.0);

    let raw_chars: Vec<char> = if config.chars.is_empty() {
        DEFAULT_TYPEWRITER_CHARS.chars().collect()
    } else {
        config.chars.chars().collect()
    };

    // Deduplicated char vector for lookup indexing.
    let bank = GlyphBank::build(config.font, &raw_chars, font_size, tilt);

    // Precompute luma and edge maps.
    let w = width as usize;
    let h = height as usize;
    let src = image.as_raw();
    let mut luma_map = vec![0.0f32; w * h];
    let mut sat_map = vec![0.0f32; w * h];
    for i in 0..w * h {
        let p = [src[i * 3], src[i * 3 + 1], src[i * 3 + 2]];
        luma_map[i] = luma(p) / 255.0;
        let max_c = p[0].max(p[1]).max(p[2]) as f32;
        let min_c = p[0].min(p[1]).min(p[2]) as f32;
        sat_map[i] = if max_c > 0.0 {
            (max_c - min_c) / 255.0
        } else {
            0.0
        };
    }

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

    let dark_canvas = config.color_mode.is_dark_canvas();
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
        let l = luma_map[idx];
        let s = sat_map[idx];
        let e = edge_map[idx];
        let rgb = [src[idx * 3], src[idx * 3 + 1], src[idx * 3 + 2]];

        let tone = if dark_canvas {
            l.powf(0.85)
        } else if config.color_mode.uses_photo_color() {
            ((1.0 - l) * 0.8 + s * 0.38).clamp(0.0, 1.0)
        } else {
            (1.0 - l).powf(0.88)
        };
        let need = (tone + e * 0.45).clamp(0.0, 1.0);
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

    let mut choose_glyph = |need: f32,
                            center_align: bool,
                            px: f32,
                            py: f32,
                            rgb: Rgb,
                            rng: &mut ChaCha8Rng| {
        let bin = if bank.angle_bins <= 1 {
            0
        } else {
            rng.gen_range(0..bank.angle_bins)
        };

        let glyph_idx = match config.text_mode {
            TypewriterTextMode::Density => {
                let n = bank.density_glyphs.len();
                let target = (need * (n.saturating_sub(1)) as f32)
                    + rng.gen_range(-0.65..=0.65);
                let pos = (target.round() as isize).clamp(0, n as isize - 1) as usize;
                bank.density_glyphs[pos][bin]
            }
            TypewriterTextMode::Phrase => {
                // Skip pure spaces when advancing in phrase mode unless all chars are spaces.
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
            1.0 - rng.gen_range(0.0..(ink_wear * 0.48))
        } else {
            1.0
        };
        let opacity = if config.text_mode == TypewriterTextMode::Phrase {
            (wear * (0.35 + 0.65 * need)).clamp(0.18, 1.0)
        } else {
            wear.clamp(0.2, 1.0)
        };

        stamps.push(Stamp {
            glyph_idx,
            x: draw_x,
            y: draw_y,
            color: pick_color(rgb),
            opacity,
        });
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
                    if px < -font_size || py < -font_size || px >= width as f32 + font_size || py >= height as f32 + font_size {
                        continue;
                    }
                    let (need, edge, rgb) = sample_at(px, py);
                    if need < 0.08 {
                        continue;
                    }
                    if need < 0.22 && rng.gen::<f32>() > (need / 0.22) {
                        continue;
                    }

                    let max_hits = if overstrike > 0.01 {
                        1 + ((need * (1.0 + edge) * overstrike * 2.4).round() as usize).min(4)
                    } else {
                        1
                    };

                    for hit in 0..max_hits {
                        let (hx, hy) = if hit == 0 {
                            (px, py)
                        } else {
                            let micro = font_size * (0.18 + 0.30 * jitter);
                            (
                                px + rng.gen_range(-micro..=micro),
                                py + rng.gen_range(-micro..=micro),
                            )
                        };
                        let (h_need, _, h_rgb) = if hit == 0 {
                            (need, edge, rgb)
                        } else {
                            sample_at(hx, hy)
                        };
                        choose_glyph(h_need, true, hx, hy, h_rgb, &mut rng);
                    }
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
            let passes = if overstrike > 0.35 && density >= 0.8 { 2 } else { 1 };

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
                        let (need, edge, rgb) = sample_at(x + bank.advance * 0.5, py + font_size * 0.5);

                        if need >= 0.09 && (pass == 0 || need > 0.38 || edge > 0.25) {
                            let strikes = if overstrike > 0.05 && need > 0.45 {
                                1 + ((need - 0.40) * overstrike * 3.0).round() as usize
                            } else {
                                1
                            };
                            for s in 0..strikes.min(3) {
                                let ox = if s == 0 {
                                    x
                                } else {
                                    x + rng.gen_range(-0.28..=0.28) * font_size
                                };
                                let oy = if s == 0 {
                                    py
                                } else {
                                    py + rng.gen_range(-0.22..=0.22) * font_size
                                };
                                choose_glyph(need, false, ox, oy, rgb, &mut rng);
                            }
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
                    if px < -font_size || py < -font_size || px >= width as f32 + font_size || py >= height as f32 + font_size {
                        continue;
                    }
                    let (need, edge, rgb) = sample_at(px, py);
                    let priority = (edge * 1.45 + need * 0.55).clamp(0.0, 1.0);
                    if priority < 0.18 {
                        continue;
                    }
                    if rng.gen::<f32>() > priority.powf(0.8) {
                        continue;
                    }

                    let hits = 1 + ((priority * overstrike * 2.6).round() as usize).min(3);
                    for h_idx in 0..hits {
                        let micro = if h_idx == 0 {
                            0.0
                        } else {
                            font_size * (0.20 + 0.25 * jitter)
                        };
                        let hx = px + rng.gen_range(-micro..=micro);
                        let hy = py + rng.gen_range(-micro..=micro);
                        choose_glyph(priority.max(need), true, hx, hy, rgb, &mut rng);
                    }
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
