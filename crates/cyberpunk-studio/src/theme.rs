//! Studio color tokens and shared styling helpers.
//!
//! Cooled dark neutral ramp with a single cyan monitor-light accent.

use gpui::{hsla, rgb, Hsla, Rgba};

pub fn bg() -> Rgba {
    rgb(0x101319)
}

pub fn card() -> Rgba {
    rgb(0x171b24)
}

pub fn card_muted() -> Rgba {
    rgb(0x131720)
}

pub fn popover() -> Rgba {
    rgb(0x1c212c)
}

pub fn fg() -> Rgba {
    rgb(0xe8ecf2)
}

pub fn muted_fg() -> Rgba {
    rgb(0x8c96a6)
}

pub fn muted_fg_dim() -> Rgba {
    rgb(0x636c7c)
}

pub fn primary() -> Rgba {
    rgb(0x38d6e8)
}

pub fn primary_fg() -> Rgba {
    rgb(0x10141c)
}

pub fn accent() -> Rgba {
    rgb(0x232936)
}

pub fn border() -> Rgba {
    rgb(0x2a3140)
}

pub fn border_subtle() -> Rgba {
    rgb(0x1f2532)
}

pub fn input_bg() -> Rgba {
    rgb(0x141821)
}

pub fn destructive() -> Rgba {
    rgb(0xe5484d)
}

pub fn overlay_scrim() -> Hsla {
    hsla(220.0 / 360.0, 0.25, 0.05, 0.72)
}

pub fn primary_tint() -> Hsla {
    hsla(186.0 / 360.0, 0.80, 0.56, 0.14)
}
