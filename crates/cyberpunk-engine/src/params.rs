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
            vec![ParamSpec::new("pixel_size", "Pixel Size", ParamKind::Int, "pixelate")
                .range(1.0, 64.0, 1.0)
                .unit("px")
                .default(10)
                .neutral(1)
                .desc(
                    "Edge length of one square pixel block. 1 px leaves the image untouched, \
                     larger values give chunkier mosaics.",
                )
                .target("apply_pixelation_effect(img, pixel_size)")],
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
                    .choices(&["none", "floydsteinberg", "ordered"])
                    .default("floydsteinberg")
                    .neutral("none")
                    .desc(
                        "How the extra colors are faked. none keeps hard color edges, \
                         floydsteinberg diffuses the error between neighbouring pixels, \
                         ordered uses a Bayer matrix.",
                    )
                    .target("quantize_image_colors(img, colors, dither, palette)"),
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
    ]
}

/// A complete snapshot of the studio's parameter state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StudioState {
    /// Parameter key -> value.
    pub values: BTreeMap<String, Value>,
    /// Group id -> enabled.
    pub enabled: BTreeMap<String, bool>,
}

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
        Self { values, enabled }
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
        format!("{}|{}", values.join(","), enabled.join(","))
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
                "color"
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
                    "posterize"
                        | "color_theme"
                        | "irregular_pixels"
                        | "typewriter"
                        | "neon"
                        | "halftone"
                        | "gradient"
                        | "bloom"
                        | "pixelsort"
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
