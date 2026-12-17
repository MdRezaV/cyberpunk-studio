//! Dark Mocha retro-pixelated theme and embedded Geist Pixel font.
//!
//! 60% Background (#20191B), 30% Surface (#35292C), 10% Warm Peach accents (#E5A580).
//! Sharp corners and hard 4px Deep Espresso (#100C0D) pixel shadows.

use gpui::{hsla, point, px, rgb, App, BoxShadow, Hsla, Rgba};
use std::borrow::Cow;

pub const FONT_FAMILY: &str = "Geist Pixel";
const GEIST_PIXEL_TTF: &[u8] = include_bytes!("../assets/fonts/GeistPixel-Square.ttf");

/// Register the embedded Geist Pixel font with GPUI's text system.
pub fn register_fonts(cx: &App) {
    let _ = cx
        .text_system()
        .add_fonts(vec![Cow::Borrowed(GEIST_PIXEL_TTF)]);
}

// Core Dark Mocha palette
pub fn bg() -> Rgba {
    rgb(0x20191B)
}

pub fn surface() -> Rgba {
    rgb(0x35292C)
}

pub fn card() -> Rgba {
    surface()
}

pub fn card_muted() -> Rgba {
    rgb(0x292023)
}

pub fn popover() -> Rgba {
    surface()
}

pub fn primary() -> Rgba {
    rgb(0xE5A580)
}

pub fn primary_hover() -> Rgba {
    rgb(0xF0BA99)
}

pub fn primary_fg() -> Rgba {
    rgb(0x20191B)
}

pub fn secondary() -> Rgba {
    rgb(0xD9C18F)
}

pub fn fg() -> Rgba {
    rgb(0xF5E6D8)
}

pub fn shadow() -> Rgba {
    rgb(0x100C0D)
}

// Supporting colors
pub fn border() -> Rgba {
    rgb(0x594448)
}

pub fn border_subtle() -> Rgba {
    rgb(0x453538)
}

pub fn muted_fg() -> Rgba {
    rgb(0xAD9590)
}

pub fn muted_fg_dim() -> Rgba {
    rgb(0x7D6965)
}

pub fn accent() -> Rgba {
    rgb(0x46363A)
}

pub fn input_bg() -> Rgba {
    rgb(0x2A2023)
}

pub fn success() -> Rgba {
    rgb(0xA8BF8A)
}

pub fn warning() -> Rgba {
    rgb(0xE5BD75)
}

pub fn destructive() -> Rgba {
    rgb(0xD98080)
}

pub fn info() -> Rgba {
    rgb(0x91B4C7)
}

pub fn overlay_scrim() -> Hsla {
    hsla(345.0 / 360.0, 0.14, 0.06, 0.78)
}

/// Hard 4px offset pixel shadow in Deep Espresso (#100C0D).
pub fn pixel_shadow() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: shadow().into(),
        offset: point(px(4.0), px(4.0)),
        blur_radius: px(0.0),
        spread_radius: px(0.0),
        inset: false,
    }]
}

/// Smaller 2px hard pixel shadow for compact controls.
pub fn pixel_shadow_sm() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: shadow().into(),
        offset: point(px(2.0), px(2.0)),
        blur_radius: px(0.0),
        spread_radius: px(0.0),
        inset: false,
    }]
}
