//! Built-in visual style presets.
//!
//! The definitions mirror the original engine presets: a flat map of engine
//! argument names onto values. Applying a preset resets the state to the
//! pristine defaults and then applies the preset, so a built-in look is always
//! recoverable.

use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Canonical presentation order of the built-in presets.
pub const BUILTIN_PRESET_ORDER: &[&str] = &[
    "nord",
    "dracula",
    "cyberpunk",
    "clean_sharp",
    "landscape_vivid",
    "retro_wave",
    "matrix_code",
    "glitch_core",
];

/// The built-in preset definitions.
pub fn builtin_presets() -> BTreeMap<&'static str, Value> {
    let mut map = BTreeMap::new();
    map.insert(
        "nord",
        json!({
            "palette": "3b4252,434c5e,4c566a,d8dee9,e5e9f0,eceff4,8fbcbb,88c0d0,81a1c1,5e81ac,bf616a,d08770,ebcb8b,a3be8c,b48ead"
        }),
    );
    map.insert(
        "dracula",
        json!({
            "palette": "282a36,44475a,6272a4,f8f8f2,bd93f9,ff79c6,8be9fd,50fa7b,fffb86,ff5555"
        }),
    );
    map.insert(
        "cyberpunk",
        json!({
            "pixel_size": 12,
            "colors": 16,
            "saturation": 1.6,
            "dither": "floydsteinberg",
            "vignette": 0.7,
            "scanlines": 0.4,
            "neon_edge": "ff00ff"
        }),
    );
    map.insert(
        "clean_sharp",
        json!({
            "pixel_size": 1,
            "colors": 64,
            "saturation": 1.1,
            "noise": 0.01,
            "vignette": 0.1,
            "dither": "none"
        }),
    );
    map.insert(
        "landscape_vivid",
        json!({
            "pixel_size": 1,
            "colors": 96,
            "saturation": 1.4,
            "noise": 0.01,
            "vignette": 0.2,
            "dither": "none"
        }),
    );
    map.insert(
        "retro_wave",
        json!({
            "gradient_map": "1a1a2e,16213e,0f3460,e94560,ff6b9d",
            "bloom": [220, 12, 0.7],
            "scanlines": 0.3,
            "vignette": 0.5,
            "saturation": 1.4
        }),
    );
    map.insert(
        "matrix_code",
        json!({
            "gradient_map": "000000,003300,00ff00,ccffcc",
            "pixel_sort": ["vertical", 200, "bright"],
            "noise": 0.03
        }),
    );
    map.insert(
        "glitch_core",
        json!({
            "glitch": 0.4,
            "chromatic": 3,
            "vhs_tracking": 0.6,
            "pixel_sort": ["horizontal", 100, "all"],
            "halftone": 6,
            "saturation": 1.8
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
