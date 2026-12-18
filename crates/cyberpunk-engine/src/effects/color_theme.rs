//! Color Theme effect: maps an image strictly onto a predefined or custom
//! theme palette, with optional brightness/shade expansion and rich matching controls.

use super::Rgb;
use crate::params::parse_palette;
use image::RgbImage;
use rayon::prelude::*;
use std::sync::OnceLock;

/// Built-in color themes available directly inside the Color Theme effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePreset {
    Nord,
    Dracula,
    Mocha,
    Cyberpunk,
    TokyoNight,
    Catppuccin,
    Gruvbox,
    Solarized,
    Synthwave,
    Gameboy,
    Cga,
    Custom,
}

impl ThemePreset {
    pub fn parse(value: &str) -> Self {
        match value {
            "dracula" => Self::Dracula,
            "mocha" => Self::Mocha,
            "cyberpunk" => Self::Cyberpunk,
            "tokyo_night" => Self::TokyoNight,
            "catppuccin" => Self::Catppuccin,
            "gruvbox" => Self::Gruvbox,
            "solarized" => Self::Solarized,
            "synthwave" => Self::Synthwave,
            "gameboy" => Self::Gameboy,
            "cga" => Self::Cga,
            "custom" => Self::Custom,
            _ => Self::Nord,
        }
    }

    pub fn palette_hex(self) -> &'static str {
        match self {
            Self::Nord => "2e3440,3b4252,434c5e,4c566a,d8dee9,e5e9f0,eceff4,8fbcbb,88c0d0,81a1c1,5e81ac,bf616a,d08770,ebcb8b,a3be8c,b48ead",
            Self::Dracula => "1e1f29,282a36,44475a,6272a4,f8f8f2,bd93f9,ff79c6,8be9fd,50fa7b,ffb86c,ff5555,f1fa8c",
            Self::Mocha => "100c0d,20191b,35292c,594448,ad9590,d9c18f,e5a580,f0ba99,f5e6d8,a8bf8a,91b4c7,d98080",
            Self::Cyberpunk => "0b0716,1a0b2e,3b1254,7b2cbf,ff007f,00f5d4,fee440,ffffff",
            Self::TokyoNight => "1a1b26,24283b,414868,c0caf5,f7768e,ff9e64,e0af68,9ece6a,73daca,7aa2f7,bb9af7",
            Self::Catppuccin => "1e1e2e,313244,45475a,cdd6f4,f38ba8,fab387,f9e2af,a6e3a1,89dceb,89b4fa,cba6f7",
            Self::Gruvbox => "1d2021,282828,3c3836,504945,ebdbb2,cc241d,98971a,d79921,458588,b16286,689d6a,fe8019",
            Self::Solarized => "002b36,073642,586e75,839496,eee8d5,fdf6e3,b58900,cb4b16,dc322f,d33682,6c71c4,268bd2,2aa198,859900",
            Self::Synthwave => "0d0221,261447,6b1d5c,d4286b,ff6c11,ffda77,00f5d4,ffffff",
            Self::Gameboy => "0f380f,306230,8bac0f,9bbc0f",
            Self::Cga => "000000,55ffff,ff55ff,ffffff",
            Self::Custom => DEFAULT_CUSTOM_THEME,
        }
    }
}

pub const DEFAULT_CUSTOM_THEME: &str =
    "2e3440,3b4252,4c566a,d8dee9,88c0d0,81a1c1,bf616a,ebcb8b,a3be8c,b48ead";

/// Color distance metric used when mapping image pixels to theme colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMatchMode {
    Perceptual,
    LumaPriority,
    HuePriority,
    Rgb,
}

impl ThemeMatchMode {
    pub fn parse(value: &str) -> Self {
        match value {
            "luma_priority" => Self::LumaPriority,
            "hue_priority" => Self::HuePriority,
            "rgb" => Self::Rgb,
            _ => Self::Perceptual,
        }
    }
}

/// Optional dithering applied strictly across theme palette colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeDither {
    None,
    Ordered,
    FloydSteinberg,
}

impl ThemeDither {
    pub fn parse(value: &str) -> Self {
        match value {
            "ordered" => Self::Ordered,
            "floydsteinberg" => Self::FloydSteinberg,
            _ => Self::None,
        }
    }
}

/// Full configuration for the Color Theme effect.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorThemeConfig {
    pub preset: ThemePreset,
    pub custom_colors: Vec<Rgb>,
    pub allow_shades: bool,
    pub shade_strength: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub match_mode: ThemeMatchMode,
    pub dither: ThemeDither,
    pub saturation: f32,
    pub hue_bias: f32,
    pub gamma: f32,
    pub shade_steps: u32,
    pub mix: f32,
}

impl Default for ColorThemeConfig {
    fn default() -> Self {
        Self {
            preset: ThemePreset::Nord,
            custom_colors: Vec::new(),
            allow_shades: false,
            shade_strength: 0.65,
            brightness: 0.0,
            contrast: 1.0,
            match_mode: ThemeMatchMode::Perceptual,
            dither: ThemeDither::None,
            saturation: 1.0,
            hue_bias: 0.25,
            gamma: 1.0,
            shade_steps: 0,
            mix: 1.0,
        }
    }
}

impl ColorThemeConfig {
    /// Resolve the active palette colors for this configuration.
    pub fn resolved_palette(&self) -> Vec<Rgb> {
        if self.preset == ThemePreset::Custom && !self.custom_colors.is_empty() {
            return self.custom_colors.clone();
        }
        parse_palette(self.preset.palette_hex())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| vec![[46, 52, 64], [236, 239, 244]])
    }
}

fn srgb_to_linear_lut() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut lut = [0.0f32; 256];
        for (i, slot) in lut.iter_mut().enumerate() {
            let s = i as f32 / 255.0;
            *slot = if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            };
        }
        lut
    })
}

#[inline]
fn linear_to_srgb(u: f32) -> u8 {
    let u = u.clamp(0.0, 1.0);
    let s = if u <= 0.0031308 {
        u * 12.92
    } else {
        1.055 * u.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Convert `[r, g, b]` to CIE L*a*b* (D65).
#[inline]
fn rgb_to_lab(rgb: Rgb) -> [f32; 3] {
    let lut = srgb_to_linear_lut();
    let r = lut[rgb[0] as usize];
    let g = lut[rgb[1] as usize];
    let b = lut[rgb[2] as usize];

    let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = (0.0193339 * r + 0.119_192 * g + 0.9503041 * b) / 1.08883;

    #[inline]
    fn f(t: f32) -> f32 {
        if t > 0.008856 {
            t.cbrt()
        } else {
            7.787 * t + 16.0 / 116.0
        }
    }

    let fx = f(x);
    let fy = f(y);
    let fz = f(z);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Convert CIE L*a*b* (D65) back to sRGB `[r, g, b]`.
#[inline]
fn lab_to_rgb(lab: [f32; 3]) -> Rgb {
    let fy = (lab[0] + 16.0) / 116.0;
    let fx = lab[1] / 500.0 + fy;
    let fz = fy - lab[2] / 200.0;

    #[inline]
    fn inv(f: f32) -> f32 {
        let f3 = f * f * f;
        if f3 > 0.008856 {
            f3
        } else {
            (f - 16.0 / 116.0) / 7.787
        }
    }

    let x = inv(fx) * 0.95047;
    let y = inv(fy);
    let z = inv(fz) * 1.08883;

    let r = 3.2404542 * x - 1.5371385 * y - 0.4985314 * z;
    let g = -0.969_266 * x + 1.8760108 * y + 0.0415560 * z;
    let b = 0.0556434 * x - 0.2040259 * y + 1.0572252 * z;

    [linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(b)]
}

struct PaletteEntry {
    rgb: Rgb,
    lab: [f32; 3],
    chroma: f32,
}

#[inline]
fn pre_adjust_pixel(rgb: Rgb, cfg: &ColorThemeConfig) -> Rgb {
    let brightness = cfg.brightness.clamp(-1.0, 1.0);
    let contrast = cfg.contrast.clamp(0.2, 2.5);
    let gamma = cfg.gamma.clamp(0.3, 2.5);
    let sat = cfg.saturation.clamp(0.0, 2.5);

    let inv_gamma = 1.0 / gamma;
    let mut r = (rgb[0] as f32 / 255.0).powf(inv_gamma);
    let mut g = (rgb[1] as f32 / 255.0).powf(inv_gamma);
    let mut b = (rgb[2] as f32 / 255.0).powf(inv_gamma);

    r = ((r - 0.5) * contrast + 0.5 + brightness).clamp(0.0, 1.0);
    g = ((g - 0.5) * contrast + 0.5 + brightness).clamp(0.0, 1.0);
    b = ((b - 0.5) * contrast + 0.5 + brightness).clamp(0.0, 1.0);

    if (sat - 1.0).abs() > f32::EPSILON {
        let l = 0.299 * r + 0.587 * g + 0.114 * b;
        r = (l + (r - l) * sat).clamp(0.0, 1.0);
        g = (l + (g - l) * sat).clamp(0.0, 1.0);
        b = (l + (b - l) * sat).clamp(0.0, 1.0);
    }

    [
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    ]
}

#[inline]
fn nearest_entry(
    rgb: Rgb,
    lab: [f32; 3],
    entries: &[PaletteEntry],
    mode: ThemeMatchMode,
    hue_bias: f32,
) -> usize {
    let in_chroma = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
    let mut best_idx = 0usize;
    let mut best_dist = f32::INFINITY;

    for (idx, e) in entries.iter().enumerate() {
        let mut dist = match mode {
            ThemeMatchMode::Rgb => {
                let dr = rgb[0] as f32 - e.rgb[0] as f32;
                let dg = rgb[1] as f32 - e.rgb[1] as f32;
                let db = rgb[2] as f32 - e.rgb[2] as f32;
                (dr * dr + dg * dg + db * db) * 0.05
            }
            ThemeMatchMode::Perceptual => {
                let dl = lab[0] - e.lab[0];
                let da = lab[1] - e.lab[1];
                let db = lab[2] - e.lab[2];
                dl * dl + da * da + db * db
            }
            ThemeMatchMode::LumaPriority => {
                let dl = lab[0] - e.lab[0];
                let da = lab[1] - e.lab[1];
                let db = lab[2] - e.lab[2];
                2.4 * dl * dl + da * da + db * db
            }
            ThemeMatchMode::HuePriority => {
                let dl = lab[0] - e.lab[0];
                let da = lab[1] - e.lab[1];
                let db = lab[2] - e.lab[2];
                0.40 * dl * dl + 1.9 * (da * da + db * db)
            }
        };

        // Prefer colorful accents over neutral grays when the source pixel has chroma.
        if hue_bias > 0.0 && in_chroma > 8.0 && e.chroma < 7.0 {
            let penalty = hue_bias * (in_chroma - 8.0) * 1.4;
            dist += penalty * penalty * 0.25;
        }

        if dist < best_dist {
            best_dist = dist;
            best_idx = idx;
        }
    }

    best_idx
}

#[inline]
fn shade_theme_color(
    entry: &PaletteEntry,
    input_lab: [f32; 3],
    shade_strength: f32,
    shade_steps: u32,
) -> Rgb {
    let mut target_l = entry.lab[0] * (1.0 - shade_strength) + input_lab[0] * shade_strength;
    target_l = target_l.clamp(0.0, 100.0);

    if shade_steps >= 2 {
        let levels = (shade_steps - 1) as f32;
        target_l = ((target_l / 100.0 * levels).round() / levels) * 100.0;
    }

    // Taper chroma gently at extreme shadows/highlights so shaded colors don't clip harshly.
    let edge_fade = if target_l < 15.0 {
        (target_l / 15.0).clamp(0.25, 1.0)
    } else if target_l > 88.0 {
        ((100.0 - target_l) / 12.0).clamp(0.2, 1.0)
    } else {
        1.0
    };

    lab_to_rgb([
        target_l,
        entry.lab[1] * edge_fade,
        entry.lab[2] * edge_fade,
    ])
}

const BAYER_4X4: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

/// Map `image` strictly onto the configured color theme palette (or tinted
/// lighter/darker shades of those theme colors when `allow_shades` is enabled).
pub fn color_theme(image: &RgbImage, cfg: &ColorThemeConfig) -> RgbImage {
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return image.clone();
    }

    let mix = cfg.mix.clamp(0.0, 1.0);
    if mix <= 0.0 {
        return image.clone();
    }

    let palette = cfg.resolved_palette();
    let entries: Vec<PaletteEntry> = palette
        .into_iter()
        .map(|rgb| {
            let lab = rgb_to_lab(rgb);
            let chroma = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
            PaletteEntry { rgb, lab, chroma }
        })
        .collect();

    let w = width as usize;
    let h = height as usize;
    let src = image.as_raw();
    let hue_bias = cfg.hue_bias.clamp(0.0, 1.0);
    let shade_strength = cfg.shade_strength.clamp(0.0, 1.0);

    // Pre-adjust source pixels in parallel.
    let mut adjusted = vec![[0u8; 3]; w * h];
    adjusted
        .par_iter_mut()
        .enumerate()
        .for_each(|(idx, slot)| {
            let p = idx * 3;
            *slot = pre_adjust_pixel([src[p], src[p + 1], src[p + 2]], cfg);
        });

    let mut out = RgbImage::new(width, height);

    match cfg.dither {
        ThemeDither::None | ThemeDither::Ordered => {
            let ordered = cfg.dither == ThemeDither::Ordered;
            let spread = (255.0 / (entries.len() as f32).sqrt().max(2.0)) * 0.45;

            out.as_mut()
                .par_chunks_mut(w * 3)
                .enumerate()
                .for_each(|(y, out_row)| {
                    let adj_row = &adjusted[y * w..(y + 1) * w];
                    let src_row = &src[y * w * 3..(y + 1) * w * 3];
                    for x in 0..w {
                        let base_in = adj_row[x];
                        let match_in = if ordered {
                            let threshold = (BAYER_4X4[y & 3][x & 3] / 16.0 - 0.5) * spread;
                            [
                                (base_in[0] as f32 + threshold).round().clamp(0.0, 255.0) as u8,
                                (base_in[1] as f32 + threshold).round().clamp(0.0, 255.0) as u8,
                                (base_in[2] as f32 + threshold).round().clamp(0.0, 255.0) as u8,
                            ]
                        } else {
                            base_in
                        };
                        let match_lab = rgb_to_lab(match_in);
                        let ei = nearest_entry(
                            match_in,
                            match_lab,
                            &entries,
                            cfg.match_mode,
                            hue_bias,
                        );
                        let themed = if cfg.allow_shades && shade_strength > 0.0 {
                            let orig_lab = rgb_to_lab(base_in);
                            shade_theme_color(
                                &entries[ei],
                                orig_lab,
                                shade_strength,
                                cfg.shade_steps,
                            )
                        } else {
                            entries[ei].rgb
                        };

                        let final_rgb = if mix < 1.0 {
                            let orig = [src_row[x * 3], src_row[x * 3 + 1], src_row[x * 3 + 2]];
                            [
                                (orig[0] as f32 * (1.0 - mix) + themed[0] as f32 * mix)
                                    .round()
                                    .clamp(0.0, 255.0) as u8,
                                (orig[1] as f32 * (1.0 - mix) + themed[1] as f32 * mix)
                                    .round()
                                    .clamp(0.0, 255.0) as u8,
                                (orig[2] as f32 * (1.0 - mix) + themed[2] as f32 * mix)
                                    .round()
                                    .clamp(0.0, 255.0) as u8,
                            ]
                        } else {
                            themed
                        };
                        out_row[x * 3] = final_rgb[0];
                        out_row[x * 3 + 1] = final_rgb[1];
                        out_row[x * 3 + 2] = final_rgb[2];
                    }
                });
        }
        ThemeDither::FloydSteinberg => {
            let mut buf: Vec<[f32; 3]> = adjusted
                .iter()
                .map(|c| [c[0] as f32, c[1] as f32, c[2] as f32])
                .collect();
            let out_raw = out.as_mut();

            for y in 0..h {
                for x in 0..w {
                    let idx = y * w + x;
                    let cur = [
                        buf[idx][0].round().clamp(0.0, 255.0) as u8,
                        buf[idx][1].round().clamp(0.0, 255.0) as u8,
                        buf[idx][2].round().clamp(0.0, 255.0) as u8,
                    ];
                    let cur_lab = rgb_to_lab(cur);
                    let ei = nearest_entry(cur, cur_lab, &entries, cfg.match_mode, hue_bias);
                    let chosen = entries[ei].rgb;

                    let er = buf[idx][0] - chosen[0] as f32;
                    let eg = buf[idx][1] - chosen[1] as f32;
                    let eb = buf[idx][2] - chosen[2] as f32;

                    let mut spread_err = |nx: usize, ny: usize, weight: f32| {
                        let ni = ny * w + nx;
                        buf[ni][0] = (buf[ni][0] + er * weight).clamp(0.0, 255.0);
                        buf[ni][1] = (buf[ni][1] + eg * weight).clamp(0.0, 255.0);
                        buf[ni][2] = (buf[ni][2] + eb * weight).clamp(0.0, 255.0);
                    };

                    if x + 1 < w {
                        spread_err(x + 1, y, 7.0 / 16.0);
                    }
                    if y + 1 < h {
                        if x > 0 {
                            spread_err(x - 1, y + 1, 3.0 / 16.0);
                        }
                        spread_err(x, y + 1, 5.0 / 16.0);
                        if x + 1 < w {
                            spread_err(x + 1, y + 1, 1.0 / 16.0);
                        }
                    }

                    let themed = if cfg.allow_shades && shade_strength > 0.0 {
                        let orig_lab = rgb_to_lab(adjusted[idx]);
                        shade_theme_color(&entries[ei], orig_lab, shade_strength, cfg.shade_steps)
                    } else {
                        chosen
                    };

                    let p = idx * 3;
                    if mix < 1.0 {
                        out_raw[p] = (src[p] as f32 * (1.0 - mix) + themed[0] as f32 * mix)
                            .round()
                            .clamp(0.0, 255.0) as u8;
                        out_raw[p + 1] =
                            (src[p + 1] as f32 * (1.0 - mix) + themed[1] as f32 * mix)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                        out_raw[p + 2] =
                            (src[p + 2] as f32 * (1.0 - mix) + themed[2] as f32 * mix)
                                .round()
                                .clamp(0.0, 255.0) as u8;
                    } else {
                        out_raw[p] = themed[0];
                        out_raw[p + 1] = themed[1];
                        out_raw[p + 2] = themed[2];
                    }
                }
            }
        }
    }

    out
}
