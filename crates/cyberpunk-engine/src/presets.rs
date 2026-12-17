//! Built-in visual style presets.
//!
//! Each preset explicitly controls pixelation, quantization, noise, and color
//! grading so it never inherits muddy defaults. Applying a preset resets the
//! state to pristine defaults and then applies the preset cleanly.

use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Canonical presentation order of the built-in presets.
pub const BUILTIN_PRESET_ORDER: &[&str] = &[
    "cyberpunk",
    "retro_wave",
    "blade_runner",
    "dark_mocha",
    "nord",
    "dracula",
    "gameboy_dmg",
    "matrix_code",
    "glitch_core",
    "riso_print",
    "landscape_vivid",
    "clean_sharp",
];

/// The built-in preset definitions.
pub fn builtin_presets() -> BTreeMap<&'static str, Value> {
    let mut map = BTreeMap::new();
    map.insert(
        "cyberpunk",
        json!({
            "pixel_size": 12,
            "colors": 16,
            "saturation": 1.5,
            "dither": "ordered",
            "palette": "0b0716,1a0b2e,3b1254,7b2cbf,ff007f,00f5d4,fee440,ffffff",
            "chromatic": 4,
            "noise": 0.02,
            "vignette": 0.55,
            "scanlines": 0.35,
            "neon_edge": "ff00ff",
            "neon_threshold": 65,
            "neon_radius": 8,
            "bloom": [175, 16, 0.75]
        }),
    );
    map.insert(
        "retro_wave",
        json!({
            "pixel_size": 1,
            "quantize": false,
            "saturation": 1.35,
            "chromatic": 3,
            "noise": 0.02,
            "scanlines": 0.28,
            "vignette": 0.45,
            "bloom": [185, 18, 0.8],
            "gradient_map": "0d0221,261447,6b1d5c,d4286b,ff6c11,ffda77"
        }),
    );
    map.insert(
        "blade_runner",
        json!({
            "pixel_size": 1,
            "quantize": false,
            "saturation": 1.3,
            "chromatic": 4,
            "noise": 0.03,
            "neon_edge": "00e5ff",
            "neon_threshold": 85,
            "neon_radius": 10,
            "bloom": [175, 22, 0.65],
            "vignette": 0.6,
            "gradient_map": "070b14,122238,1f4e5f,e87a3d,ffcf87"
        }),
    );
    map.insert(
        "dark_mocha",
        json!({
            "pixel_size": 3,
            "saturation": 0.95,
            "dither": "ordered",
            "noise": 0.015,
            "vignette": 0.38,
            "bloom": [205, 14, 0.35],
            "palette": "100c0d,20191b,35292c,594448,ad9590,d9c18f,e5a580,f0ba99,f5e6d8,a8bf8a,91b4c7,d98080"
        }),
    );
    map.insert(
        "nord",
        json!({
            "pixel_size": 2,
            "saturation": 1.05,
            "dither": "ordered",
            "noise": 0.015,
            "vignette": 0.25,
            "bloom": [215, 12, 0.35],
            "palette": "2e3440,3b4252,434c5e,4c566a,d8dee9,e5e9f0,eceff4,8fbcbb,88c0d0,81a1c1,5e81ac,bf616a,d08770,ebcb8b,a3be8c,b48ead"
        }),
    );
    map.insert(
        "dracula",
        json!({
            "pixel_size": 2,
            "saturation": 1.25,
            "dither": "ordered",
            "noise": 0.01,
            "vignette": 0.35,
            "bloom": [200, 14, 0.45],
            "palette": "1e1f29,282a36,44475a,6272a4,f8f8f2,bd93f9,ff79c6,8be9fd,50fa7b,ffb86c,ff5555,f1fa8c"
        }),
    );
    map.insert(
        "gameboy_dmg",
        json!({
            "pixel_size": 4,
            "saturation": 0.0,
            "dither": "ordered",
            "noise": 0.0,
            "scanlines": 0.2,
            "palette": "0f380f,306230,8bac0f,9bbc0f"
        }),
    );
    map.insert(
        "matrix_code",
        json!({
            "pixel_size": 2,
            "quantize": false,
            "saturation": 1.0,
            "noise": 0.025,
            "scanlines": 0.42,
            "vignette": 0.55,
            "bloom": [170, 14, 0.65],
            "pixel_sort": ["vertical", 185, "bright"],
            "gradient_map": "000500,002b08,008f11,00ff41,d8ffd8"
        }),
    );
    map.insert(
        "glitch_core",
        json!({
            "pixel_size": 1,
            "quantize": false,
            "saturation": 1.55,
            "chromatic": 8,
            "glitch": 0.28,
            "noise": 0.03,
            "scanlines": 0.35,
            "vhs_tracking": 0.45,
            "vhs_wave_freq": 0.035,
            "pixel_sort": ["horizontal", 145, "bright"]
        }),
    );
    map.insert(
        "riso_print",
        json!({
            "pixel_size": 1,
            "quantize": false,
            "saturation": 1.35,
            "posterize": 4,
            "noise": 0.02,
            "halftone": 5,
            "halftone_angle": 30.0,
            "halftone_grayscale": false,
            "vignette": 0.2
        }),
    );
    map.insert(
        "landscape_vivid",
        json!({
            "pixel_size": 1,
            "quantize": false,
            "saturation": 1.45,
            "chromatic": 1,
            "noise": 0.0,
            "vignette": 0.25,
            "bloom": [205, 20, 0.45]
        }),
    );
    map.insert(
        "clean_sharp",
        json!({
            "pixel_size": 1,
            "quantize": false,
            "saturation": 1.15,
            "noise": 0.0,
            "vignette": 0.15,
            "bloom": [225, 10, 0.22]
        }),
    );
    map
}

/// The raw definition of a built-in preset.
pub fn builtin_preset(name: &str) -> Option<Value> {
    builtin_presets().get(name).cloned()
}

/// Every built-in preset name in presentation order.
pub fn builtin_names() -> Vec<String> {
    BUILTIN_PRESET_ORDER
        .iter()
        .map(|s| s.to_string())
        .collect()
}
