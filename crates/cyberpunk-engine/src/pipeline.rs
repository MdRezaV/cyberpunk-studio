//! The processing pipeline: reorderable effect stages, per-stage blending,
//! deterministic seeding, and incremental stage caching.

use crate::effects::{
    anamorphic::{self, AnamorphicConfig},
    ansi_art::{self, AnsiArtConfig, AnsiMode},
    blueprint::{self, BlueprintConfig},
    color::{self, ToneConfig},
    color_theme::{self, ColorThemeConfig, ThemeDither, ThemeMatchMode, ThemePreset},
    composite,
    crt::{self, CrtConfig, CrtMask},
    datamosh::{self, DatamoshConfig},
    geometry::{self, TransformConfig},
    glow, halftone,
    irregular_pixels::{self, IrregularMode, IrregularPixelsConfig},
    noise,
    pixel_art::{self, OutlineMode, PixelizeMethod},
    pixel_sort,
    typewriter::{
        self, TypewriterColorMode, TypewriterConfig, TypewriterFont, TypewriterLayout,
        TypewriterTextMode, DEFAULT_INK_COLOR, DEFAULT_PAPER_COLOR, DEFAULT_TYPEWRITER_CHARS,
    },
    BlendMode, Rgb,
};
use crate::params::{parse_hex, parse_palette, StudioState, Value};
use crate::quantize::{quantize_image_ex, Dither, QuantMethod, QuantMetric};
use std::collections::BTreeMap;

/// Configuration for alpha-aware auto-outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoOutlineConfig {
    pub color: Rgb,
    pub mode: OutlineMode,
    pub alpha_threshold: u8,
}

/// Configuration for orphan removal and alpha de-fringing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PixelCleanupConfig {
    pub remove_orphans: bool,
    pub defringe: bool,
    pub defringe_color: Rgb,
    pub defringe_threshold: u8,
}

/// The concrete, typed parameters the engine consumes.
#[derive(Clone, Debug)]
pub struct EngineParams {
    pub transform: Option<TransformConfig>,
    pub tone: Option<ToneConfig>,
    pub saturation: f32,
    pub posterize: Option<u8>,
    pub pixel_size: u32,
    pub pixelize_method: PixelizeMethod,
    pub irregular_pixels: Option<IrregularPixelsConfig>,
    pub typewriter: Option<TypewriterConfig>,
    /// Whether the quantization stage runs at all.
    pub quantize_enabled: bool,
    pub colors: usize,
    pub dither: Dither,
    pub dither_strength: f32,
    pub quant_metric: QuantMetric,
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
    pub crt: Option<CrtConfig>,
    pub anamorphic: Option<AnamorphicConfig>,
    pub blueprint: Option<BlueprintConfig>,
    pub datamosh: Option<DatamoshConfig>,
    pub ansi_art: Option<AnsiArtConfig>,
    pub auto_outline: Option<AutoOutlineConfig>,
    pub pixel_cleanup: Option<PixelCleanupConfig>,
    /// Ordered list of effect group ids.
    pub order: Vec<String>,
    /// Per-group opacity mix (0.0 - 1.0).
    pub mix: BTreeMap<String, f32>,
    /// Per-group blend mode.
    pub blend: BTreeMap<String, BlendMode>,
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
    pub fn from_state(state: &StudioState) -> EngineParams {
        let enabled = |group: &str| state.is_enabled(group);

        let transform = if enabled("transform") {
            let rot = value_text(state, "transform_rotate")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            Some(TransformConfig {
                rotate: rot,
                flip_h: value_bool(state, "transform_flip_h", false),
                flip_v: value_bool(state, "transform_flip_v", false),
                crop_left: value_f64(state, "crop_left", 0.0).clamp(0.0, 45.0) as f32,
                crop_right: value_f64(state, "crop_right", 0.0).clamp(0.0, 45.0) as f32,
                crop_top: value_f64(state, "crop_top", 0.0).clamp(0.0, 45.0) as f32,
                crop_bottom: value_f64(state, "crop_bottom", 0.0).clamp(0.0, 45.0) as f32,
            })
        } else {
            None
        };

        let tone = if enabled("tone") {
            Some(ToneConfig {
                exposure: value_f64(state, "tone_exposure", 0.0).clamp(-2.0, 2.0) as f32,
                contrast: value_f64(state, "tone_contrast", 1.0).clamp(0.2, 2.5) as f32,
                gamma: value_f64(state, "tone_gamma", 1.0).clamp(0.3, 2.5) as f32,
                temperature: value_f64(state, "tone_temperature", 0.0).clamp(-1.0, 1.0) as f32,
                tint: value_f64(state, "tone_tint", 0.0).clamp(-1.0, 1.0) as f32,
            })
        } else {
            None
        };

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

        let crt = if enabled("crt") {
            Some(CrtConfig {
                curvature: value_f64(state, "crt_curvature", 0.25).clamp(0.0, 1.0) as f32,
                mask: CrtMask::parse(&value_text(state, "crt_mask").unwrap_or_default()),
                mask_strength: value_f64(state, "crt_mask_strength", 0.35).clamp(0.0, 1.0) as f32,
                corner_radius: value_f64(state, "crt_corner_radius", 0.06).clamp(0.0, 0.35) as f32,
                brightness: value_f64(state, "crt_brightness", 1.15).clamp(0.5, 1.8) as f32,
            })
        } else {
            None
        };

        let anamorphic = if enabled("anamorphic") {
            Some(AnamorphicConfig {
                threshold: value_i64(state, "anamorphic_threshold", 205).clamp(0, 255) as u8,
                length: value_i64(state, "anamorphic_length", 48).clamp(4, 256) as u32,
                intensity: value_f64(state, "anamorphic_intensity", 0.75).clamp(0.0, 1.0) as f32,
                tint: value_text(state, "anamorphic_tint")
                    .and_then(|t| parse_hex(&t))
                    .unwrap_or([0x38, 0xE8, 0xFF]),
            })
        } else {
            None
        };

        let blueprint = if enabled("blueprint") {
            Some(BlueprintConfig {
                threshold: value_i64(state, "blueprint_threshold", 48).clamp(5, 220) as u8,
                thickness: value_i64(state, "blueprint_thickness", 1).clamp(1, 4) as u32,
                line_color: value_text(state, "blueprint_line_color")
                    .and_then(|t| parse_hex(&t))
                    .unwrap_or([0x66, 0xE6, 0xFF]),
                bg_color: value_text(state, "blueprint_bg_color")
                    .and_then(|t| parse_hex(&t))
                    .unwrap_or([0x0A, 0x1E, 0x3D]),
                overlay: value_bool(state, "blueprint_overlay", false),
            })
        } else {
            None
        };

        let datamosh = if enabled("datamosh") {
            Some(DatamoshConfig {
                block_size: value_i64(state, "datamosh_block_size", 16).clamp(4, 64) as u32,
                shift_amount: value_i64(state, "datamosh_shift", 24).clamp(0, 128) as u32,
                shift_prob: value_f64(state, "datamosh_prob", 0.25).clamp(0.0, 1.0) as f32,
                chroma_bleed: value_f64(state, "datamosh_bleed", 0.5).clamp(0.0, 1.0) as f32,
                seed: value_i64(state, "datamosh_seed", 1).clamp(1, 1000) as u32,
            })
        } else {
            None
        };

        let ansi_art = if enabled("ansi_art") {
            Some(AnsiArtConfig {
                mode: AnsiMode::parse(&value_text(state, "ansi_mode").unwrap_or_default()),
                cell_size: value_i64(state, "ansi_cell_size", 10).clamp(4, 32) as u32,
                threshold: value_i64(state, "ansi_threshold", 120).clamp(0, 255) as u8,
                invert: value_bool(state, "ansi_invert", false),
                color: value_bool(state, "ansi_color", true),
                ink_color: value_text(state, "ansi_ink")
                    .and_then(|t| parse_hex(&t))
                    .unwrap_or([0x6C, 0xFF, 0x8F]),
                bg_color: value_text(state, "ansi_bg")
                    .and_then(|t| parse_hex(&t))
                    .unwrap_or([0x0A, 0x0C, 0x10]),
            })
        } else {
            None
        };

        let auto_outline = if enabled("auto_outline") {
            Some(AutoOutlineConfig {
                color: value_text(state, "outline_color")
                    .and_then(|t| parse_hex(&t))
                    .unwrap_or([0, 0, 0]),
                mode: OutlineMode::parse(&value_text(state, "outline_mode").unwrap_or_default()),
                alpha_threshold: value_i64(state, "outline_alpha_threshold", 128).clamp(0, 254)
                    as u8,
            })
        } else {
            None
        };

        let pixel_cleanup = if enabled("pixel_cleanup") {
            Some(PixelCleanupConfig {
                remove_orphans: value_bool(state, "cleanup_orphans", true),
                defringe: value_bool(state, "defringe_enabled", false),
                defringe_color: value_text(state, "defringe_color")
                    .and_then(|t| parse_hex(&t))
                    .unwrap_or([0, 0, 0]),
                defringe_threshold: value_i64(state, "defringe_threshold", 40).clamp(0, 200) as u8,
            })
        } else {
            None
        };

        let blend = state
            .blend
            .iter()
            .map(|(k, v)| (k.clone(), BlendMode::parse(v)))
            .collect();

        EngineParams {
            transform,
            tone,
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
            pixelize_method: PixelizeMethod::parse(
                &value_text(state, "pixelize_method").unwrap_or_default(),
            ),
            irregular_pixels,
            typewriter,
            quantize_enabled: enabled("quantize"),
            colors: value_i64(state, "colors", 25).clamp(2, 256) as usize,
            dither: Dither::parse(&value_text(state, "dither").unwrap_or_default()),
            dither_strength: value_f64(state, "dither_strength", 1.0).clamp(0.0, 2.0) as f32,
            quant_metric: QuantMetric::parse(&value_text(state, "quant_metric").unwrap_or_default()),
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
            crt,
            anamorphic,
            blueprint,
            datamosh,
            ansi_art,
            auto_outline,
            pixel_cleanup,
            order: state.effective_order(),
            mix: state.mix.clone(),
            blend,
        }
    }
}

/// A deterministic seed derived from the state, so the random effects look
/// identical in the preview and in the export.
pub fn seed_for(state: &StudioState) -> u64 {
    let signature = state.signature();
    fnv1a(signature.as_bytes())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

fn fnv1a(bytes: &[u8]) -> u64 {
    fnv1a_update(0xcbf2_9ce4_8422_2325, bytes)
}

fn stage_is_active(stage: &str, params: &EngineParams) -> bool {
    match stage {
        "transform" => params.transform.is_some(),
        "tone" => params.tone.is_some(),
        "color" => (params.saturation - 1.0).abs() > f32::EPSILON,
        "posterize" => params.posterize.is_some(),
        "pixelate" => params.pixel_size > 1,
        "irregular_pixels" => params.irregular_pixels.is_some(),
        "quantize" => params.quantize_enabled,
        "typewriter" => params.typewriter.is_some(),
        "chromatic" => params.chromatic != 0,
        "glitch" => params.glitch > 0.0,
        "noise" => params.noise > 0.0,
        "neon" => params.neon_edge.is_some(),
        "scanlines" => params.scanlines > 0.0,
        "vignette" => params.vignette > 0.0,
        "vhs" => params.vhs_tracking > 0.0,
        "halftone" => params.halftone.is_some(),
        "bloom" => params.bloom.is_some(),
        "pixelsort" => params.pixel_sort.is_some(),
        "color_theme" => params.color_theme.is_some(),
        "gradient" => params.gradient_map.is_some(),
        "crt" => params.crt.is_some(),
        "anamorphic" => params.anamorphic.is_some(),
        "blueprint" => params.blueprint.is_some(),
        "datamosh" => params.datamosh.is_some(),
        "ansi_art" => params.ansi_art.is_some(),
        "auto_outline" => params.auto_outline.is_some(),
        "pixel_cleanup" => params.pixel_cleanup.is_some(),
        _ => false,
    }
}

fn run_stage(stage: &str, img: &image::RgbImage, params: &EngineParams, seed: u64) -> image::RgbImage {
    let raw = match stage {
        "transform" => match &params.transform {
            Some(cfg) => geometry::transform(img, cfg),
            None => return img.clone(),
        },
        "tone" => match &params.tone {
            Some(cfg) => color::tone(img, cfg),
            None => return img.clone(),
        },
        "color" => color::saturation(img, params.saturation),
        "posterize" => match params.posterize {
            Some(bits) => color::posterize(img, bits),
            None => return img.clone(),
        },
        "pixelate" => pixel_art::smart_pixelate(img, params.pixel_size, params.pixelize_method),
        "irregular_pixels" => match &params.irregular_pixels {
            Some(cfg) => irregular_pixels::irregular_pixels(img, cfg, seed ^ 0xA1B2_C3D4),
            None => return img.clone(),
        },
        "quantize" => quantize_image_ex(
            img,
            params.colors,
            params.dither,
            params.dither_strength,
            params.quant_metric,
            params.palette.as_deref(),
            params.quant_method,
        ),
        "typewriter" => match &params.typewriter {
            Some(cfg) => typewriter::typewriter(img, cfg, seed ^ 0x5459_5045),
            None => return img.clone(),
        },
        "chromatic" => geometry::chromatic_aberration(img, params.chromatic),
        "glitch" => noise::glitch(img, params.glitch, seed),
        "noise" => noise::gaussian_noise(img, params.noise, seed ^ 0x5DEE_CE66),
        "neon" => match params.neon_edge {
            Some(c) => glow::neon_edge(img, c, params.neon_threshold, params.neon_radius),
            None => return img.clone(),
        },
        "scanlines" => geometry::scanlines(img, params.scanlines),
        "vignette" => geometry::vignette(img, params.vignette),
        "vhs" => noise::vhs_tracking(img, params.vhs_tracking, params.vhs_wave_freq, seed ^ 0x1234_5678),
        "halftone" => match params.halftone {
            Some(dot) => halftone::halftone(img, dot, params.halftone_angle, params.halftone_grayscale),
            None => return img.clone(),
        },
        "bloom" => match params.bloom {
            Some((t, r, i)) => glow::bloom(img, t, r, i),
            None => return img.clone(),
        },
        "pixelsort" => match params.pixel_sort {
            Some((d, t, m)) => pixel_sort::pixel_sort(img, d, t, m),
            None => return img.clone(),
        },
        "color_theme" => match &params.color_theme {
            Some(cfg) => color_theme::color_theme(img, cfg),
            None => return img.clone(),
        },
        "gradient" => match &params.gradient_map {
            Some(stops) => color::gradient_map(img, stops),
            None => return img.clone(),
        },
        "crt" => match &params.crt {
            Some(cfg) => crt::crt(img, cfg),
            None => return img.clone(),
        },
        "anamorphic" => match &params.anamorphic {
            Some(cfg) => anamorphic::anamorphic(img, cfg),
            None => return img.clone(),
        },
        "blueprint" => match &params.blueprint {
            Some(cfg) => blueprint::blueprint(img, cfg),
            None => return img.clone(),
        },
        "datamosh" => match &params.datamosh {
            Some(cfg) => datamosh::datamosh(img, cfg, seed ^ 0xDA7A_0054),
            None => return img.clone(),
        },
        "ansi_art" => match &params.ansi_art {
            Some(cfg) => ansi_art::ansi_art(img, cfg),
            None => return img.clone(),
        },
        _ => return img.clone(),
    };

    let mix = params.mix.get(stage).copied().unwrap_or(1.0);
    let blend = params.blend.get(stage).copied().unwrap_or(BlendMode::Normal);
    if stage == "transform" || (mix >= 1.0 && blend == BlendMode::Normal) {
        raw
    } else {
        composite(img, &raw, blend, mix)
    }
}

fn stage_signature(stage: &str, params: &EngineParams, seed: u64) -> String {
    let mix = params.mix.get(stage).copied().unwrap_or(1.0);
    let blend = params
        .blend
        .get(stage)
        .copied()
        .unwrap_or(BlendMode::Normal)
        .as_str();
    let body = match stage {
        "transform" => format!("{:?}", params.transform),
        "tone" => format!("{:?}", params.tone),
        "color" => format!("{:.4}", params.saturation),
        "posterize" => format!("{:?}", params.posterize),
        "pixelate" => format!("{}:{:?}", params.pixel_size, params.pixelize_method),
        "irregular_pixels" => format!("{:?}:{seed}", params.irregular_pixels),
        "quantize" => format!(
            "{}:{}:{:?}:{:.3}:{:?}:{:?}:{:?}",
            params.quantize_enabled,
            params.colors,
            params.dither,
            params.dither_strength,
            params.quant_metric,
            params.quant_method,
            params.palette
        ),
        "typewriter" => format!("{:?}:{seed}", params.typewriter),
        "chromatic" => format!("{}", params.chromatic),
        "glitch" => format!("{:.4}:{seed}", params.glitch),
        "noise" => format!("{:.4}:{seed}", params.noise),
        "neon" => format!("{:?}:{}:{}", params.neon_edge, params.neon_threshold, params.neon_radius),
        "scanlines" => format!("{:.4}", params.scanlines),
        "vignette" => format!("{:.4}", params.vignette),
        "vhs" => format!("{:.4}:{:.5}:{seed}", params.vhs_tracking, params.vhs_wave_freq),
        "halftone" => format!("{:?}:{:.3}:{}", params.halftone, params.halftone_angle, params.halftone_grayscale),
        "bloom" => format!("{:?}", params.bloom),
        "pixelsort" => format!("{:?}", params.pixel_sort),
        "color_theme" => format!("{:?}", params.color_theme),
        "gradient" => format!("{:?}", params.gradient_map),
        "crt" => format!("{:?}", params.crt),
        "anamorphic" => format!("{:?}", params.anamorphic),
        "blueprint" => format!("{:?}", params.blueprint),
        "datamosh" => format!("{:?}:{seed}", params.datamosh),
        "ansi_art" => format!("{:?}", params.ansi_art),
        "auto_outline" => format!("{:?}", params.auto_outline),
        "pixel_cleanup" => format!("{:?}", params.pixel_cleanup),
        _ => String::new(),
    };
    format!("{stage}|{body}|{mix:.3}|{blend}")
}

/// Incremental per-stage cache so tweaking a late effect skips earlier stages.
#[derive(Default)]
pub struct PipelineCache {
    source_key: u64,
    stages: Vec<(u64, image::RgbImage)>,
}

impl PipelineCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.source_key = 0;
        self.stages.clear();
    }

    /// Run the pipeline using cached intermediate buffers when upstream stages match.
    pub fn process_cached(
        &mut self,
        image: &image::RgbImage,
        params: &EngineParams,
        seed: u64,
    ) -> image::RgbImage {
        let raw = image.as_raw();
        let mut src_key = 0xcbf2_9ce4_8422_2325u64;
        src_key = fnv1a_update(src_key, &image.width().to_le_bytes());
        src_key = fnv1a_update(src_key, &image.height().to_le_bytes());
        src_key = fnv1a_update(src_key, &raw.len().to_le_bytes());
        src_key = fnv1a_update(src_key, &raw[..raw.len().min(4096)]);
        src_key = fnv1a_update(src_key, &raw[raw.len().saturating_sub(4096)..]);

        if self.source_key != src_key {
            self.source_key = src_key;
            self.stages.clear();
        }

        let mut upstream_hash = src_key;
        let mut cache_idx = 0usize;
        let mut current: Option<image::RgbImage> = None;

        for stage in &params.order {
            if !stage_is_active(stage, params) {
                continue;
            }
            let sig = stage_signature(stage, params, seed);
            let combined = fnv1a_update(
                fnv1a_update(0xcbf2_9ce4_8422_2325, &upstream_hash.to_le_bytes()),
                sig.as_bytes(),
            );
            upstream_hash = combined;

            if let Some((cached_hash, _)) = self.stages.get(cache_idx) {
                if *cached_hash == combined {
                    cache_idx += 1;
                    continue;
                }
            }

            // Cache miss: materialize previous stage image if needed and truncate tail.
            if current.is_none() {
                current = Some(if cache_idx > 0 {
                    self.stages[cache_idx - 1].1.clone()
                } else {
                    image.clone()
                });
            }
            self.stages.truncate(cache_idx);
            let next = run_stage(stage, current.as_ref().unwrap(), params, seed);
            self.stages.push((combined, next.clone()));
            current = Some(next);
            cache_idx += 1;
        }

        self.stages.truncate(cache_idx);
        if let Some(img) = current {
            img
        } else if cache_idx > 0 {
            self.stages[cache_idx - 1].1.clone()
        } else {
            image.clone()
        }
    }
}

/// Run the full pipeline on an image.
pub fn process(image: &image::RgbImage, params: &EngineParams, seed: u64) -> image::RgbImage {
    let mut img = image.clone();
    for stage in &params.order {
        if stage_is_active(stage, params) {
            img = run_stage(stage, &img, params, seed);
        }
    }
    img
}

/// Transform an alpha channel with the same crop/flip/rotate config as `transform`.
fn transform_alpha(alpha: &image::GrayImage, cfg: &TransformConfig) -> image::GrayImage {
    let (w, h) = alpha.dimensions();
    if w == 0 || h == 0 {
        return alpha.clone();
    }
    let left_pct = cfg.crop_left.clamp(0.0, 45.0) / 100.0;
    let right_pct = cfg.crop_right.clamp(0.0, 45.0) / 100.0;
    let top_pct = cfg.crop_top.clamp(0.0, 45.0) / 100.0;
    let bottom_pct = cfg.crop_bottom.clamp(0.0, 45.0) / 100.0;
    let mut out = if left_pct > 0.0 || right_pct > 0.0 || top_pct > 0.0 || bottom_pct > 0.0 {
        let x0 = ((w as f32 * left_pct).round() as u32).min(w - 1);
        let y0 = ((h as f32 * top_pct).round() as u32).min(h - 1);
        let x1 = (w as f32 * (1.0 - right_pct)).round().clamp((x0 + 1) as f32, w as f32) as u32;
        let y1 = (h as f32 * (1.0 - bottom_pct)).round().clamp((y0 + 1) as f32, h as f32) as u32;
        image::imageops::crop_imm(alpha, x0, y0, x1 - x0, y1 - y0).to_image()
    } else {
        alpha.clone()
    };
    if cfg.flip_h {
        image::imageops::flip_horizontal_in_place(&mut out);
    }
    if cfg.flip_v {
        image::imageops::flip_vertical_in_place(&mut out);
    }
    match cfg.rotate % 360 {
        90 => image::imageops::rotate90(&out),
        180 => image::imageops::rotate180(&out),
        270 => image::imageops::rotate270(&out),
        _ => out,
    }
}

/// Run the full pipeline on an `RgbaImage`, preserving alpha and running
/// alpha-aware stages (`pixelate`, `auto_outline`, `pixel_cleanup`, `transform`).
pub fn process_rgba(image: &image::RgbaImage, params: &EngineParams, seed: u64) -> image::RgbaImage {
    let mut current = image.clone();
    for stage in &params.order {
        if !stage_is_active(stage, params) {
            continue;
        }
        match stage.as_str() {
            "transform" => {
                if let Some(cfg) = &params.transform {
                    let rgb = image::RgbImage::from_fn(current.width(), current.height(), |x, y| {
                        let p = current.get_pixel(x, y).0;
                        image::Rgb([p[0], p[1], p[2]])
                    });
                    let alpha = image::GrayImage::from_fn(current.width(), current.height(), |x, y| {
                        image::Luma([current.get_pixel(x, y)[3]])
                    });
                    let t_rgb = geometry::transform(&rgb, cfg);
                    let t_alpha = transform_alpha(&alpha, cfg);
                    current = image::RgbaImage::from_fn(t_rgb.width(), t_rgb.height(), |x, y| {
                        let p = t_rgb.get_pixel(x, y).0;
                        let a = t_alpha.get_pixel(x, y)[0];
                        image::Rgba([p[0], p[1], p[2], a])
                    });
                }
            }
            "pixelate" => {
                let raw = pixel_art::smart_pixelate_rgba(
                    &current,
                    params.pixel_size,
                    params.pixelize_method,
                );
                let mix = params.mix.get(stage).copied().unwrap_or(1.0);
                current = if mix >= 1.0 {
                    raw
                } else {
                    image::RgbaImage::from_fn(current.width(), current.height(), |x, y| {
                        let b = current.get_pixel(x, y).0;
                        let t = raw.get_pixel(x, y).0;
                        let ch = |i: usize| {
                            ((b[i] as f32) * (1.0 - mix) + (t[i] as f32) * mix)
                                .round()
                                .clamp(0.0, 255.0) as u8
                        };
                        image::Rgba([ch(0), ch(1), ch(2), ch(3)])
                    })
                };
            }
            "auto_outline" => {
                if let Some(cfg) = &params.auto_outline {
                    let raw = pixel_art::auto_outline(
                        &current,
                        [cfg.color[0], cfg.color[1], cfg.color[2], 255],
                        cfg.mode,
                        cfg.alpha_threshold,
                    );
                    let mix = params.mix.get(stage).copied().unwrap_or(1.0);
                    current = if mix >= 1.0 {
                        raw
                    } else {
                        image::RgbaImage::from_fn(current.width(), current.height(), |x, y| {
                            let b = current.get_pixel(x, y).0;
                            let t = raw.get_pixel(x, y).0;
                            if b[3] == t[3] && b[0] == t[0] && b[1] == t[1] && b[2] == t[2] {
                                image::Rgba(b)
                            } else {
                                let a = (t[3] as f32 * mix + b[3] as f32 * (1.0 - mix))
                                    .round()
                                    .clamp(0.0, 255.0) as u8;
                                image::Rgba([t[0], t[1], t[2], a])
                            }
                        })
                    };
                }
            }
            "pixel_cleanup" => {
                if let Some(cfg) = &params.pixel_cleanup {
                    let mut next = current.clone();
                    if cfg.defringe {
                        next = pixel_art::defringe_alpha(
                            &next,
                            cfg.defringe_color,
                            cfg.defringe_threshold,
                        );
                    }
                    if cfg.remove_orphans {
                        next = pixel_art::cleanup_orphans(&next, 128);
                    }
                    current = next;
                }
            }
            _ => {
                let rgb = image::RgbImage::from_fn(current.width(), current.height(), |x, y| {
                    let p = current.get_pixel(x, y).0;
                    image::Rgb([p[0], p[1], p[2]])
                });
                let processed = run_stage(stage, &rgb, params, seed);
                current = image::RgbaImage::from_fn(processed.width(), processed.height(), |x, y| {
                    let a = current.get_pixel(x, y)[3];
                    let p = processed.get_pixel(x, y).0;
                    image::Rgba([p[0], p[1], p[2], a])
                });
            }
        }
    }
    current
}

/// Run the pipeline for a studio state.
pub fn process_state(image: &image::RgbImage, state: &StudioState) -> image::RgbImage {
    let params = EngineParams::from_state(state);
    let seed = seed_for(state);
    process(image, &params, seed)
}

/// Run the alpha-preserving pipeline for a studio state.
pub fn process_state_rgba(image: &image::RgbaImage, state: &StudioState) -> image::RgbaImage {
    let params = EngineParams::from_state(state);
    let seed = seed_for(state);
    process_rgba(image, &params, seed)
}

/// Compute 256-bin R, G, B, and Luma histograms for an image.
pub fn histogram(image: &image::RgbImage) -> ([u32; 256], [u32; 256], [u32; 256], [u32; 256]) {
    let mut r = [0u32; 256];
    let mut g = [0u32; 256];
    let mut b = [0u32; 256];
    let mut l = [0u32; 256];
    for p in image.as_raw().chunks_exact(3) {
        r[p[0] as usize] += 1;
        g[p[1] as usize] += 1;
        b[p[2] as usize] += 1;
        let lum = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
            .round()
            .clamp(0.0, 255.0) as usize;
        l[lum] += 1;
    }
    (r, g, b, l)
}
