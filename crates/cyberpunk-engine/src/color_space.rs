//! Perceptual color space helpers: sRGB <-> Linear <-> Oklab, perceptual
//! distance, and hue-shifted pixel-art ramp generation.

use crate::effects::Rgb;

/// An Oklab color triplet: `l` in `[0, 1]`, `a` and `b` roughly in `[-0.4, 0.4]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert an sRGB triplet (0..=255) to Oklab.
#[inline]
pub fn rgb_to_oklab(rgb: Rgb) -> Oklab {
    rgb_f32_to_oklab([rgb[0] as f32, rgb[1] as f32, rgb[2] as f32])
}

/// Convert an unnormalized sRGB triplet (0.0..=255.0) to Oklab.
#[inline]
pub fn rgb_f32_to_oklab(rgb: [f32; 3]) -> Oklab {
    let r = srgb_to_linear((rgb[0] / 255.0).clamp(0.0, 1.0));
    let g = srgb_to_linear((rgb[1] / 255.0).clamp(0.0, 1.0));
    let b = srgb_to_linear((rgb[2] / 255.0).clamp(0.0, 1.0));

    let l = 0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b;
    let m = 0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b;
    let s = 0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b;

    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();

    Oklab {
        l: 0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        a: 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        b: 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    }
}

/// Convert an Oklab color back to clamped sRGB (0..=255).
#[inline]
pub fn oklab_to_rgb(lab: Oklab) -> Rgb {
    let l_ = lab.l + 0.3963377774 * lab.a + 0.2158037573 * lab.b;
    let m_ = lab.l - 0.1055613458 * lab.a - 0.0638541728 * lab.b;
    let s_ = lab.l - 0.0894841775 * lab.a - 1.2914855480 * lab.b;

    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;

    let r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
    let g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
    let b = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;

    [
        (linear_to_srgb(r.clamp(0.0, 1.0)) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8,
        (linear_to_srgb(g.clamp(0.0, 1.0)) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8,
        (linear_to_srgb(b.clamp(0.0, 1.0)) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8,
    ]
}

/// Squared perceptual Euclidean distance in Oklab space.
#[inline]
pub fn oklab_distance_sq(a: Oklab, b: Oklab) -> f32 {
    let dl = a.l - b.l;
    let da = a.a - b.a;
    let db = a.b - b.b;
    dl * dl + da * da + db * db
}

/// Convert RGB (0..=255) to HSL (`h` in `[0, 360)`, `s`/`l` in `[0, 1]`).
pub fn rgb_to_hsl(rgb: Rgb) -> (f32, f32, f32) {
    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let l = (max + min) * 0.5;
    if delta <= 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let h = if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

/// Convert HSL (`h` in degrees, `s`/`l` in `[0, 1]`) to RGB (0..=255).
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Rgb {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c * 0.5;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Shift hue towards a target hue angle by `amount` degrees (shortest arc).
fn shift_hue_toward(hue: f32, target: f32, amount: f32) -> f32 {
    let diff = (target - hue + 540.0).rem_euclid(360.0) - 180.0;
    let step = diff.signum() * amount.min(diff.abs());
    (hue + step).rem_euclid(360.0)
}

/// Generate a classic hue-shifted pixel-art color ramp around `base`.
///
/// Shadows shift cooler (toward blue-purple ~240°), highlights shift warmer
/// (toward yellow-orange ~50°).
pub fn generate_hue_shifted_ramp(
    base: Rgb,
    steps: usize,
    hue_shift_deg: f32,
    contrast: f32,
) -> Vec<Rgb> {
    let steps = steps.clamp(2, 16);
    let (h, s, l) = rgb_to_hsl(base);
    let contrast = contrast.clamp(0.2, 1.0);
    let hue_shift = hue_shift_deg.clamp(0.0, 90.0);

    let lo_l = (l - 0.36 * contrast).clamp(0.04, 0.45);
    let hi_l = (l + 0.38 * contrast).clamp(0.55, 0.96);

    (0..steps)
        .map(|i| {
            let t = i as f32 / (steps - 1) as f32; // 0 = darkest, 1 = lightest
            let centered = t * 2.0 - 1.0; // -1..=1
            let out_l = lo_l + (hi_l - lo_l) * t;
            let out_s = if centered < 0.0 {
                (s + (-centered) * 0.12).clamp(0.0, 1.0)
            } else {
                (s - centered * 0.18).clamp(0.0, 1.0)
            };
            let out_h = if centered < 0.0 {
                shift_hue_toward(h, 240.0, hue_shift * (-centered))
            } else {
                shift_hue_toward(h, 52.0, hue_shift * centered)
            };
            hsl_to_rgb(out_h, out_s, out_l)
        })
        .collect()
}
