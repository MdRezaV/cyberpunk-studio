//! The processing pipeline: the fixed order in which the effects run.

use crate::effects::{
    color,
    color_theme::{self, ColorThemeConfig, ThemeDither, ThemeMatchMode, ThemePreset},
    geometry, glow, halftone,
    irregular_pixels::{self, IrregularMode, IrregularPixelsConfig},
    noise, pixel_sort,
    typewriter::{
        self, TypewriterColorMode, TypewriterConfig, TypewriterFont, TypewriterLayout,
        TypewriterTextMode, DEFAULT_INK_COLOR, DEFAULT_PAPER_COLOR, DEFAULT_TYPEWRITER_CHARS,
    },
    Rgb,
};
use crate::params::{parse_palette, parse_hex, StudioState, Value};
use crate::quantize::{quantize_image, Dither, QuantMethod};

/// The concrete, typed parameters the engine consumes.
#[derive(Clone, Debug)]
pub struct EngineParams {
    pub saturation: f32,
    pub posterize: Option<u8>,
    pub pixel_size: u32,
    pub irregular_pixels: Option<IrregularPixelsConfig>,
    pub typewriter: Option<TypewriterConfig>,
    /// Whether the quantization stage runs at all.
    pub quantize_enabled: bool,
    pub colors: usize,
    pub dither: Dither,
    pub quant_method: QuantMethod,
    pub palette: Option<Vec<Rgb>>,
    pub chromatic: i32,
    pub glitch: f32,
    pub noise: f32,
    pub neon_edge: Option<Rgb>,
    pub neon_threshold: u8,
    pub neon_radius: u32,
    pub scanlines: f32,
    pub vignette: f32,
    pub vhs_tracking: f32,
    pub vhs_wave_freq: f64,
    pub halftone: Option<u32>,
    pub halftone_angle: f64,
    pub halftone_grayscale: bool,
    pub bloom: Option<(u8, u32, f32)>,
    pub pixel_sort: Option<(pixel_sort::SortDirection, u8, pixel_sort::SortMask)>,
    pub color_theme: Option<ColorThemeConfig>,
    pub gradient_map: Option<Vec<Rgb>>,
}

fn value_f64(state: &StudioState, key: &str, fallback: f64) -> f64 {
    state
        .effective(key)
        .and_then(|v| v.as_f64())
        .unwrap_or(fallback)
}

fn value_i64(state: &StudioState, key: &str, fallback: i64) -> i64 {
    state
        .effective(key)
        .and_then(|v| v.as_i64())
        .unwrap_or(fallback)
}

fn value_bool(state: &StudioState, key: &str, fallback: bool) -> bool {
    state
        .effective(key)
        .and_then(|v| v.as_bool())
        .unwrap_or(fallback)
}

fn value_text(state: &StudioState, key: &str) -> Option<String> {
    match state.effective(key) {
        Some(Value::Text(text)) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}

impl EngineParams {
    /// Build the engine parameters from a studio state.
    ///
    /// Disabled groups contribute their *neutral* value; optional groups
    /// contribute `None`, which makes the pipeline skip the stage entirely.
    pub fn from_state(state: &StudioState) -> EngineParams {
        let enabled = |group: &str| state.is_enabled(group);

        let palette = value_text(state, "palette")
            .and_then(|text| parse_palette(&text))
            .filter(|list| !list.is_empty());

        let neon_edge = value_text(state, "neon_edge").and_then(|text| parse_hex(&text));

        let gradient_map = value_text(state, "gradient_map")
            .and_then(|text| parse_palette(&text))
            .filter(|list| list.len() >= 2);

        let halftone = if enabled("halftone") {
            state
                .effective("halftone")
                .and_then(|v| v.as_i64())
                .map(|v| v.clamp(1, 64) as u32)
        } else {
            None
        };

        let bloom = if enabled("bloom") {
            Some((
                value_i64(state, "bloom_threshold", 200).clamp(0, 255) as u8,
                value_i64(state, "bloom_radius", 8).clamp(1, 200) as u32,
                value_f64(state, "bloom_intensity", 0.5).clamp(0.0, 1.0) as f32,
            ))
        } else {
            None
        };

        let pixel_sort = if enabled("pixelsort") {
            Some((
                pixel_sort::SortDirection::parse(
                    &value_text(state, "pixel_sort_direction").unwrap_or_default(),
                ),
                value_i64(state, "pixel_sort_threshold", 128).clamp(0, 255) as u8,
                pixel_sort::SortMask::parse(&value_text(state, "pixel_sort_mask").unwrap_or_default()),
            ))
        } else {
            None
        };

        let irregular_pixels = if enabled("irregular_pixels") {
            Some(IrregularPixelsConfig {
                mode: IrregularMode::parse(
                    &value_text(state, "irregular_mode").unwrap_or_default(),
                ),
                min_size: value_i64(state, "irregular_min_size", 4).clamp(1, 256) as u32,
                max_size: value_i64(state, "irregular_max_size", 48).clamp(4, 512) as u32,
                detail: value_f64(state, "irregular_detail", 0.65).clamp(0.0, 1.0) as f32,
                jitter: value_f64(state, "irregular_jitter", 0.75).clamp(0.0, 1.0) as f32,
                randomness: value_f64(state, "irregular_randomness", 0.25).clamp(0.0, 1.0) as f32,
                outline: value_f64(state, "irregular_outline", 0.0).clamp(0.0, 1.0) as f32,
                angle: value_f64(state, "irregular_angle", 25.0).clamp(0.0, 360.0) as f32,
                stretch: value_f64(state, "irregular_stretch", 2.2).clamp(1.0, 4.0) as f32,
                edge_boost: value_f64(state, "irregular_edge_boost", 0.5).clamp(0.0, 1.0) as f32,
                seed: value_i64(state, "irregular_seed", 1).clamp(1, 1000) as u32,
            })
        } else {
            None
        };

        let typewriter = if enabled("typewriter") {
            let chars = match state.effective("typewriter_chars") {
                Some(Value::Text(t)) if !t.is_empty() => t.clone(),
                _ => DEFAULT_TYPEWRITER_CHARS.to_string(),
            };
            let ink_color = value_text(state, "typewriter_ink")
                .and_then(|t| parse_hex(&t))
                .unwrap_or(DEFAULT_INK_COLOR);
            let paper_color = value_text(state, "typewriter_paper")
                .and_then(|t| parse_hex(&t))
                .unwrap_or(DEFAULT_PAPER_COLOR);
            Some(TypewriterConfig {
                layout: TypewriterLayout::parse(
                    &value_text(state, "typewriter_layout").unwrap_or_default(),
                ),
                font: TypewriterFont::parse(
                    &value_text(state, "typewriter_font").unwrap_or_default(),
                ),
                text_mode: TypewriterTextMode::parse(
                    &value_text(state, "typewriter_text_mode").unwrap_or_default(),
                ),
                chars,
                size: value_i64(state, "typewriter_size", 16).clamp(6, 128) as u32,
                density: value_f64(state, "typewriter_density", 1.0).clamp(0.1, 2.5) as f32,
                whitespace: value_f64(state, "typewriter_whitespace", 0.35).clamp(0.0, 1.0) as f32,
                color_mode: TypewriterColorMode::parse(
                    &value_text(state, "typewriter_color_mode").unwrap_or_default(),
                ),
                overstrike: value_f64(state, "typewriter_overstrike", 0.55).clamp(0.0, 1.0) as f32,
                jitter: value_f64(state, "typewriter_jitter", 0.75).clamp(0.0, 1.0) as f32,
                tilt: value_f64(state, "typewriter_tilt", 4.0).clamp(0.0, 45.0) as f32,
                ink_wear: value_f64(state, "typewriter_ink_wear", 0.25).clamp(0.0, 1.0) as f32,
                ink_color,
                paper_color,
                seed: value_i64(state, "typewriter_seed", 1).clamp(1, 1000) as u32,
            })
        } else {
            None
        };

        let color_theme = if enabled("color_theme") {
            let custom_colors = value_text(state, "theme_custom_colors")
                .and_then(|t| parse_palette(&t))
                .unwrap_or_default();
            Some(ColorThemeConfig {
                preset: ThemePreset::parse(&value_text(state, "theme_preset").unwrap_or_default()),
                custom_colors,
                allow_shades: value_bool(state, "theme_allow_shades", false),
                shade_strength: value_f64(state, "theme_shade_strength", 0.65).clamp(0.0, 1.0)
                    as f32,
                brightness: value_f64(state, "theme_brightness", 0.0).clamp(-1.0, 1.0) as f32,
                contrast: value_f64(state, "theme_contrast", 1.0).clamp(0.2, 2.5) as f32,
                match_mode: ThemeMatchMode::parse(
                    &value_text(state, "theme_match_mode").unwrap_or_default(),
                ),
                dither: ThemeDither::parse(&value_text(state, "theme_dither").unwrap_or_default()),
                saturation: value_f64(state, "theme_saturation", 1.0).clamp(0.0, 2.5) as f32,
                hue_bias: value_f64(state, "theme_hue_bias", 0.25).clamp(0.0, 1.0) as f32,
                gamma: value_f64(state, "theme_gamma", 1.0).clamp(0.3, 2.5) as f32,
                shade_steps: value_i64(state, "theme_shade_steps", 0).clamp(0, 16) as u32,
                mix: value_f64(state, "theme_mix", 1.0).clamp(0.0, 1.0) as f32,
            })
        } else {
            None
        };

        EngineParams {
            saturation: value_f64(state, "saturation", 1.0).clamp(0.0, 5.0) as f32,
            posterize: if enabled("posterize") {
                state
                    .effective("posterize")
                    .and_then(|v| v.as_i64())
                    .map(|v| v.clamp(1, 8) as u8)
            } else {
                None
            },
            pixel_size: value_i64(state, "pixel_size", 10).clamp(1, 256) as u32,
            irregular_pixels,
            typewriter,
            quantize_enabled: enabled("quantize"),
            colors: value_i64(state, "colors", 25).clamp(2, 256) as usize,
            dither: Dither::parse(&value_text(state, "dither").unwrap_or_default()),
            quant_method: QuantMethod::parse(&value_text(state, "quant_method").unwrap_or_default()),
            palette,
            chromatic: value_i64(state, "chromatic", 0).clamp(0, 256) as i32,
            glitch: value_f64(state, "glitch", 0.0).clamp(0.0, 1.0) as f32,
            noise: value_f64(state, "noise", 0.0).clamp(0.0, 1.0) as f32,
            neon_edge: if enabled("neon") { neon_edge } else { None },
            neon_threshold: value_i64(state, "neon_threshold", 100).clamp(0, 255) as u8,
            neon_radius: value_i64(state, "neon_radius", 4).clamp(0, 200) as u32,
            scanlines: value_f64(state, "scanlines", 0.0).clamp(0.0, 1.0) as f32,
            vignette: value_f64(state, "vignette", 0.0).clamp(0.0, 1.0) as f32,
            vhs_tracking: value_f64(state, "vhs_tracking", 0.0).clamp(0.0, 1.0) as f32,
            vhs_wave_freq: value_f64(state, "vhs_wave_freq", 0.02).clamp(0.001, 0.2),
            halftone,
            halftone_angle: value_f64(state, "halftone_angle", 45.0),
            halftone_grayscale: value_bool(state, "halftone_grayscale", false),
            bloom,
            pixel_sort,
            color_theme,
            gradient_map: if enabled("gradient") { gradient_map } else { None },
        }
    }
}

/// A deterministic seed derived from the state, so the random effects look
/// identical in the preview and in the export.
pub fn seed_for(state: &StudioState) -> u64 {
    let signature = state.signature();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in signature.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

/// Run the full pipeline on an image.
pub fn process(image: &image::RgbImage, params: &EngineParams, seed: u64) -> image::RgbImage {
    let mut img = image.clone();

    if (params.saturation - 1.0).abs() > f32::EPSILON {
        img = color::saturation(&img, params.saturation);
    }
    if let Some(bits) = params.posterize {
        img = color::posterize(&img, bits);
    }
    if params.pixel_size > 1 {
        img = geometry::pixelate(&img, params.pixel_size);
    }
    if let Some(config) = &params.irregular_pixels {
        img = irregular_pixels::irregular_pixels(&img, config, seed ^ 0xA1B2_C3D4);
    }

    if params.quantize_enabled {
        img = quantize_image(
            &img,
            params.colors,
            params.dither,
            params.palette.as_deref(),
            params.quant_method,
        );
    }
    if let Some(config) = &params.typewriter {
        img = typewriter::typewriter(&img, config, seed ^ 0x5459_5045);
    }

    if params.chromatic != 0 {
        img = geometry::chromatic_aberration(&img, params.chromatic);
    }
    if params.glitch > 0.0 {
        img = noise::glitch(&img, params.glitch, seed);
    }
    if params.noise > 0.0 {
        img = noise::gaussian_noise(&img, params.noise, seed ^ 0x5DEE_CE66);
    }
    if let Some(color) = params.neon_edge {
        img = glow::neon_edge(&img, color, params.neon_threshold, params.neon_radius);
    }
    if params.scanlines > 0.0 {
        img = geometry::scanlines(&img, params.scanlines);
    }
    if params.vignette > 0.0 {
        img = geometry::vignette(&img, params.vignette);
    }
    if params.vhs_tracking > 0.0 {
        img = noise::vhs_tracking(&img, params.vhs_tracking, params.vhs_wave_freq, seed ^ 0x1234_5678);
    }
    if let Some(dot_size) = params.halftone {
        img = halftone::halftone(&img, dot_size, params.halftone_angle, params.halftone_grayscale);
    }
    if let Some((threshold, radius, intensity)) = params.bloom {
        img = glow::bloom(&img, threshold, radius, intensity);
    }
    if let Some((direction, threshold, mask)) = params.pixel_sort {
        img = pixel_sort::pixel_sort(&img, direction, threshold, mask);
    }
    if let Some(config) = &params.color_theme {
        img = color_theme::color_theme(&img, config);
    }
    if let Some(stops) = &params.gradient_map {
        img = color::gradient_map(&img, stops);
    }

    img
}

/// Run the pipeline for a studio state.
pub fn process_state(image: &image::RgbImage, state: &StudioState) -> image::RgbImage {
    let params = EngineParams::from_state(state);
    let seed = seed_for(state);
    process(image, &params, seed)
}
