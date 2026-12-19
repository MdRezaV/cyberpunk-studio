//! Night-shift palette. Lavender marks selections, mint marks actions and guides.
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

// Surfaces and controls
pub fn bg() -> Rgba {
    rgb(0x10121E)
}

pub fn surface() -> Rgba {
    rgb(0x1B1E30)
}

pub fn card() -> Rgba {
    rgb(0x25293F)
}

pub fn card_muted() -> Rgba {
    rgb(0x171A2B)
}

pub fn popover() -> Rgba {
    surface()
}

pub fn primary() -> Rgba {
    rgb(0xB6A0FF)
}

pub fn primary_hover() -> Rgba {
    rgb(0xCDBDFF)
}

pub fn primary_fg() -> Rgba {
    rgb(0x10121E)
}

pub fn secondary() -> Rgba {
    rgb(0x63E7C2)
}

pub fn fg() -> Rgba {
    rgb(0xEEEEFF)
}

pub fn shadow() -> Rgba {
    rgb(0x0B0C17)
}

// Supporting colors
pub fn border() -> Rgba {
    rgb(0x414560)
}

pub fn border_subtle() -> Rgba {
    rgb(0x30344E)
}

pub fn muted_fg() -> Rgba {
    rgb(0xAEB3CF)
}

pub fn muted_fg_dim() -> Rgba {
    rgb(0x858BAA)
}

pub fn accent() -> Rgba {
    rgb(0x343750)
}

pub fn input_bg() -> Rgba {
    rgb(0x131524)
}

pub fn success() -> Rgba {
    rgb(0x63E7C2)
}

pub fn warning() -> Rgba {
    rgb(0xFFCC80)
}

pub fn destructive() -> Rgba {
    rgb(0xFF819A)
}

pub fn info() -> Rgba {
    rgb(0x83CFFF)
}

pub fn overlay_scrim() -> Hsla {
    hsla(234.0 / 360.0, 0.48, 0.04, 0.76)
}

/// Hard 4px offset pixel shadow.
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

pub fn selected() -> Rgba {rgb(0x3b345d)}
pub fn positive() -> Rgba {rgb(0x203e40)}

use std::sync::{Arc, LazyLock};
use gpui::RenderImage;

pub fn mascot() -> image::RgbaImage {
    image::load_from_memory(include_bytes!("../assets/byte.png")).expect("embedded mascot").into_rgba8()
}

fn scaled(img: image::RgbaImage, scale:u32) -> Arc<RenderImage> {
    let (w,h) = img.dimensions();
    crate::backend::rgba_to_render_image(&image::imageops::resize(&img,w*scale,h*scale,image::imageops::FilterType::Nearest))
}

pub fn mark() -> Arc<RenderImage> {
    static MARK: LazyLock<Arc<RenderImage>> = LazyLock::new(|| scaled(image::load_from_memory(include_bytes!("../assets/mark.png")).expect("embedded logo").into_rgba8(),2));
    MARK.clone()
}

pub fn welcome_art() -> Arc<RenderImage> {
    static ART: LazyLock<Arc<RenderImage>> = LazyLock::new(|| scaled(mascot(),3));
    ART.clone()
}
