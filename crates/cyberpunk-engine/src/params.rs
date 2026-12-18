//! Parameter schema for the Cyberpunk engine.
//!
//! This module is the single source of truth describing **every** parameter the
//! engine understands:
//!
//! * [`ParamSpec`] — the description of a single parameter (range, default,
//!   neutral value, ...).
//! * [`EffectGroup`] — a named, toggleable collection of parameter specs.
//! * [`StudioState`] — a JSON friendly snapshot of "what the user wants the
//!   engine to do".
//!
//! Design rules:
//!
//! 1. Every parameter maps onto a real engine argument.
//! 2. `default` is the value the engine uses when nothing is set, `neutral` is
//!    the value written when the owning group is **disabled** (usually the
//!    identity / no-op value of the effect).
//! 3. Groups whose effect is absent by default (`posterize`, `neon`,
//!    `halftone`, `gradient`, `bloom`, `pixelsort`) default to
//!    `default_enabled = false` and their trigger value is `None`, which makes
//!    the pipeline skip the stage entirely.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use std::collections::BTreeMap;

/// Version tag written into serialised state payloads.
pub const SCHEMA_VERSION: &str = "cyberpunk-studio/1";

/// The kind of control a parameter is edited with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamKind {
    Int,
    Float,
    Bool,
    Enum,
    Hex,
    Colors,
    Text,
}

/// A single parameter value.
///
/// `None` marks "not set" — it is used for the optional effects that are
/// skipped entirely when their group is disabled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    None,
}

impl Value {
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(v) => Some(*v as f64),
            Value::Float(v) => Some(*v),
            Value::Bool(v) => Some(if *v { 1.0 } else { 0.0 }),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            Value::Float(v) => Some(v.round() as i64),
            Value::Bool(v) => Some(i64::from(*v)),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(v) => Some(*v),
            Value::Int(v) => Some(*v != 0),
            Value::Text(v) => Some(matches!(v.as_str(), "1" | "true" | "yes" | "on")),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(v) => Some(v.as_str()),
            _ => None,
        }
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Value::None)
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Float(v)
    }
}

impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Int(v)
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Text(v.to_string())
    }
}

impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Text(v)
    }
}

/// Description of a single engine parameter.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParamSpec {
    /// Engine argument name, e.g. `pixel_size`.
    pub key: String,
    /// Display label, e.g. `Pixel Size`.
    pub label: String,
    /// Control kind.
    pub kind: ParamKind,
    /// Owning [`EffectGroup`] id.
    pub group: String,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub step: Option<f64>,
    /// Display precision for float values.
    pub decimals: u32,
    /// Unit suffix shown next to the value ("px", "%", ...).
    pub unit: String,
    /// Engine default.
    pub default: Value,
    /// Value written to the engine when the owning group is disabled.
    pub neutral: Value,
    /// Allowed values for [`ParamKind::Enum`].
    pub choices: Vec<String>,
    /// Tooltip text.
    pub description: String,
    /// Hidden until the "Advanced" section is expanded.
    pub advanced: bool,
    /// Informational pointer at the engine function consuming the parameter.
    pub engine_target: String,
    /// Example value shown in empty inputs.
    pub placeholder: String,
}

impl ParamSpec {
    fn new(key: &str, label: &str, kind: ParamKind, group: &str) -> Self {
        Self {
            key: key.to_string(),
            label: label.to_string(),
            kind,
            group: group.to_string(),
            minimum: None,
            maximum: None,
            step: None,
            decimals: 0,
            unit: String::new(),
            default: Value::None,
            neutral: Value::None,
            choices: Vec::new(),
            description: String::new(),
            advanced: false,
            engine_target: String::new(),
            placeholder: String::new(),
        }
    }

    fn range(mut self, min: f64, max: f64, step: f64) -> Self {
        self.minimum = Some(min);
        self.maximum = Some(max);
        self.step = Some(step);
        self
    }

    fn decimals(mut self, decimals: u32) -> Self {
        self.decimals = decimals;
        self
    }

    fn unit(mut self, unit: &str) -> Self {
        self.unit = unit.to_string();
        self
    }

    fn default(mut self, value: impl Into<Value>) -> Self {
        self.default = value.into();
        self
    }

    fn neutral(mut self, value: impl Into<Value>) -> Self {
        self.neutral = value.into();
        self
    }

    fn choices(mut self, choices: &[&str]) -> Self {
        self.choices = choices.iter().map(|c| c.to_string()).collect();
        self
    }

    fn desc(mut self, text: &str) -> Self {
        self.description = text.to_string();
        self
    }

    fn advanced(mut self) -> Self {
        self.advanced = true;
        self
    }

    fn target(mut self, text: &str) -> Self {
        self.engine_target = text.to_string();
        self
    }

    fn placeholder(mut self, text: &str) -> Self {
        self.placeholder = text.to_string();
        self
    }
}

/// A named, toggleable group of parameters.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EffectGroup {
    pub id: String,
    pub title: String,
    pub description: String,
    /// Icon key understood by the frontend.
    pub icon: String,
    pub params: Vec<ParamSpec>,
    pub default_enabled: bool,
    /// Accent color key ("cyan", "magenta", "violet", "teal").
    pub accent: String,
}

fn group(
    id: &str,
    title: &str,
    description: &str,
    icon: &str,
    accent: &str,
    default_enabled: bool,
    params: Vec<ParamSpec>,
) -> EffectGroup {
    EffectGroup {
        id: id.to_string(),
        title: title.to_string(),
        description: description.to_string(),
        icon: icon.to_string(),
        params,
        default_enabled,
        accent: accent.to_string(),
    }
}

/// The ordered catalogue of every effect group.
pub fn param_groups() -> Vec<EffectGroup> {
    vec![
        group(
            "transform",
            "Crop & Transform",
            "Non-destructive crop, flip, and 90-degree rotation.",
            "transform",
            "cyan",
            false,
            vec![
                ParamSpec::new("transform_rotate", "Rotate", ParamKind::Enum, "transform")
                    .choices(&["0", "90", "180", "270"])
                    .default("0")
                    .neutral("0")
                    .desc("Rotate the image clockwise in 90-degree increments.")
                    .target("transform(img, rotate)"),
                ParamSpec::new("transform_flip_h", "Flip Horizontal", ParamKind::Bool, "transform")
                    .default(false)
                    .neutral(false)
                    .desc("Mirror the image left-to-right.")
                    .target("transform(img, flip_h)"),
                ParamSpec::new("transform_flip_v", "Flip Vertical", ParamKind::Bool, "transform")
                    .default(false)
                    .neutral(false)
                    .desc("Mirror the image top-to-bottom.")
                    .target("transform(img, flip_v)"),
                ParamSpec::new("crop_left", "Crop Left (%)", ParamKind::Float, "transform")
                    .range(0.0, 45.0, 0.5)
                    .decimals(1)
                    .default(0.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Percentage trimmed from the left edge.")
                    .target("transform(img, crop_left)"),
                ParamSpec::new("crop_right", "Crop Right (%)", ParamKind::Float, "transform")
                    .range(0.0, 45.0, 0.5)
                    .decimals(1)
                    .default(0.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Percentage trimmed from the right edge.")
                    .target("transform(img, crop_right)"),
                ParamSpec::new("crop_top", "Crop Top (%)", ParamKind::Float, "transform")
                    .range(0.0, 45.0, 0.5)
                    .decimals(1)
                    .default(0.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Percentage trimmed from the top edge.")
                    .target("transform(img, crop_top)"),
                ParamSpec::new("crop_bottom", "Crop Bottom (%)", ParamKind::Float, "transform")
                    .range(0.0, 45.0, 0.5)
                    .decimals(1)
                    .default(0.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Percentage trimmed from the bottom edge.")
                    .target("transform(img, crop_bottom)"),
            ],
        ),
        group(
            "tone",
            "Tone & Balance",
            "Exposure, contrast, gamma, temperature, and tint adjustments.",
            "tone",
            "cyan",
            false,
            vec![
                ParamSpec::new("tone_exposure", "Exposure", ParamKind::Float, "tone")
                    .range(-2.0, 2.0, 0.05)
                    .decimals(2)
                    .default(0.0)
                    .neutral(0.0)
                    .desc("Exposure offset in stops.")
                    .target("tone(img, exposure)"),
                ParamSpec::new("tone_contrast", "Contrast", ParamKind::Float, "tone")
                    .range(0.2, 2.5, 0.02)
                    .decimals(2)
                    .default(1.0)
                    .neutral(1.0)
                    .desc("Linear contrast multiplier around mid-gray.")
                    .target("tone(img, contrast)"),
                ParamSpec::new("tone_gamma", "Gamma", ParamKind::Float, "tone")
                    .range(0.3, 2.5, 0.02)
                    .decimals(2)
                    .default(1.0)
                    .neutral(1.0)
                    .desc("Midtone gamma curve.")
                    .target("tone(img, gamma)"),
                ParamSpec::new("tone_temperature", "Temperature", ParamKind::Float, "tone")
                    .range(-1.0, 1.0, 0.02)
                    .decimals(2)
                    .default(0.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Shift cool (blue) to warm (amber).")
                    .target("tone(img, temperature)"),
                ParamSpec::new("tone_tint", "Tint", ParamKind::Float, "tone")
                    .range(-1.0, 1.0, 0.02)
                    .decimals(2)
                    .default(0.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Shift green to magenta.")
                    .target("tone(img, tint)"),
            ],
        ),
        group(
            "color",
            "Color & Saturation",
            "Global color grading of the image.",
            "color",
            "cyan",
            true,
            vec![ParamSpec::new("saturation", "Saturation", ParamKind::Float, "color")
                .range(0.0, 5.0, 0.01)
                .decimals(2)
                .default(1.0)
                .neutral(1.0)
                .desc(
                    "Multiplier for the color saturation. 1.00 keeps the original, \
                     0.00 turns the image grayscale, values above 1.00 boost the colors.",
                )
                .target("adjust_image_saturation(img, saturation)")],
        ),
        group(
            "color_theme",
            "Color Theme",
            "Locks every pixel to a predefined or custom theme palette, with optional brightness shades.",
            "color_theme",
            "teal",
            false,
            vec![
                ParamSpec::new("theme_preset", "Theme", ParamKind::Enum, "color_theme")
                    .choices(&[
                        "nord",
                        "dracula",
                        "mocha",
                        "cyberpunk",
                        "tokyo_night",
                        "catppuccin",
                        "gruvbox",
                        "solarized",
                        "synthwave",
                        "gameboy",
                        "cga",
                        "custom",
                    ])
                    .default("nord")
                    .neutral("nord")
                    .desc("Predefined color theme palette, or Custom Colors to use your own list.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_custom_colors", "Custom Colors", ParamKind::Colors, "color_theme")
                    .default("2e3440,3b4252,4c566a,d8dee9,88c0d0,81a1c1,bf616a,ebcb8b,a3be8c,b48ead")
                    .neutral("2e3440,3b4252,4c566a,d8dee9,88c0d0,81a1c1,bf616a,ebcb8b,a3be8c,b48ead")
                    .placeholder("2e3440,88c0d0,bf616a,ebcb8b")
                    .desc("Comma-separated hex colors used when Theme is set to Custom Colors.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_allow_shades", "Allow Brightness Shades", ParamKind::Bool, "color_theme")
                    .default(false)
                    .neutral(false)
                    .desc(
                        "Off uses strictly the exact theme colors; On allows lighter and darker \
                         shades of the matched theme colors.",
                    )
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_shade_strength", "Shade Range", ParamKind::Float, "color_theme")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.65)
                    .neutral(0.65)
                    .desc("How strongly matched theme colors shift lighter or darker when shades are allowed.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_brightness", "Brightness", ParamKind::Float, "color_theme")
                    .range(-1.0, 1.0, 0.02)
                    .decimals(2)
                    .default(0.0)
                    .neutral(0.0)
                    .desc("Shifts image brightness before and during theme color mapping.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_contrast", "Contrast", ParamKind::Float, "color_theme")
                    .range(0.2, 2.5, 0.02)
                    .decimals(2)
                    .default(1.0)
                    .neutral(1.0)
                    .desc("Adjusts contrast before mapping onto the theme colors.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_match_mode", "Color Matching", ParamKind::Enum, "color_theme")
                    .choices(&["perceptual", "luma_priority", "hue_priority", "rgb"])
                    .default("perceptual")
                    .neutral("perceptual")
                    .desc("How source colors are matched to the theme: Lab perceptual, luma-weighted, hue-weighted, or RGB.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_dither", "Dithering", ParamKind::Enum, "color_theme")
                    .choices(&["none", "ordered", "floydsteinberg"])
                    .default("none")
                    .neutral("none")
                    .desc("Optional dithering strictly within the selected theme colors.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_saturation", "Theme Vibrance", ParamKind::Float, "color_theme")
                    .range(0.0, 2.5, 0.02)
                    .decimals(2)
                    .default(1.0)
                    .neutral(1.0)
                    .advanced()
                    .desc("Boosts or tames input saturation so more colorful theme accents get picked.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_hue_bias", "Accent Bias", ParamKind::Float, "color_theme")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.25)
                    .neutral(0.25)
                    .advanced()
                    .desc("Prefers colorful theme accents over neutral grays for saturated pixels.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_gamma", "Midtone Gamma", ParamKind::Float, "color_theme")
                    .range(0.3, 2.5, 0.02)
                    .decimals(2)
                    .default(1.0)
                    .neutral(1.0)
                    .advanced()
                    .desc("Adjusts midtone brightness curve (>1 brightens midtones, <1 darkens).")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_shade_steps", "Shade Steps", ParamKind::Int, "color_theme")
                    .range(0.0, 16.0, 1.0)
                    .default(0)
                    .neutral(0)
                    .advanced()
                    .desc("When shades are allowed: 0 is smooth, 2-16 quantizes shades into discrete bands.")
                    .target("color_theme(img, config)"),
                ParamSpec::new("theme_mix", "Effect Mix", ParamKind::Float, "color_theme")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(1.0)
                    .neutral(1.0)
                    .advanced()
                    .desc("Blends between original image and the theme-locked output (1.00 = 100% theme).")
                    .target("color_theme(img, config)"),
            ],
        ),
        group(
            "posterize",
            "Posterize",
            "Reduces the color depth per channel for a retro print look.",
            "posterize",
            "violet",
            false,
            vec![ParamSpec::new("posterize", "Bit Depth", ParamKind::Int, "posterize")
                .range(1.0, 8.0, 1.0)
                .unit("bits")
                .desc(
                    "Bits kept per color channel - the engine posterizes each channel to \
                     this depth. 1 bit is pure black & white, 8 bits is the full range.",
                )
                .target("apply_color_posterization(img, posterize)")],
        ),
        group(
            "pixelate",
            "Pixelation",
            "Chunky pixel blocks - the classic cyberpunk mosaic.",
            "pixelate",
            "violet",
            true,
            vec![
                ParamSpec::new("pixel_size", "Pixel Size", ParamKind::Int, "pixelate")
                    .range(1.0, 64.0, 1.0)
                    .unit("px")
                    .default(10)
                    .neutral(1)
                    .desc(
                        "Edge length of one square pixel block. 1 px leaves the image untouched, \
                         larger values give chunkier mosaics.",
                    )
                    .target("apply_pixelation_effect(img, pixel_size)"),
                ParamSpec::new("pixelize_method", "Method", ParamKind::Enum, "pixelate")
                    .choices(&["nearest", "average", "mode", "kmeans", "edge_aware"])
                    .default("nearest")
                    .neutral("nearest")
                    .advanced()
                    .desc(
                        "Downsampling algorithm: nearest, average box, mode (majority), \
                         Oklab k-means, or edge-aware.",
                    )
                    .target("smart_pixelate(img, pixel_size, method)"),
            ],
        ),
        group(
            "irregular_pixels",
            "Irregular Pixels",
            "Non-grid mosaic with adaptive pixel sizes - down to 1 px on fine details and large cells on broad areas.",
            "irregular_pixels",
            "violet",
            false,
            vec![
                ParamSpec::new("irregular_mode", "Shape Mode", ParamKind::Enum, "irregular_pixels")
                    .choices(&[
                        "voronoi",
                        "blocks",
                        "triangles",
                        "hexagons",
                        "diamond",
                        "crystals",
                        "circles",
                    ])
                    .default("voronoi")
                    .neutral("voronoi")
                    .desc(
                        "Cell geometry: voronoi polygons, off-grid blocks, adaptive triangles, \
                         multi-scale hexagons, diamond facets, rotated crystal shards, or packed \
                         bubble circles.",
                    )
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_min_size", "Min Size", ParamKind::Int, "irregular_pixels")
                    .range(1.0, 64.0, 1.0)
                    .unit("px")
                    .default(4)
                    .neutral(4)
                    .desc("Smallest pixel size used in detailed regions (down to 1 px).")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_max_size", "Max Size", ParamKind::Int, "irregular_pixels")
                    .range(4.0, 256.0, 1.0)
                    .unit("px")
                    .default(48)
                    .neutral(48)
                    .desc("Largest pixel size used across broad, uniform regions.")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_detail", "Detail Sensitivity", ParamKind::Float, "irregular_pixels")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.65)
                    .neutral(0.65)
                    .desc(
                        "How strongly fine details trigger smaller pixels while larger objects \
                         stay coarse.",
                    )
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_jitter", "Irregularity", ParamKind::Float, "irregular_pixels")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.75)
                    .neutral(0.75)
                    .desc("How strongly pixels break out of regular rows and columns.")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_randomness", "Size Variation", ParamKind::Float, "irregular_pixels")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.25)
                    .neutral(0.25)
                    .advanced()
                    .desc("Extra random size mixing across smooth regions.")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_outline", "Cell Borders", ParamKind::Float, "irregular_pixels")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Darkens the seams between irregular pixel cells.")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_angle", "Shape Angle", ParamKind::Float, "irregular_pixels")
                    .range(0.0, 180.0, 1.0)
                    .unit("°")
                    .default(25.0)
                    .neutral(25.0)
                    .advanced()
                    .desc("Orientation angle for Crystal Shards and Adaptive Hexagons.")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_stretch", "Elongation", ParamKind::Float, "irregular_pixels")
                    .range(1.0, 4.0, 0.05)
                    .decimals(2)
                    .default(2.2)
                    .neutral(2.2)
                    .advanced()
                    .desc("Aspect stretch for Crystal Shards.")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_edge_boost", "Edge Crispness", ParamKind::Float, "irregular_pixels")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.5)
                    .neutral(0.5)
                    .advanced()
                    .desc("Extra subdivision sensitivity along sharp contrast edges.")
                    .target("irregular_pixels(img, config, seed)"),
                ParamSpec::new("irregular_seed", "Layout Seed", ParamKind::Int, "irregular_pixels")
                    .range(1.0, 100.0, 1.0)
                    .default(1)
                    .neutral(1)
                    .advanced()
                    .desc("Seed controlling the random irregular cell layout.")
                    .target("irregular_pixels(img, config, seed)"),
            ],
        ),
        group(
            "typewriter",
            "Typewriter Art",
            "Reconstructs the image using free-placed monospace typewriter characters and overstrikes.",
            "typewriter",
            "cyan",
            false,
            vec![
                ParamSpec::new("typewriter_layout", "Placement", ParamKind::Enum, "typewriter")
                    .choices(&["free", "carriage", "contour"])
                    .default("free")
                    .neutral("free")
                    .desc(
                        "How characters are placed: free (scattered anywhere with overstrikes), \
                         carriage (loose mechanical typewriter lines with drift), or contour \
                         (clustered along edges and shadows).",
                    )
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_font", "Font", ParamKind::Enum, "typewriter")
                    .choices(&["typewriter", "mono", "pixel"])
                    .default("typewriter")
                    .neutral("typewriter")
                    .desc("Monospace font style: classic slab-serif typewriter, clean mono, or Geist Pixel.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_text_mode", "Text Mode", ParamKind::Enum, "typewriter")
                    .choices(&["smart", "density", "phrase"])
                    .default("smart")
                    .neutral("smart")
                    .desc(
                        "Smart Shape picks characters matching local shapes and edge directions \
                         (|, I, ! for verticals, -, _, = for horizontals, /, \\ for diagonals); \
                         Tone Match ranks by ink weight; Type Phrase types your text in order.",
                    )
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_chars", "Characters", ParamKind::Text, "typewriter")
                    .default(" !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~")
                    .neutral(" !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~")
                    .placeholder("All typewriter characters or custom phrase")
                    .desc("All typewriter characters (A-Z, a-z, 0-9, symbols) or a custom text.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_size", "Font Size", ParamKind::Int, "typewriter")
                    .range(6.0, 72.0, 1.0)
                    .unit("px")
                    .default(16)
                    .neutral(16)
                    .desc("Size of each struck typewriter character in pixels.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_density", "Density", ParamKind::Float, "typewriter")
                    .range(0.1, 2.0, 0.02)
                    .decimals(2)
                    .default(1.0)
                    .neutral(1.0)
                    .desc("How densely characters pack across the canvas.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_whitespace", "Empty Space", ParamKind::Float, "typewriter")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.35)
                    .neutral(0.35)
                    .desc(
                        "Automatically leaves blank paper pixels in highlights and quiet areas \
                         where text is unnecessary.",
                    )
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_color_mode", "Color Mode", ParamKind::Enum, "typewriter")
                    .choices(&["classic", "photo_paper", "photo_dark", "inverted"])
                    .default("classic")
                    .neutral("classic")
                    .desc(
                        "Classic Ink on cream paper, Photo Color on paper or dark canvas, or \
                         Inverted light ink on dark.",
                    )
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_overstrike", "Overstrike", ParamKind::Float, "typewriter")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.55)
                    .neutral(0.55)
                    .advanced()
                    .desc("How many overlapping character strikes build up dense regions.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_jitter", "Position Jitter", ParamKind::Float, "typewriter")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.75)
                    .neutral(0.75)
                    .advanced()
                    .desc("Breaks rigid grid alignment with organic mechanical offset.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_tilt", "Key Tilt", ParamKind::Float, "typewriter")
                    .range(0.0, 45.0, 1.0)
                    .unit("°")
                    .default(4.0)
                    .neutral(4.0)
                    .advanced()
                    .desc("Maximum random tilt angle per character strike.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_ink_wear", "Ribbon Wear", ParamKind::Float, "typewriter")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.25)
                    .neutral(0.25)
                    .advanced()
                    .desc("Mechanical ink pressure variation and subtle paper grain.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_ink", "Ink Color", ParamKind::Hex, "typewriter")
                    .default("#1e1a18")
                    .neutral("#1e1a18")
                    .placeholder("#1e1a18")
                    .advanced()
                    .desc("Monochrome ink color used in Classic Ink and Inverted modes.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_paper", "Paper Color", ParamKind::Hex, "typewriter")
                    .default("#f2ece1")
                    .neutral("#f2ece1")
                    .placeholder("#f2ece1")
                    .advanced()
                    .desc("Background paper color.")
                    .target("typewriter(img, config, seed)"),
                ParamSpec::new("typewriter_seed", "Layout Seed", ParamKind::Int, "typewriter")
                    .range(1.0, 100.0, 1.0)
                    .default(1)
                    .neutral(1)
                    .advanced()
                    .desc("Seed controlling the typewriter scatter and key strikes.")
                    .target("typewriter(img, config, seed)"),
            ],
        ),
        group(
            "quantize",
            "Color Quantization",
            "Reduces the image to a limited palette with optional dithering.",
            "quantize",
            "teal",
            true,
            vec![
                ParamSpec::new("colors", "Palette Size", ParamKind::Int, "quantize")
                    .range(2.0, 256.0, 1.0)
                    .unit("colors")
                    .default(25)
                    .neutral(256)
                    .desc("How many colors the image is reduced to (2 - 256).")
                    .target("quantize_image_colors(img, colors, dither, palette)"),
                ParamSpec::new("dither", "Dithering", ParamKind::Enum, "quantize")
                    .choices(&[
                        "none",
                        "floydsteinberg",
                        "ordered",
                        "bayer2",
                        "bayer4",
                        "atkinson",
                        "stucki",
                        "jarvis_judice_ninke",
                        "blue_noise",
                    ])
                    .default("floydsteinberg")
                    .neutral("none")
                    .desc(
                        "How extra colors are simulated: error diffusion (Floyd-Steinberg, \
                         Atkinson, Stucki, JJN), ordered Bayer (2x2/4x4/8x8), or blue noise.",
                    )
                    .target("quantize_image_colors(img, colors, dither, palette)"),
                ParamSpec::new("dither_strength", "Dither Strength", ParamKind::Float, "quantize")
                    .range(0.0, 2.0, 0.05)
                    .decimals(2)
                    .default(1.0)
                    .neutral(0.0)
                    .advanced()
                    .desc("Scales dithering intensity (0 = off, 1 = normal, 2 = strong).")
                    .target("quantize_image_ex(img, ..., dither_strength)"),
                ParamSpec::new("quant_metric", "Color Space", ParamKind::Enum, "quantize")
                    .choices(&["redmean", "oklab", "rgb"])
                    .default("redmean")
                    .neutral("redmean")
                    .advanced()
                    .desc("Distance metric for matching colors: redmean, perceptual Oklab, or RGB.")
                    .target("quantize_image_ex(img, ..., metric)"),
                ParamSpec::new("quant_method", "Method", ParamKind::Enum, "quantize")
                    .choices(&["smart_most_used", "most_used", "auto", "median", "octree"])
                    .default("smart_most_used")
                    .neutral("smart_most_used")
                    .desc(
                        "Algorithm that picks the palette: smart_most_used, most_used, \
                         auto (same as smart_most_used), median cut or octree.",
                    )
                    .target("quantize_image_colors(img, ..., algorithm=quant_method)"),
                ParamSpec::new("palette", "Palette", ParamKind::Colors, "quantize")
                    .advanced()
                    .placeholder("ff00ff,00ff00,0000ff")
                    .desc(
                        "Optional comma separated hex colors (ff00ff,00ff00). When set it \
                         overrides the palette computed by the method above.",
                    )
                    .target("quantize_image_colors(img, colors, dither, palette)"),
            ],
        ),
        group(
            "chromatic",
            "Chromatic Aberration",
            "Splits the RGB channels sideways like a cheap lens.",
            "chromatic",
            "magenta",
            true,
            vec![ParamSpec::new("chromatic", "RGB Split", ParamKind::Int, "chromatic")
                .range(0.0, 40.0, 1.0)
                .unit("px")
                .default(0)
                .neutral(0)
                .desc(
                    "Horizontal offset in whole pixels applied to the red and blue channels \
                     (the green channel stays in place).",
                )
                .target("apply_chromatic_aberration(img, chromatic)")],
        ),
        group(
            "glitch",
            "Glitch Distortion",
            "Random horizontal block shifts - broken datastream.",
            "glitch",
            "magenta",
            true,
            vec![ParamSpec::new("glitch", "Intensity", ParamKind::Float, "glitch")
                .range(0.0, 1.0, 0.01)
                .decimals(2)
                .unit("%")
                .default(0.0)
                .neutral(0.0)
                .desc("How much of the image is torn into shifted blocks.")
                .target("apply_glitch_distortion(img, glitch)")],
        ),
        group(
            "noise",
            "Noise & Grain",
            "Adds analog film grain to the image.",
            "noise",
            "violet",
            true,
            vec![ParamSpec::new("noise", "Intensity", ParamKind::Float, "noise")
                .range(0.0, 1.0, 0.005)
                .decimals(2)
                .unit("%")
                .default(0.05)
                .neutral(0.0)
                .desc(
                    "Strength of the Gaussian grain. 5 % is a subtle film grain, \
                     100 % is heavy static.",
                )
                .target("apply_gaussian_noise(img, noise)")],
        ),
        group(
            "neon",
            "Neon Edge Glow",
            "Glows the detected edges in a neon color.",
            "neon",
            "magenta",
            false,
            vec![
                ParamSpec::new("neon_edge", "Glow Color", ParamKind::Hex, "neon")
                    .placeholder("#ff00ff")
                    .desc("Hex color of the glow (for example #ff00ff).")
                    .target("apply_neon_edge_glow(img, neon_edge, neon_threshold, neon_radius)"),
                ParamSpec::new("neon_threshold", "Threshold", ParamKind::Int, "neon")
                    .range(0.0, 255.0, 1.0)
                    .default(100)
                    .neutral(100)
                    .advanced()
                    .desc("Luminance (0 - 255) above which a pixel counts as an edge.")
                    .target("apply_neon_edge_glow(img, neon_edge, neon_threshold, neon_radius)"),
                ParamSpec::new("neon_radius", "Radius", ParamKind::Int, "neon")
                    .range(0.0, 40.0, 1.0)
                    .unit("px")
                    .default(4)
                    .neutral(4)
                    .advanced()
                    .desc("Gaussian blur radius of the glow in pixels.")
                    .target("apply_neon_edge_glow(img, neon_edge, neon_threshold, neon_radius)"),
            ],
        ),
        group(
            "scanlines",
            "CRT Scanlines",
            "Overlays the horizontal lines of an old cathode ray tube.",
            "scanlines",
            "teal",
            true,
            vec![ParamSpec::new("scanlines", "Intensity", ParamKind::Float, "scanlines")
                .range(0.0, 1.0, 0.01)
                .decimals(2)
                .unit("%")
                .default(0.0)
                .neutral(0.0)
                .desc("How dark every second image row becomes.")
                .target("apply_crt_scanlines(img, scanlines)")],
        ),
        group(
            "vignette",
            "Vignette",
            "Darkens the corners to focus the eye.",
            "vignette",
            "violet",
            true,
            vec![ParamSpec::new("vignette", "Strength", ParamKind::Float, "vignette")
                .range(0.0, 1.0, 0.01)
                .decimals(2)
                .unit("%")
                .default(0.0)
                .neutral(0.0)
                .desc("How strongly the corners are darkened towards the edge of the frame.")
                .target("apply_radial_vignette(img, vignette)")],
        ),
        group(
            "vhs",
            "VHS Tracking",
            "Wobbling tape tracking errors with color bleed.",
            "vhs",
            "teal",
            true,
            vec![
                ParamSpec::new("vhs_tracking", "Intensity", ParamKind::Float, "vhs")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.0)
                    .neutral(0.0)
                    .desc(
                        "Strength of the horizontal tracking wobble. Above 50 % the tape \
                         also bleeds color.",
                    )
                    .target("apply_vhs_tracking_distortion(img, vhs_tracking, vhs_wave_freq)"),
                ParamSpec::new("vhs_wave_freq", "Frequency", ParamKind::Float, "vhs")
                    .range(0.001, 0.2, 0.001)
                    .decimals(3)
                    .default(0.02)
                    .neutral(0.02)
                    .advanced()
                    .desc("Frequency of the tracking wave in radians per pixel row.")
                    .target("apply_vhs_tracking_distortion(img, vhs_tracking, vhs_wave_freq)"),
            ],
        ),
        group(
            "halftone",
            "Halftone",
            "Print-style dot screen.",
            "halftone",
            "cyan",
            false,
            vec![
                ParamSpec::new("halftone", "Dot Size", ParamKind::Int, "halftone")
                    .range(1.0, 24.0, 1.0)
                    .unit("px")
                    .desc("Edge length of the halftone dot grid in pixels.")
                    .target("apply_halftone_pattern(img, halftone, halftone_angle, halftone_grayscale)"),
                ParamSpec::new("halftone_angle", "Angle", ParamKind::Float, "halftone")
                    .range(0.0, 360.0, 1.0)
                    .default(45.0)
                    .neutral(45.0)
                    .advanced()
                    .unit("°")
                    .desc("Rotation of the halftone screen in degrees.")
                    .target("apply_halftone_pattern(img, halftone, halftone_angle, halftone_grayscale)"),
                ParamSpec::new("halftone_grayscale", "Grayscale", ParamKind::Bool, "halftone")
                    .default(false)
                    .neutral(false)
                    .advanced()
                    .desc("Render the dot screen in grayscale instead of RGB.")
                    .target("apply_halftone_pattern(img, halftone, halftone_angle, halftone_grayscale)"),
            ],
        ),
        group(
            "bloom",
            "Bloom Glow",
            "Makes bright areas bleed light into their surroundings.",
            "bloom",
            "magenta",
            false,
            vec![
                ParamSpec::new("bloom_threshold", "Threshold", ParamKind::Int, "bloom")
                    .range(0.0, 255.0, 1.0)
                    .default(200)
                    .neutral(200)
                    .desc("Luminance (0 - 255) above which pixels start to glow.")
                    .target("apply_bloom_glow(img, bloom_threshold, bloom_radius, bloom_intensity)"),
                ParamSpec::new("bloom_radius", "Radius", ParamKind::Int, "bloom")
                    .range(1.0, 60.0, 1.0)
                    .unit("px")
                    .default(8)
                    .neutral(8)
                    .desc("Blur radius of the glow halo in pixels.")
                    .target("apply_bloom_glow(img, bloom_threshold, bloom_radius, bloom_intensity)"),
                ParamSpec::new("bloom_intensity", "Intensity", ParamKind::Float, "bloom")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .unit("%")
                    .default(0.5)
                    .neutral(0.5)
                    .desc("How strongly the glow is blended back into the image.")
                    .target("apply_bloom_glow(img, bloom_threshold, bloom_radius, bloom_intensity)"),
            ],
        ),
        group(
            "pixelsort",
            "Pixel Sorting",
            "Sorts pixels by luminance - long smears of color.",
            "pixelsort",
            "violet",
            false,
            vec![
                ParamSpec::new("pixel_sort_direction", "Direction", ParamKind::Enum, "pixelsort")
                    .choices(&["vertical", "horizontal"])
                    .default("vertical")
                    .neutral("vertical")
                    .desc("Axis the pixels are sorted along.")
                    .target("apply_pixel_sorting(img, pixel_sort_direction, pixel_sort_threshold, pixel_sort_mask)"),
                ParamSpec::new("pixel_sort_threshold", "Threshold", ParamKind::Int, "pixelsort")
                    .range(0.0, 255.0, 1.0)
                    .default(128)
                    .neutral(128)
                    .desc("Luminance cut-off (0 - 255) that separates sorted from untouched pixels.")
                    .target("apply_pixel_sorting(img, pixel_sort_direction, pixel_sort_threshold, pixel_sort_mask)"),
                ParamSpec::new("pixel_sort_mask", "Mask", ParamKind::Enum, "pixelsort")
                    .choices(&["bright", "dark", "all"])
                    .default("bright")
                    .neutral("bright")
                    .desc("Which pixels take part in the sorting: bright, dark or all.")
                    .target("apply_pixel_sorting(img, pixel_sort_direction, pixel_sort_threshold, pixel_sort_mask)"),
            ],
        ),
        group(
            "gradient",
            "Gradient Map",
            "Remaps luminance onto a custom color ramp.",
            "gradient",
            "cyan",
            false,
            vec![ParamSpec::new("gradient_map", "Stops", ParamKind::Colors, "gradient")
                .placeholder("000000,ff00ff,00ffff")
                .desc(
                    "Comma separated hex colors, at least two, ordered from the darkest to \
                     the brightest stop of the ramp.",
                )
                .target("apply_luminance_gradient_map(img, gradient_map)")],
        ),
        group(
            "crt",
            "CRT Tube",
            "Barrel curvature, RGB phosphor mask, and rounded bezel corners.",
            "crt",
            "cyan",
            false,
            vec![
                ParamSpec::new("crt_curvature", "Curvature", ParamKind::Float, "crt")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .default(0.25)
                    .neutral(0.0)
                    .desc("Barrel distortion amount simulating curved glass.")
                    .target("crt(img, curvature)"),
                ParamSpec::new("crt_mask", "Phosphor Mask", ParamKind::Enum, "crt")
                    .choices(&["none", "grille", "shadow", "slot"])
                    .default("grille")
                    .neutral("none")
                    .desc("Subpixel mask geometry: aperture grille, shadow mask, or slot mask.")
                    .target("crt(img, mask)"),
                ParamSpec::new("crt_mask_strength", "Mask Strength", ParamKind::Float, "crt")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .default(0.35)
                    .neutral(0.0)
                    .desc("Strength of the RGB phosphor pattern.")
                    .target("crt(img, mask_strength)"),
                ParamSpec::new("crt_corner_radius", "Corner Radius", ParamKind::Float, "crt")
                    .range(0.0, 0.35, 0.01)
                    .decimals(2)
                    .default(0.06)
                    .neutral(0.0)
                    .advanced()
                    .desc("Rounded bezel corner falloff.")
                    .target("crt(img, corner_radius)"),
                ParamSpec::new("crt_brightness", "Brightness", ParamKind::Float, "crt")
                    .range(0.5, 1.8, 0.02)
                    .decimals(2)
                    .default(1.15)
                    .neutral(1.0)
                    .advanced()
                    .desc("Compensates for darkening caused by the phosphor mask.")
                    .target("crt(img, brightness)"),
            ],
        ),
        group(
            "anamorphic",
            "Anamorphic Flare",
            "Horizontal lens flare streaks radiating from bright highlights.",
            "anamorphic",
            "cyan",
            false,
            vec![
                ParamSpec::new("anamorphic_threshold", "Threshold", ParamKind::Int, "anamorphic")
                    .range(0.0, 255.0, 1.0)
                    .default(205)
                    .neutral(255)
                    .desc("Luminance threshold above which highlights emit streaks.")
                    .target("anamorphic(img, threshold)"),
                ParamSpec::new("anamorphic_length", "Length", ParamKind::Int, "anamorphic")
                    .range(4.0, 256.0, 1.0)
                    .default(48)
                    .neutral(4)
                    .desc("Horizontal decay length of the flare streak in pixels.")
                    .target("anamorphic(img, length)"),
                ParamSpec::new("anamorphic_intensity", "Intensity", ParamKind::Float, "anamorphic")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .default(0.75)
                    .neutral(0.0)
                    .desc("Strength of the screen-blended flare.")
                    .target("anamorphic(img, intensity)"),
                ParamSpec::new("anamorphic_tint", "Tint", ParamKind::Hex, "anamorphic")
                    .default("38e8ff")
                    .neutral("ffffff")
                    .desc("Hex color tint for the horizontal flare.")
                    .target("anamorphic(img, tint)"),
            ],
        ),
        group(
            "blueprint",
            "Blueprint Contour",
            "Technical Sobel wireframe and schematic contour rendering.",
            "blueprint",
            "cyan",
            false,
            vec![
                ParamSpec::new("blueprint_threshold", "Threshold", ParamKind::Int, "blueprint")
                    .range(5.0, 220.0, 1.0)
                    .default(48)
                    .neutral(255)
                    .desc("Edge sensitivity threshold.")
                    .target("blueprint(img, threshold)"),
                ParamSpec::new("blueprint_thickness", "Thickness", ParamKind::Int, "blueprint")
                    .range(1.0, 4.0, 1.0)
                    .default(1)
                    .neutral(1)
                    .desc("Dilation thickness of contour lines.")
                    .target("blueprint(img, thickness)"),
                ParamSpec::new("blueprint_line_color", "Line Color", ParamKind::Hex, "blueprint")
                    .default("66e6ff")
                    .neutral("ffffff")
                    .desc("Color of the contour lines.")
                    .target("blueprint(img, line_color)"),
                ParamSpec::new("blueprint_bg_color", "Paper Color", ParamKind::Hex, "blueprint")
                    .default("0a1e3d")
                    .neutral("000000")
                    .desc("Blueprint background color when overlay is off.")
                    .target("blueprint(img, bg_color)"),
                ParamSpec::new("blueprint_overlay", "Overlay Mode", ParamKind::Bool, "blueprint")
                    .default(false)
                    .neutral(false)
                    .desc("Draw wireframe contours on top of the source image.")
                    .target("blueprint(img, overlay)"),
            ],
        ),
        group(
            "datamosh",
            "Datamosh",
            "Macroblock displacement and horizontal chroma subsampling bleed.",
            "datamosh",
            "pink",
            false,
            vec![
                ParamSpec::new("datamosh_block_size", "Block Size", ParamKind::Int, "datamosh")
                    .range(4.0, 64.0, 1.0)
                    .default(16)
                    .neutral(16)
                    .desc("Square macroblock size in pixels.")
                    .target("datamosh(img, block_size)"),
                ParamSpec::new("datamosh_shift", "Shift Amount", ParamKind::Int, "datamosh")
                    .range(0.0, 128.0, 1.0)
                    .default(24)
                    .neutral(0)
                    .desc("Maximum pixel displacement per corrupted block.")
                    .target("datamosh(img, shift_amount)"),
                ParamSpec::new("datamosh_prob", "Corruption", ParamKind::Float, "datamosh")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .default(0.25)
                    .neutral(0.0)
                    .desc("Probability each macroblock is displaced or smeared.")
                    .target("datamosh(img, shift_prob)"),
                ParamSpec::new("datamosh_bleed", "Chroma Bleed", ParamKind::Float, "datamosh")
                    .range(0.0, 1.0, 0.01)
                    .decimals(2)
                    .default(0.5)
                    .neutral(0.0)
                    .desc("Horizontal chroma subsampling smear strength.")
                    .target("datamosh(img, chroma_bleed)"),
                ParamSpec::new("datamosh_seed", "Seed", ParamKind::Int, "datamosh")
                    .range(1.0, 1000.0, 1.0)
                    .default(1)
                    .neutral(1)
                    .advanced()
                    .desc("Random seed for block displacement pattern.")
                    .target("datamosh(img, seed)"),
            ],
        ),
        group(
            "ansi_art",
            "Braille & ANSI",
            "Reconstruct the image as Braille dots, shade blocks, or half-blocks.",
            "ansi_art",
            "green",
            false,
            vec![
                ParamSpec::new("ansi_mode", "Style", ParamKind::Enum, "ansi_art")
                    .choices(&["braille", "blocks", "halfblock"])
                    .default("braille")
                    .neutral("braille")
                    .desc("Cell rendering style: braille dot matrix, bayer shade blocks, or half-blocks.")
                    .target("ansi_art(img, mode)"),
                ParamSpec::new("ansi_cell_size", "Cell Size", ParamKind::Int, "ansi_art")
                    .range(4.0, 32.0, 1.0)
                    .default(10)
                    .neutral(10)
                    .desc("Cell width in pixels.")
                    .target("ansi_art(img, cell_size)"),
                ParamSpec::new("ansi_threshold", "Threshold", ParamKind::Int, "ansi_art")
                    .range(0.0, 255.0, 1.0)
                    .default(120)
                    .neutral(120)
                    .desc("Luminance cutoff for dot/glyph activation.")
                    .target("ansi_art(img, threshold)"),
                ParamSpec::new("ansi_color", "Preserve Color", ParamKind::Bool, "ansi_art")
                    .default(true)
                    .neutral(true)
                    .desc("Keep cell colors instead of monochrome ink.")
                    .target("ansi_art(img, color)"),
                ParamSpec::new("ansi_invert", "Invert", ParamKind::Bool, "ansi_art")
                    .default(false)
                    .neutral(false)
                    .desc("Invert light/dark dot mapping.")
                    .target("ansi_art(img, invert)"),
                ParamSpec::new("ansi_ink", "Ink Color", ParamKind::Hex, "ansi_art")
                    .default("6cff8f")
                    .neutral("6cff8f")
                    .advanced()
                    .desc("Foreground color in monochrome mode.")
                    .target("ansi_art(img, ink_color)"),
                ParamSpec::new("ansi_bg", "Background", ParamKind::Hex, "ansi_art")
                    .default("0a0c10")
                    .neutral("0a0c10")
                    .advanced()
                    .desc("Background color behind glyphs.")
                    .target("ansi_art(img, bg_color)"),
            ],
        ),
        group(
            "auto_outline",
            "Auto Outline",
            "Adds a crisp alpha-aware pixel outline around opaque sprite regions.",
            "auto_outline",
            "cyan",
            false,
            vec![
                ParamSpec::new("outline_color", "Outline Color", ParamKind::Hex, "auto_outline")
                    .default("#000000")
                    .neutral("#000000")
                    .placeholder("#000000")
                    .desc("Hex color for the generated pixel outline.")
                    .target("auto_outline(img, color, mode, threshold)"),
                ParamSpec::new("outline_mode", "Mode", ParamKind::Enum, "auto_outline")
                    .choices(&["four_way", "eight_way", "inner_four", "inner_eight"])
                    .default("four_way")
                    .neutral("four_way")
                    .desc("4-way or 8-way outer outline, or inner border stroke.")
                    .target("auto_outline(img, color, mode, threshold)"),
                ParamSpec::new(
                    "outline_alpha_threshold",
                    "Alpha Cutoff",
                    ParamKind::Int,
                    "auto_outline",
                )
                .range(0.0, 254.0, 1.0)
                .default(128)
                .neutral(128)
                .advanced()
                .desc("Pixels with alpha above this value are treated as solid.")
                .target("auto_outline(img, color, mode, threshold)"),
            ],
        ),
        group(
            "pixel_cleanup",
            "Pixel Cleanup",
            "Removes stray orphan pixels and semi-transparent alpha fringes.",
            "pixel_cleanup",
            "teal",
            false,
            vec![
                ParamSpec::new(
                    "cleanup_orphans",
                    "Remove Orphans",
                    ParamKind::Bool,
                    "pixel_cleanup",
                )
                .default(true)
                .neutral(false)
                .desc("Deletes isolated opaque pixels that have no 4-neighbors.")
                .target("cleanup_orphans(img, threshold)"),
                ParamSpec::new("defringe_enabled", "De-fringe Alpha", ParamKind::Bool, "pixel_cleanup")
                    .default(false)
                    .neutral(false)
                    .desc("Snaps semi-transparent edges and removes background halo pixels.")
                    .target("defringe_alpha(img, bg, threshold)"),
                ParamSpec::new("defringe_color", "Fringe Color", ParamKind::Hex, "pixel_cleanup")
                    .default("#000000")
                    .neutral("#000000")
                    .advanced()
                    .desc("Background color to strip from semi-transparent edge pixels.")
                    .target("defringe_alpha(img, bg, threshold)"),
                ParamSpec::new(
                    "defringe_threshold",
                    "Fringe Tolerance",
                    ParamKind::Int,
                    "pixel_cleanup",
                )
                .range(0.0, 200.0, 1.0)
                .default(40)
                .neutral(40)
                .advanced()
                .desc("Color distance threshold for stripping fringe pixels.")
                .target("defringe_alpha(img, bg, threshold)"),
            ],
        ),
    ]
}

/// A complete snapshot of the studio's parameter state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StudioState {
    /// Parameter key -> value.
    pub values: BTreeMap<String, Value>,
    /// Group id -> enabled.
    pub enabled: BTreeMap<String, bool>,
    /// Custom pipeline order of group ids (empty means schema default order).
    #[serde(default)]
    pub order: Vec<String>,
    /// Per-group opacity mix (0.0 - 1.0, default 1.0).
    #[serde(default)]
    pub mix: BTreeMap<String, f32>,
    /// Per-group blend mode (`normal`, `screen`, `overlay`, `multiply`, `difference`).
    #[serde(default)]
    pub blend: BTreeMap<String, String>,
}

/// The canonical default processing order of effect groups in the pipeline.
pub const DEFAULT_PIPELINE_ORDER: &[&str] = &[
    "transform",
    "tone",
    "color",
    "posterize",
    "pixelate",
    "irregular_pixels",
    "quantize",
    "typewriter",
    "chromatic",
    "glitch",
    "noise",
    "datamosh",
    "neon",
    "blueprint",
    "scanlines",
    "vignette",
    "vhs",
    "crt",
    "halftone",
    "ansi_art",
    "bloom",
    "anamorphic",
    "pixelsort",
    "color_theme",
    "gradient",
    "pixel_cleanup",
    "auto_outline",
];

impl StudioState {
    /// The pristine default state (every parameter + every group).
    pub fn default_state() -> Self {
        let mut values = BTreeMap::new();
        let mut enabled = BTreeMap::new();
        for group in param_groups() {
            enabled.insert(group.id.clone(), group.default_enabled);
            for spec in group.params {
                values.insert(spec.key.clone(), spec.default.clone());
            }
        }
        let order = DEFAULT_PIPELINE_ORDER
            .iter()
            .map(|id| id.to_string())
            .collect();
        Self {
            values,
            enabled,
            order,
            mix: BTreeMap::new(),
            blend: BTreeMap::new(),
        }
    }

    /// Return the effective ordered list of group IDs, containing every schema group exactly once.
    pub fn effective_order(&self) -> Vec<String> {
        let all: Vec<String> = DEFAULT_PIPELINE_ORDER
            .iter()
            .map(|id| id.to_string())
            .collect();
        let mut out = Vec::with_capacity(all.len());
        for id in &self.order {
            if all.iter().any(|g| g == id) && !out.iter().any(|g| g == id) {
                out.push(id.clone());
            }
        }
        for id in all {
            if !out.iter().any(|g| g == &id) {
                out.push(id);
            }
        }
        out
    }

    /// Move a group up (`delta = -1`) or down (`delta = 1`) in the stack.
    pub fn move_group(&mut self, group_id: &str, delta: isize) -> bool {
        let mut ord = self.effective_order();
        let Some(pos) = ord.iter().position(|id| id == group_id) else {
            return false;
        };
        let target = pos as isize + delta;
        if target < 0 || target >= ord.len() as isize {
            return false;
        }
        ord.swap(pos, target as usize);
        self.order = ord;
        true
    }

    pub fn group_mix(&self, group_id: &str) -> f32 {
        self.mix.get(group_id).copied().unwrap_or(1.0).clamp(0.0, 1.0)
    }

    pub fn set_group_mix(&mut self, group_id: &str, mix: f32) {
        let clamped = mix.clamp(0.0, 1.0);
        if (clamped - 1.0).abs() < 1e-4 {
            self.mix.remove(group_id);
        } else {
            self.mix.insert(group_id.to_string(), clamped);
        }
    }

    pub fn group_blend(&self, group_id: &str) -> &str {
        self.blend
            .get(group_id)
            .map(|s| s.as_str())
            .unwrap_or("normal")
    }

    pub fn set_group_blend(&mut self, group_id: &str, mode: &str) {
        let norm = mode.trim().to_ascii_lowercase();
        if norm.is_empty() || norm == "normal" {
            self.blend.remove(group_id);
        } else {
            self.blend.insert(group_id.to_string(), norm);
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn set(&mut self, key: &str, value: impl Into<Value>) {
        self.values.insert(key.to_string(), value.into());
    }

    pub fn is_enabled(&self, group_id: &str) -> bool {
        if let Some(flag) = self.enabled.get(group_id) {
            return *flag;
        }
        param_groups()
            .iter()
            .find(|g| g.id == group_id)
            .map(|g| g.default_enabled)
            .unwrap_or(false)
    }

    pub fn set_enabled(&mut self, group_id: &str, enabled: bool) {
        self.enabled.insert(group_id.to_string(), enabled);
    }

    /// The value a parameter effectively has.
    ///
    /// When the owning group is disabled the parameter contributes its
    /// *neutral* value (the no-op value of the effect) instead of the value
    /// the user picked.
    pub fn effective(&self, key: &str) -> Option<&Value> {
        let spec = spec_for(key)?;
        if self.is_enabled(&spec.group) {
            self.values.get(key)
        } else {
            Some(&spec.neutral)
        }
    }

    /// A hashable, order-stable cache key for this state.
    pub fn signature(&self) -> String {
        let values: Vec<String> = self
            .values
            .iter()
            .map(|(k, v)| format!("{k}={}", render_value(v)))
            .collect();
        let enabled: Vec<String> = self
            .enabled
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        let order = self.effective_order().join(",");
        let mix: Vec<String> = self
            .mix
            .iter()
            .map(|(k, v)| format!("{k}={v:.3}"))
            .collect();
        let blend: Vec<String> = self
            .blend
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        format!(
            "{}|{}|{}|{}|{}",
            values.join(","),
            enabled.join(","),
            order,
            mix.join(","),
            blend.join(",")
        )
    }

    /// JSON payload including the schema tag.
    pub fn to_json(&self) -> Json {
        let mut root = Map::new();
        root.insert("schema".into(), Json::String(SCHEMA_VERSION.into()));
        root.insert(
            "values".into(),
            Json::Object(
                self.values
                    .iter()
                    .map(|(k, v)| (k.clone(), value_to_json(v)))
                    .collect(),
            ),
        );
        root.insert(
            "enabled".into(),
            Json::Object(
                self.enabled
                    .iter()
                    .map(|(k, v)| (k.clone(), Json::Bool(*v)))
                    .collect(),
            ),
        );
        if !self.order.is_empty() {
            root.insert(
                "order".into(),
                Json::Array(self.order.iter().cloned().map(Json::String).collect()),
            );
        }
        if !self.mix.is_empty() {
            root.insert(
                "mix".into(),
                Json::Object(
                    self.mix
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::from(*v as f64)))
                        .collect(),
                ),
            );
        }
        if !self.blend.is_empty() {
            root.insert(
                "blend".into(),
                Json::Object(
                    self.blend
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::String(v.clone())))
                        .collect(),
                ),
            );
        }
        Json::Object(root)
    }

    /// Build a state from a payload; tolerant of unknown / missing keys.
    ///
    /// Never panics: anything unexpected falls back to the default state.
    pub fn from_json(data: &Json) -> Self {
        let mut base = Self::default_state();
        let Some(root) = data.as_object() else {
            return base;
        };
        if let Some(Json::Object(values)) = root.get("values") {
            for (key, raw) in values {
                let Some(spec) = spec_for(key) else { continue };
                base.values.insert(key.clone(), coerce(spec, raw));
            }
        }
        if let Some(Json::Object(enabled)) = root.get("enabled") {
            for (group_id, flag) in enabled {
                if param_groups().iter().any(|g| &g.id == group_id) {
                    base.enabled
                        .insert(group_id.clone(), flag.as_bool().unwrap_or(false));
                }
            }
        }
        if let Some(Json::Array(order)) = root.get("order") {
            let parsed: Vec<String> = order
                .iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .filter(|id| param_groups().iter().any(|g| &g.id == id))
                .collect();
            if !parsed.is_empty() {
                base.order = parsed;
            }
        }
        if let Some(Json::Object(mix)) = root.get("mix") {
            for (group_id, val) in mix {
                if let Some(f) = val.as_f64() {
                    base.set_group_mix(group_id, f as f32);
                }
            }
        }
        if let Some(Json::Object(blend)) = root.get("blend") {
            for (group_id, val) in blend {
                if let Some(s) = val.as_str() {
                    base.set_group_blend(group_id, s);
                }
            }
        }
        base
    }
}

/// Look up a parameter spec by key.
pub fn spec_for(key: &str) -> Option<&'static ParamSpec> {
    // The catalogue is rebuilt on demand; to hand out a `&'static` we leak it
    // once. The catalogue is small and immutable for the process lifetime.
    static CACHE: std::sync::OnceLock<Vec<EffectGroup>> = std::sync::OnceLock::new();
    let groups = CACHE.get_or_init(param_groups);
    groups
        .iter()
        .flat_map(|g| g.params.iter())
        .find(|spec| spec.key == key)
}

/// Canonical, comma separated representation of a color collection.
pub fn hex_list(value: &str) -> Option<Vec<String>> {
    let parts: Vec<String> = value
        .split(',')
        .map(|p| p.trim().trim_start_matches('#').to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

/// Parse a hex color (`#rrggbb`, `rrggbb`, `#rgb`, `rgb`).
pub fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let mut cleaned = value.trim().trim_start_matches('#').to_string();
    if cleaned.len() == 3 {
        cleaned = cleaned.chars().flat_map(|c| [c, c]).collect();
    }
    if cleaned.len() != 6 || !cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&cleaned[0..2], 16).ok()?;
    let g = u8::from_str_radix(&cleaned[2..4], 16).ok()?;
    let b = u8::from_str_radix(&cleaned[4..6], 16).ok()?;
    Some([r, g, b])
}

/// Parse a comma separated list of hex colors.
pub fn parse_palette(value: &str) -> Option<Vec<[u8; 3]>> {
    let parts = hex_list(value)?;
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        out.push(parse_hex(&part)?);
    }
    Some(out)
}

fn render_value(value: &Value) -> String {
    match value {
        Value::Int(v) => v.to_string(),
        Value::Float(v) => format!("{v:.6}"),
        Value::Bool(v) => v.to_string(),
        Value::Text(v) => v.clone(),
        Value::None => String::new(),
    }
}

fn value_to_json(value: &Value) -> Json {
    match value {
        Value::Int(v) => Json::from(*v),
        Value::Float(v) => Json::from(*v),
        Value::Bool(v) => Json::from(*v),
        Value::Text(v) => Json::from(v.clone()),
        Value::None => Json::Null,
    }
}

/// Coerce a raw JSON value to the type implied by the spec.
fn coerce(spec: &ParamSpec, raw: &Json) -> Value {
    if raw.is_null() {
        return spec.default.clone();
    }
    match spec.kind {
        ParamKind::Int => raw
            .as_i64()
            .or_else(|| raw.as_f64().map(|v| v.round() as i64))
            .map(Value::Int)
            .unwrap_or_else(|| spec.default.clone()),
        ParamKind::Float => raw
            .as_f64()
            .map(Value::Float)
            .unwrap_or_else(|| spec.default.clone()),
        ParamKind::Bool => raw
            .as_bool()
            .or_else(|| raw.as_str().and_then(|s| match s {
                "1" | "true" | "yes" | "on" => Some(true),
                "0" | "false" | "no" | "off" => Some(false),
                _ => None,
            }))
            .map(Value::Bool)
            .unwrap_or_else(|| spec.default.clone()),
        ParamKind::Enum => match raw.as_str() {
            Some(text) => {
                if !spec.choices.is_empty() && !spec.choices.iter().any(|c| c == text) {
                    spec.default.clone()
                } else {
                    Value::Text(text.to_string())
                }
            }
            None => spec.default.clone(),
        },
        ParamKind::Hex | ParamKind::Text => raw
            .as_str()
            .map(|s| Value::Text(s.to_string()))
            .unwrap_or_else(|| spec.default.clone()),
        ParamKind::Colors => match raw.as_str() {
            Some(text) => {
                let parts: Vec<String> = text
                    .split(',')
                    .map(|p| p.trim().trim_start_matches('#').to_string())
                    .filter(|p| !p.is_empty())
                    .collect();
                if parts.is_empty() {
                    Value::None
                } else {
                    Value::Text(parts.join(","))
                }
            }
            None => spec.default.clone(),
        },
    }
}

/// Apply a CLI style preset mapping onto `state` (in place).
///
/// The preset documents use engine argument names and list shaped values; this
/// helper understands those shapes and enables the groups a preset activates.
pub fn apply_preset(state: &mut StudioState, preset: &Json) {
    let Some(entries) = preset.as_object() else {
        return;
    };
    for (key, raw) in entries {
        if let Some(enabled) = raw.as_bool() {
            if matches!(
                key.as_str(),
                "transform"
                    | "tone"
                    | "color"
                    | "color_theme"
                    | "posterize"
                    | "pixelate"
                    | "irregular_pixels"
                    | "typewriter"
                    | "quantize"
                    | "chromatic"
                    | "glitch"
                    | "noise"
                    | "neon"
                    | "scanlines"
                    | "vignette"
                    | "vhs"
                    | "halftone"
                    | "bloom"
                    | "pixelsort"
                    | "gradient"
                    | "crt"
                    | "anamorphic"
                    | "blueprint"
                    | "datamosh"
                    | "ansi_art"
            ) {
                state.set_enabled(key, enabled);
                continue;
            }
        }
        match key.as_str() {
            "palette" => {
                if let Some(text) = raw.as_str() {
                    let normalised = hex_list(text)
                        .map(|parts| parts.join(","))
                        .unwrap_or_default();
                    state.set("palette", normalised);
                }
                state.set_enabled("quantize", true);
            }
            "gradient_map" => {
                if let Some(text) = raw.as_str() {
                    let normalised = hex_list(text)
                        .map(|parts| parts.join(","))
                        .unwrap_or_default();
                    let enabled = !normalised.is_empty();
                    state.set("gradient_map", normalised);
                    state.set_enabled("gradient", enabled);
                }
            }
            "bloom" => {
                if let Some(parts) = raw.as_array() {
                    if let Some(v) = parts.first().and_then(|v| v.as_i64()) {
                        state.set("bloom_threshold", v);
                    }
                    if let Some(v) = parts.get(1).and_then(|v| v.as_i64()) {
                        state.set("bloom_radius", v);
                    }
                    if let Some(v) = parts.get(2).and_then(|v| v.as_f64()) {
                        state.set("bloom_intensity", v);
                    }
                }
                state.set_enabled("bloom", true);
            }
            "pixel_sort" => {
                if let Some(parts) = raw.as_array() {
                    if let Some(v) = parts.first().and_then(|v| v.as_str()) {
                        state.set("pixel_sort_direction", v);
                    }
                    if let Some(v) = parts.get(1).and_then(|v| v.as_i64()) {
                        state.set("pixel_sort_threshold", v);
                    }
                    if let Some(v) = parts.get(2).and_then(|v| v.as_str()) {
                        state.set("pixel_sort_mask", v);
                    }
                }
                state.set_enabled("pixelsort", true);
            }
            "halftone" => {
                let value = raw.as_i64().map(Value::Int);
                state.set("halftone", value.clone().unwrap_or(Value::None));
                state.set_enabled("halftone", value.is_some());
            }
            "posterize" => {
                let value = raw.as_i64().map(Value::Int);
                state.set("posterize", value.clone().unwrap_or(Value::None));
                state.set_enabled("posterize", value.is_some());
            }
            "neon_edge" => {
                let value = raw.as_str().map(|s| Value::Text(s.to_string()));
                state.set("neon_edge", value.clone().unwrap_or(Value::None));
                state.set_enabled("neon", value.is_some());
            }
            other => {
                let Some(spec) = spec_for(other) else { continue };
                let coerced = coerce(spec, raw);
                state.set(other, coerced.clone());
                if matches!(
                    spec.group.as_str(),
                    "transform"
                        | "tone"
                        | "posterize"
                        | "color_theme"
                        | "irregular_pixels"
                        | "typewriter"
                        | "neon"
                        | "halftone"
                        | "gradient"
                        | "bloom"
                        | "pixelsort"
                        | "crt"
                        | "anamorphic"
                        | "blueprint"
                        | "datamosh"
                        | "ansi_art"
                ) {
                    state.set_enabled(&spec.group, !coerced.is_none());
                }
            }
        }
    }
}

/// Build a fresh state with `preset` applied.
pub fn state_from_preset(preset: &Json) -> StudioState {
    let mut state = StudioState::default_state();
    apply_preset(&mut state, preset);
    state
}
