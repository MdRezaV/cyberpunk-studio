//! Behavioural tests for the Cyberpunk engine.

use cyberpunk_engine::effects::{
    color,
    color_theme::{self, ColorThemeConfig, ThemeDither, ThemeMatchMode, ThemePreset},
    geometry, glow,
    irregular_pixels::{self, IrregularMode, IrregularPixelsConfig},
    noise, pixel_sort,
    typewriter::{
        self, TypewriterColorMode, TypewriterConfig, TypewriterFont, TypewriterLayout,
        TypewriterTextMode,
    },
};
use cyberpunk_engine::params::{self, StudioState, Value};
use cyberpunk_engine::pipeline::{process, EngineParams};
use cyberpunk_engine::presets::{builtin_names, builtin_preset};
use cyberpunk_engine::quantize::{self, Dither, QuantMethod};
use image::RgbImage;

/// A deterministic test image: a colour gradient with a bright block.
fn sample() -> RgbImage {
    let mut image = RgbImage::new(32, 24);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let r = (x * 8) as u8;
        let g = (y * 10) as u8;
        let b = ((x + y) * 4) as u8;
        *pixel = image::Rgb([r, g, b]);
    }
    for y in 4..12 {
        for x in 4..12 {
            image.put_pixel(x, y, image::Rgb([240, 240, 240]));
        }
    }
    image
}

fn pixel_at(image: &RgbImage, x: u32, y: u32) -> [u8; 3] {
    image.get_pixel(x, y).0
}

#[test]
fn saturation_of_one_is_a_no_op() {
    let image = sample();
    assert_eq!(color::saturation(&image, 1.0), image);
}

#[test]
fn saturation_zero_is_greyscale() {
    let image = sample();
    let grey = color::saturation(&image, 0.0);
    for pixel in grey.pixels() {
        assert_eq!(pixel.0[0], pixel.0[1]);
        assert_eq!(pixel.0[1], pixel.0[2]);
    }
}

#[test]
fn saturation_boosts_colour_distance() {
    let image = sample();
    let boosted = color::saturation(&image, 2.0);
    let before = pixel_at(&image, 20, 2);
    let after = pixel_at(&boosted, 20, 2);
    let spread_before = (before[0] as i32 - before[2] as i32).abs();
    let spread_after = (after[0] as i32 - after[2] as i32).abs();
    assert!(spread_after > spread_before);
}

#[test]
fn posterize_reduces_the_colour_depth() {
    let image = sample();
    let posterized = color::posterize(&image, 2);
    for pixel in posterized.pixels() {
        for channel in pixel.0 {
            assert_eq!(channel % 64, 0, "channel {channel} is not a 2 bit value");
        }
    }
    assert_eq!(color::posterize(&image, 8), image);
}

#[test]
fn pixelate_of_one_keeps_the_image() {
    let image = sample();
    assert_eq!(geometry::pixelate(&image, 1), image);
}

#[test]
fn pixelate_reduces_the_number_of_colours() {
    let image = sample();
    let pixelated = geometry::pixelate(&image, 8);
    let mut before = std::collections::HashSet::new();
    let mut after = std::collections::HashSet::new();
    for pixel in image.pixels() {
        before.insert(pixel.0);
    }
    for pixel in pixelated.pixels() {
        after.insert(pixel.0);
    }
    assert!(after.len() < before.len());
    // Every block of 8x8 pixels shares one colour.
    assert_eq!(pixel_at(&pixelated, 0, 0), pixel_at(&pixelated, 7, 7));
}

#[test]
fn chromatic_aberration_shifts_the_channels() {
    let image = sample();
    let shifted = geometry::chromatic_aberration(&image, 3);
    assert_ne!(pixel_at(&image, 10, 5), pixel_at(&shifted, 10, 5));
    assert_eq!(geometry::chromatic_aberration(&image, 0), image);
}

#[test]
fn scanlines_darken_every_second_row() {
    let image = sample();
    let scanned = geometry::scanlines(&image, 0.5);
    for x in 0..32 {
        // Even rows keep their brightness, odd rows fade towards black.
        assert_eq!(pixel_at(&scanned, x, 0), pixel_at(&image, x, 0));
        let odd = pixel_at(&scanned, x, 1);
        let original = pixel_at(&image, x, 1);
        assert!(odd[1] < original[1], "odd rows must be darker");
    }
}

#[test]
fn vignette_darkens_the_corners() {
    let image = sample();
    let vignetted = geometry::vignette(&image, 0.8);
    let centre = pixel_at(&vignetted, 16, 12);
    let corner = pixel_at(&vignetted, 0, 0);
    assert!(corner[0] < centre[0], "the corner must be darker than the centre");
}

#[test]
fn gradient_map_maps_luminance_onto_the_ramp() {
    let image = RgbImage::from_pixel(4, 1, image::Rgb([0, 0, 0]));
    let stops = vec![[0, 0, 0], [255, 0, 0]];
    let mapped = color::gradient_map(&image, &stops);
    assert_eq!(pixel_at(&mapped, 0, 0), [0, 0, 0]);

    let mut bright = RgbImage::from_pixel(4, 1, image::Rgb([255, 255, 255]));
    let mapped = color::gradient_map(&bright, &stops);
    assert_eq!(pixel_at(&mapped, 0, 0), [255, 0, 0]);

    // Fewer than two stops leaves the image untouched.
    bright = RgbImage::from_pixel(4, 1, image::Rgb([10, 20, 30]));
    assert_eq!(color::gradient_map(&bright, &[[1, 2, 3]]), bright);
}

#[test]
fn neon_edge_leaves_flat_images_alone() {
    let flat = RgbImage::from_pixel(16, 16, image::Rgb([30, 30, 30]));
    let result = glow::neon_edge(&flat, [255, 0, 255], 100, 4);
    assert_eq!(result, flat);
}

#[test]
fn neon_edge_lights_up_an_edge() {
    let mut image = RgbImage::from_pixel(16, 16, image::Rgb([10, 10, 10]));
    for y in 0..16 {
        image.put_pixel(8, y, image::Rgb([250, 250, 250]));
    }
    let result = glow::neon_edge(&image, [255, 0, 255], 40, 2);
    let lit = pixel_at(&result, 8, 8);
    assert!(lit[0] > 10, "the edge must glow, got {lit:?}");
}

#[test]
fn bloom_brightens_bright_areas() {
    let mut image = RgbImage::from_pixel(16, 16, image::Rgb([20, 20, 20]));
    image.put_pixel(8, 8, image::Rgb([255, 255, 255]));
    let result = glow::bloom(&image, 200, 4, 1.0);
    assert!(pixel_at(&result, 8, 8)[0] >= 255);
    assert!(pixel_at(&result, 7, 8)[0] > 20, "the halo must bleed");
}

#[test]
fn bloom_of_zero_is_a_no_op() {
    let image = sample();
    assert_eq!(glow::bloom(&image, 200, 8, 0.0), image);
}

#[test]
fn pixel_sort_orders_by_luminance() {
    let mut image = RgbImage::from_pixel(1, 4, image::Rgb([0, 0, 0]));
    image.put_pixel(0, 0, image::Rgb([10, 10, 10]));
    image.put_pixel(0, 1, image::Rgb([250, 250, 250]));
    image.put_pixel(0, 2, image::Rgb([100, 100, 100]));
    image.put_pixel(0, 3, image::Rgb([50, 50, 50]));
    let sorted = pixel_sort::pixel_sort(
        &image,
        pixel_sort::SortDirection::Vertical,
        0,
        pixel_sort::SortMask::All,
    );
    let luma: Vec<u8> = (0..4).map(|y| pixel_at(&sorted, 0, y)[0]).collect();
    assert!(luma.windows(2).all(|pair| pair[0] <= pair[1]), "{luma:?}");
}

#[test]
fn noise_is_reproducible_for_the_same_seed() {
    let image = sample();
    let first = noise::gaussian_noise(&image, 0.2, 42);
    let second = noise::gaussian_noise(&image, 0.2, 42);
    assert_eq!(first, second);
    let other = noise::gaussian_noise(&image, 0.2, 43);
    assert_ne!(first, other);
}

#[test]
fn noise_of_zero_is_a_no_op() {
    let image = sample();
    assert_eq!(noise::gaussian_noise(&image, 0.0, 1), image);
}

#[test]
fn glitch_shifts_rows() {
    let image = sample();
    let glitched = noise::glitch(&image, 1.0, 7);
    assert_ne!(glitched, image);
}

#[test]
fn vhs_tracking_wobbles_the_rows() {
    let image = sample();
    let vhs = noise::vhs_tracking(&image, 1.0, 0.02, 11);
    assert_ne!(vhs, image);
}

#[test]
fn quantizers_respect_the_palette_size() {
    let image = sample();
    for method in [
        QuantMethod::SmartMostUsed,
        QuantMethod::MostUsed,
        QuantMethod::Median,
        QuantMethod::Octree,
    ] {
        let palette = quantize::palette_for(&image, 8, method);
        assert!(!palette.is_empty(), "{method:?} produced no palette");
        assert!(palette.len() <= 8, "{method:?} produced {} colours", palette.len());
    }
}

#[test]
fn quantization_reduces_the_colour_count() {
    let image = sample();
    let mut before = std::collections::HashSet::new();
    for pixel in image.pixels() {
        before.insert(pixel.0);
    }
    let quantized = quantize::quantize_image(&image, 4, Dither::None, None, QuantMethod::SmartMostUsed);
    let mut after = std::collections::HashSet::new();
    for pixel in quantized.pixels() {
        after.insert(pixel.0);
    }
    assert!(after.len() <= 4, "expected at most 4 colours, got {}", after.len());
}

#[test]
fn a_custom_palette_is_honoured() {
    let image = sample();
    let palette = vec![[255, 0, 255], [0, 255, 0]];
    let quantized =
        quantize::quantize_image(&image, 25, Dither::None, Some(&palette), QuantMethod::Auto);
    for pixel in quantized.pixels() {
        assert!(
            pixel.0 == [255, 0, 255] || pixel.0 == [0, 255, 0],
            "unexpected colour {:?}",
            pixel.0
        );
    }
}

#[test]
fn dithering_is_deterministic() {
    let image = sample();
    let first = quantize::quantize_image(&image, 4, Dither::Floydsteinberg, None, QuantMethod::Median);
    let second = quantize::quantize_image(&image, 4, Dither::Floydsteinberg, None, QuantMethod::Median);
    assert_eq!(first, second);
}

#[test]
fn the_default_state_matches_the_schema() {
    let state = StudioState::default_state();
    assert_eq!(state.get("saturation"), Some(&Value::Float(1.0)));
    assert_eq!(state.get("pixel_size"), Some(&Value::Int(10)));
    assert_eq!(state.get("colors"), Some(&Value::Int(25)));
    assert!(state.is_enabled("quantize"));
    assert!(!state.is_enabled("posterize"));
    assert!(!state.is_enabled("neon"));
}

#[test]
fn disabled_groups_fall_back_to_the_neutral_value() {
    let mut state = StudioState::default_state();
    state.set("pixel_size", 40);
    state.set_enabled("pixelate", false);
    let params = EngineParams::from_state(&state);
    assert_eq!(params.pixel_size, 1);
}

#[test]
fn optional_stages_are_skipped_when_disabled() {
    let mut state = StudioState::default_state();
    state.set("posterize", Value::Int(4));
    state.set_enabled("posterize", false);
    let params = EngineParams::from_state(&state);
    assert!(params.posterize.is_none());
}

#[test]
fn the_pipeline_runs_every_enabled_stage() {
    let mut state = StudioState::default_state();
    state.set("posterize", Value::Int(3));
    state.set_enabled("posterize", true);
    state.set("halftone", Value::Int(4));
    state.set_enabled("halftone", true);
    state.set("bloom_threshold", Value::Int(100));
    state.set_enabled("bloom", true);
    state.set("gradient_map", Value::Text("000000,ff00ff".into()));
    state.set_enabled("gradient", true);
    state.set("pixel_sort_direction", Value::Text("horizontal".into()));
    state.set_enabled("pixelsort", true);

    let image = sample();
    let result = cyberpunk_engine::process_state(&image, &state);
    assert_eq!(result.dimensions(), image.dimensions());
    assert_ne!(result, image);
}

#[test]
fn the_pipeline_is_deterministic_for_the_same_state() {
    let image = sample();
    let mut state = StudioState::default_state();
    state.set("noise", Value::Float(0.3));
    let first = cyberpunk_engine::process_state(&image, &state);
    let second = cyberpunk_engine::process_state(&image, &state);
    assert_eq!(first, second);
}

#[test]
fn every_builtin_preset_can_be_applied() {
    for name in builtin_names() {
        let preset = builtin_preset(&name).expect("preset exists");
        let state = params::state_from_preset(&preset);
        let image = sample();
        let result = cyberpunk_engine::process_state(&image, &state);
        assert_eq!(result.dimensions(), image.dimensions(), "preset {name} failed");
    }
}

#[test]
fn the_cyberpunk_preset_enables_the_neon_glow() {
    let preset = builtin_preset("cyberpunk").unwrap();
    let state = params::state_from_preset(&preset);
    assert!(state.is_enabled("neon"));
    assert_eq!(state.get("neon_edge"), Some(&Value::Text("ff00ff".into())));
    assert_eq!(state.get("pixel_size"), Some(&Value::Int(12)));
}

#[test]
fn state_round_trips_through_json() {
    let mut state = StudioState::default_state();
    state.set("saturation", Value::Float(1.8));
    state.set("gradient_map", Value::Text("000000,ffffff".into()));
    state.set_enabled("gradient", true);
    let json = state.to_json();
    let restored = StudioState::from_json(&json);
    assert_eq!(restored.signature(), state.signature());
}

#[test]
fn unknown_keys_are_ignored_when_loading() {
    let json = serde_json::json!({
        "values": { "saturation": 2.0, "not_a_parameter": 5 },
        "enabled": { "quantize": true, "not_a_group": true }
    });
    let state = StudioState::from_json(&json);
    assert_eq!(state.get("saturation"), Some(&Value::Float(2.0)));
    assert!(state.get("not_a_parameter").is_none());
}

#[test]
fn hex_colours_are_parsed_leniently() {
    assert_eq!(params::parse_hex("#ff00ff"), Some([255, 0, 255]));
    assert_eq!(params::parse_hex("ff00ff"), Some([255, 0, 255]));
    assert_eq!(params::parse_hex("#f0f"), Some([255, 0, 255]));
    assert_eq!(params::parse_hex("nonsense"), None);
    assert_eq!(
        params::parse_palette("ff00ff, 00ff00"),
        Some(vec![[255, 0, 255], [0, 255, 0]])
    );
}

#[test]
fn the_engine_clamps_out_of_range_values() {
    let mut state = StudioState::default_state();
    state.set("colors", Value::Int(9000));
    state.set("saturation", Value::Float(99.0));
    let params = EngineParams::from_state(&state);
    assert_eq!(params.colors, 256);
    assert_eq!(params.saturation, 5.0);
}

#[test]
fn process_uses_the_given_parameters() {
    let image = sample();
    let mut params = EngineParams::from_state(&StudioState::default_state());
    params.pixel_size = 1;
    params.noise = 0.0;
    params.glitch = 0.0;
    params.vhs_tracking = 0.0;
    params.saturation = 1.0;
    params.colors = 256;
    params.quant_method = QuantMethod::Auto;
    params.dither = Dither::None;
    params.quantize_enabled = false;
    let result = process(&image, &params, 1);
    assert_eq!(result, image);
}

#[test]
fn irregular_pixels_supports_all_modes_deterministically() {
    let image = sample();
    for mode in [
        IrregularMode::Voronoi,
        IrregularMode::Blocks,
        IrregularMode::Triangles,
        IrregularMode::Hexagons,
        IrregularMode::Diamond,
        IrregularMode::Crystals,
        IrregularMode::Circles,
    ] {
        for min_size in [1, 3] {
            let cfg = IrregularPixelsConfig {
                mode,
                min_size,
                max_size: 12,
                detail: 0.7,
                jitter: 0.8,
                randomness: 0.2,
                outline: 0.0,
                seed: 3,
                ..IrregularPixelsConfig::default()
            };
            let first = irregular_pixels::irregular_pixels(&image, &cfg, 99);
            let second = irregular_pixels::irregular_pixels(&image, &cfg, 99);
            assert_eq!(first, second, "{mode:?} (min={min_size}) must be deterministic");
            assert_eq!(first.dimensions(), image.dimensions());
            assert_ne!(first, image, "{mode:?} should pixelate the gradient");
        }
    }
}

#[test]
fn irregular_pixels_preserves_flat_images_and_adapts_to_detail() {
    let flat = RgbImage::from_pixel(64, 64, image::Rgb([40, 80, 120]));
    for mode in [
        IrregularMode::Voronoi,
        IrregularMode::Blocks,
        IrregularMode::Triangles,
        IrregularMode::Hexagons,
        IrregularMode::Diamond,
        IrregularMode::Crystals,
    ] {
        let cfg = IrregularPixelsConfig {
            mode,
            ..IrregularPixelsConfig::default()
        };
        assert_eq!(irregular_pixels::irregular_pixels(&flat, &cfg, 1), flat);
    }

    // Left half is smooth; right half has fine high-contrast stripes.
    let mixed = RgbImage::from_fn(96, 64, |x, y| {
        if x < 48 {
            image::Rgb([40, 60, 100])
        } else if ((x / 4) + (y / 4)) % 2 == 0 {
            image::Rgb([240, 240, 240])
        } else {
            image::Rgb([20, 20, 20])
        }
    });

    let adaptive = IrregularPixelsConfig {
        mode: IrregularMode::Voronoi,
        min_size: 1,
        max_size: 32,
        detail: 0.9,
        jitter: 0.7,
        randomness: 0.0,
        outline: 0.0,
        seed: 1,
        ..IrregularPixelsConfig::default()
    };
    let coarse = IrregularPixelsConfig {
        detail: 0.0,
        ..adaptive.clone()
    };

    let out_adaptive = irregular_pixels::irregular_pixels(&mixed, &adaptive, 7);
    let out_coarse = irregular_pixels::irregular_pixels(&mixed, &coarse, 7);

    // The smooth left half stays untouched in both; the detailed right half preserves far more contrast when adaptive.
    assert_eq!(pixel_at(&out_adaptive, 8, 8), [40, 60, 100]);
    let right_spread = |img: &RgbImage| -> u32 {
        let mut min_l = 255u8;
        let mut max_l = 0u8;
        for y in 8..56 {
            for x in 56..88 {
                let v = pixel_at(img, x, y)[0];
                min_l = min_l.min(v);
                max_l = max_l.max(v);
            }
        }
        (max_l - min_l) as u32
    };
    assert!(
        right_spread(&out_adaptive) > right_spread(&out_coarse),
        "adaptive detail should keep fine contrast sharper than coarse mode"
    );
}

#[test]
fn irregular_pixels_outline_and_seed_affect_output() {
    let image = sample();
    let base = IrregularPixelsConfig {
        mode: IrregularMode::Blocks,
        min_size: 1,
        max_size: 12,
        detail: 0.7,
        jitter: 0.8,
        randomness: 0.3,
        outline: 0.0,
        seed: 1,
        ..IrregularPixelsConfig::default()
    };
    let other_seed = IrregularPixelsConfig { seed: 2, ..base.clone() };
    let with_outline = IrregularPixelsConfig { outline: 0.6, ..base.clone() };

    let img_base = irregular_pixels::irregular_pixels(&image, &base, 11);
    let img_seed = irregular_pixels::irregular_pixels(&image, &other_seed, 11);
    let img_outline = irregular_pixels::irregular_pixels(&image, &with_outline, 11);

    assert_ne!(img_base, img_seed);
    assert_ne!(img_base, img_outline);
}

#[test]
fn irregular_pixels_schema_and_pipeline_integration() {
    let mut state = StudioState::default_state();
    assert!(!state.is_enabled("irregular_pixels"));
    assert!(EngineParams::from_state(&state).irregular_pixels.is_none());

    state.set_enabled("pixelate", false);
    state.set_enabled("irregular_pixels", true);
    state.set("irregular_mode", Value::Text("hexagons".into()));
    state.set("irregular_min_size", Value::Int(1));
    state.set("irregular_max_size", Value::Int(16));

    let params = EngineParams::from_state(&state);
    let cfg = params.irregular_pixels.expect("irregular_pixels must be active");
    assert_eq!(cfg.mode, IrregularMode::Hexagons);
    assert_eq!(cfg.min_size, 1);
    assert_eq!(cfg.max_size, 16);

    let preset = serde_json::json!({
        "irregular_mode": "blocks",
        "irregular_min_size": 4,
        "irregular_max_size": 24,
        "irregular_detail": 0.8
    });
    let from_preset = params::state_from_preset(&preset);
    assert!(from_preset.is_enabled("irregular_pixels"));

    let out = cyberpunk_engine::process_state(&sample(), &state);
    assert_eq!(out.dimensions(), (32, 24));
}

#[test]
fn typewriter_layouts_and_fonts_are_deterministic() {
    let image = sample();
    for layout in [
        TypewriterLayout::Free,
        TypewriterLayout::Carriage,
        TypewriterLayout::Contour,
    ] {
        for font in [
            TypewriterFont::Typewriter,
            TypewriterFont::Mono,
            TypewriterFont::Pixel,
        ] {
            let cfg = TypewriterConfig {
                layout,
                font,
                size: 8,
                ..TypewriterConfig::default()
            };
            let first = typewriter::typewriter(&image, &cfg, 42);
            let second = typewriter::typewriter(&image, &cfg, 42);
            assert_eq!(first, second, "{layout:?}/{font:?} must be deterministic");
            assert_eq!(first.dimensions(), image.dimensions());
        }
    }
}

#[test]
fn typewriter_reconstructs_dark_and_bright_regions() {
    // Top half is white (should remain mostly clean paper in Classic mode);
    // bottom half is dark (should receive dense ink strokes).
    let split = RgbImage::from_fn(96, 96, |_, y| {
        if y < 48 {
            image::Rgb([250, 250, 250])
        } else {
            image::Rgb([15, 15, 15])
        }
    });

    let cfg = TypewriterConfig {
        layout: TypewriterLayout::Free,
        text_mode: TypewriterTextMode::Phrase,
        chars: "TYPEWRITER ART ".to_string(),
        size: 12,
        density: 1.2,
        color_mode: TypewriterColorMode::Classic,
        ..TypewriterConfig::default()
    };

    let out = typewriter::typewriter(&split, &cfg, 7);
    let avg_luma = |y0: u32, y1: u32| -> f64 {
        let mut sum = 0u64;
        let mut cnt = 0u64;
        for y in y0..y1 {
            for x in 8..88 {
                let p = pixel_at(&out, x, y);
                sum += (p[0] as u64 + p[1] as u64 + p[2] as u64) / 3;
                cnt += 1;
            }
        }
        sum as f64 / cnt as f64
    };

    assert!(
        avg_luma(8, 40) > avg_luma(56, 88) + 25.0,
        "classic typewriter must put denser dark ink on dark areas than bright areas"
    );

    // Inverted dark-canvas mode should put brighter ink on the bright half.
    let dark_cfg = TypewriterConfig {
        color_mode: TypewriterColorMode::PhotoDark,
        ..cfg
    };
    let out_dark = typewriter::typewriter(&split, &dark_cfg, 7);
    let avg_dark_luma = |y0: u32, y1: u32| -> f64 {
        let mut sum = 0u64;
        let mut cnt = 0u64;
        for y in y0..y1 {
            for x in 8..88 {
                let p = pixel_at(&out_dark, x, y);
                sum += (p[0] as u64 + p[1] as u64 + p[2] as u64) / 3;
                cnt += 1;
            }
        }
        sum as f64 / cnt as f64
    };
    assert!(
        avg_dark_luma(8, 40) > avg_dark_luma(56, 88) + 20.0,
        "dark photo mode must illuminate bright areas more than dark shadows"
    );
}

#[test]
fn typewriter_schema_and_pipeline_integration() {
    let mut state = StudioState::default_state();
    assert!(!state.is_enabled("typewriter"));
    assert!(EngineParams::from_state(&state).typewriter.is_none());

    state.set_enabled("pixelate", false);
    state.set_enabled("typewriter", true);
    state.set("typewriter_layout", Value::Text("carriage".into()));
    state.set("typewriter_text_mode", Value::Text("phrase".into()));
    state.set("typewriter_chars", Value::Text("WAKE UP NEO".into()));
    state.set("typewriter_size", Value::Int(10));

    let params = EngineParams::from_state(&state);
    let cfg = params.typewriter.expect("typewriter must be active");
    assert_eq!(cfg.layout, TypewriterLayout::Carriage);
    assert_eq!(cfg.text_mode, TypewriterTextMode::Phrase);
    assert_eq!(cfg.chars, "WAKE UP NEO");
    assert_eq!(cfg.size, 10);

    let preset = serde_json::json!({
        "typewriter_layout": "contour",
        "typewriter_color_mode": "photo_paper",
        "typewriter_chars": "CYBER"
    });
    let from_preset = params::state_from_preset(&preset);
    assert!(from_preset.is_enabled("typewriter"));

    let out = cyberpunk_engine::process_state(&sample(), &state);
    assert_eq!(out.dimensions(), (32, 24));
}

#[test]
fn typewriter_default_charset_includes_full_keyboard_and_smart_mode() {
    let state = StudioState::default_state();
    assert_eq!(
        state.get("typewriter_text_mode"),
        Some(&Value::Text("smart".into()))
    );
    let chars = state
        .get("typewriter_chars")
        .and_then(|v| v.as_text())
        .expect("typewriter_chars exists");
    assert!(chars.contains('A') && chars.contains('Z'));
    assert!(chars.contains('a') && chars.contains('z'));
    assert!(chars.contains('0') && chars.contains('9'));
    assert!(chars.contains('!') && chars.contains('/') && chars.contains('|'));

    // Smart shape mode should reconstruct vertical vs horizontal bars cleanly.
    let vert = RgbImage::from_fn(64, 64, |x, _| {
        if (28..36).contains(&x) {
            image::Rgb([10, 10, 10])
        } else {
            image::Rgb([250, 250, 250])
        }
    });
    let horiz = RgbImage::from_fn(64, 64, |_, y| {
        if (28..36).contains(&y) {
            image::Rgb([10, 10, 10])
        } else {
            image::Rgb([250, 250, 250])
        }
    });
    let cfg = TypewriterConfig {
        text_mode: TypewriterTextMode::Smart,
        size: 14,
        ..TypewriterConfig::default()
    };
    let out_v = typewriter::typewriter(&vert, &cfg, 1);
    let out_h = typewriter::typewriter(&horiz, &cfg, 1);
    assert_ne!(out_v, out_h);

    let box_avg = |img: &RgbImage, x0: u32, y0: u32, x1: u32, y1: u32| -> f64 {
        let mut sum = 0u64;
        let mut cnt = 0u64;
        for y in y0..y1 {
            for x in x0..x1 {
                sum += pixel_at(img, x, y)[0] as u64;
                cnt += 1;
            }
        }
        sum as f64 / cnt as f64
    };

    // Bar region must be significantly darker than the clean paper background.
    assert!(box_avg(&out_v, 26, 8, 38, 56) + 20.0 < box_avg(&out_v, 4, 4, 20, 20));
    assert!(box_avg(&out_h, 8, 26, 56, 38) + 20.0 < box_avg(&out_h, 4, 4, 20, 20));
}

#[test]
fn typewriter_leaves_empty_pixels_in_light_areas() {
    // Light gray region (~205) should automatically stay empty paper at default whitespace,
    // while dark detail still gets typed.
    let light_scene = RgbImage::from_fn(80, 80, |x, y| {
        if (32..48).contains(&x) && (32..48).contains(&y) {
            image::Rgb([20, 20, 20])
        } else {
            image::Rgb([210, 210, 210])
        }
    });
    let cfg = TypewriterConfig {
        whitespace: 0.40,
        ink_wear: 0.0,
        ..TypewriterConfig::default()
    };
    let out = typewriter::typewriter(&light_scene, &cfg, 5);
    // Corner pixels in the light background must remain untouched paper color.
    assert_eq!(
        pixel_at(&out, 4, 4),
        cyberpunk_engine::effects::typewriter::DEFAULT_PAPER_COLOR
    );
    // Dark center block must have ink stamped.
    let mut inked = 0usize;
    for y in 32..48 {
        for x in 32..48 {
            if pixel_at(&out, x, y) != cyberpunk_engine::effects::typewriter::DEFAULT_PAPER_COLOR {
                inked += 1;
            }
        }
    }
    assert!(inked > 30, "dark detail region must still be stamped");
}

#[test]
fn color_theme_strict_mode_uses_only_theme_colors() {
    let image = sample();
    for preset in [
        ThemePreset::Nord,
        ThemePreset::Dracula,
        ThemePreset::Mocha,
        ThemePreset::Cyberpunk,
        ThemePreset::TokyoNight,
        ThemePreset::Catppuccin,
        ThemePreset::Gruvbox,
        ThemePreset::Solarized,
        ThemePreset::Synthwave,
        ThemePreset::Gameboy,
        ThemePreset::Cga,
    ] {
        for dither in [
            ThemeDither::None,
            ThemeDither::Ordered,
            ThemeDither::FloydSteinberg,
        ] {
            let cfg = ColorThemeConfig {
                preset,
                dither,
                allow_shades: false,
                ..ColorThemeConfig::default()
            };
            let allowed: std::collections::HashSet<[u8; 3]> =
                cfg.resolved_palette().into_iter().collect();
            let out = color_theme::color_theme(&image, &cfg);
            assert_eq!(out.dimensions(), image.dimensions());
            for px in out.pixels() {
                assert!(
                    allowed.contains(&px.0),
                    "preset {preset:?} with dither {dither:?} emitted non-theme color {:?}",
                    px.0
                );
            }
        }
    }

    // Custom colors must also be strictly honoured.
    let custom_cfg = ColorThemeConfig {
        preset: ThemePreset::Custom,
        custom_colors: vec![[10, 20, 30], [200, 100, 50]],
        allow_shades: false,
        ..ColorThemeConfig::default()
    };
    let out_custom = color_theme::color_theme(&image, &custom_cfg);
    for px in out_custom.pixels() {
        assert!(px.0 == [10, 20, 30] || px.0 == [200, 100, 50]);
    }
}

#[test]
fn color_theme_shades_and_brightness_adjust_lightness() {
    let image = sample();
    let strict = ColorThemeConfig {
        preset: ThemePreset::Nord,
        allow_shades: false,
        ..ColorThemeConfig::default()
    };
    let shaded = ColorThemeConfig {
        preset: ThemePreset::Nord,
        allow_shades: true,
        shade_strength: 0.85,
        ..ColorThemeConfig::default()
    };
    let brighter = ColorThemeConfig {
        brightness: 0.35,
        ..shaded.clone()
    };

    let out_strict = color_theme::color_theme(&image, &strict);
    let out_shaded = color_theme::color_theme(&image, &shaded);
    let out_bright = color_theme::color_theme(&image, &brighter);

    let mean_luma = |img: &RgbImage| -> f64 {
        let sum: u64 = img.as_raw().iter().map(|&b| b as u64).sum();
        sum as f64 / img.as_raw().len() as f64
    };

    assert_ne!(out_strict, out_shaded);
    assert!(
        mean_luma(&out_bright) > mean_luma(&out_shaded),
        "positive brightness must lighten the themed image"
    );
}

#[test]
fn color_theme_schema_and_pipeline_integration() {
    let mut state = StudioState::default_state();
    assert!(!state.is_enabled("color_theme"));
    assert!(EngineParams::from_state(&state).color_theme.is_none());

    state.set_enabled("color_theme", true);
    state.set("theme_preset", Value::Text("nord".into()));
    state.set("theme_allow_shades", Value::Bool(false));
    state.set("theme_match_mode", Value::Text("hue_priority".into()));

    let params = EngineParams::from_state(&state);
    let cfg = params.color_theme.expect("color_theme must be active");
    assert_eq!(cfg.preset, ThemePreset::Nord);
    assert_eq!(cfg.match_mode, ThemeMatchMode::HuePriority);
    assert!(!cfg.allow_shades);

    let out = cyberpunk_engine::process_state(&sample(), &state);
    let nord: std::collections::HashSet<[u8; 3]> = cfg.resolved_palette().into_iter().collect();
    for px in out.pixels() {
        assert!(
            nord.contains(&px.0),
            "full pipeline with strict Nord theme produced non-Nord pixel {:?}",
            px.0
        );
    }

    let preset = serde_json::json!({
        "theme_preset": "gruvbox",
        "theme_allow_shades": true
    });
    let from_preset = params::state_from_preset(&preset);
    assert!(from_preset.is_enabled("color_theme"));
}

#[test]
fn new_effects_and_pipeline_features_work() {
    use cyberpunk_engine::effects::{
        anamorphic::{anamorphic, AnamorphicConfig},
        ansi_art::{ansi_art, AnsiArtConfig, AnsiMode},
        blueprint::{blueprint, BlueprintConfig},
        color::{tone, ToneConfig},
        crt::{crt, CrtConfig, CrtMask},
        datamosh::{datamosh, DatamoshConfig},
        geometry::{transform, TransformConfig},
        BlendMode,
    };
    use cyberpunk_engine::{histogram, PipelineCache};

    let src = sample();
    assert_eq!(params::param_groups().len(), 25);

    // Transform: rotate90 swaps dimensions, crop shrinks dimensions
    let rot = transform(
        &src,
        &TransformConfig {
            rotate: 90,
            flip_h: true,
            flip_v: false,
            crop_left: 10.0,
            crop_right: 10.0,
            crop_top: 0.0,
            crop_bottom: 0.0,
        },
    );
    assert!(rot.width() == src.height() && rot.height() < src.width());

    // Tone
    let toned = tone(
        &src,
        &ToneConfig {
            exposure: 0.5,
            contrast: 1.2,
            gamma: 0.9,
            temperature: 0.2,
            tint: -0.1,
        },
    );
    assert_eq!(toned.dimensions(), src.dimensions());
    assert_ne!(toned.as_raw(), src.as_raw());

    // CRT
    let crt_out = crt(
        &src,
        &CrtConfig {
            curvature: 0.4,
            mask: CrtMask::Grille,
            mask_strength: 0.5,
            corner_radius: 0.1,
            brightness: 1.15,
        },
    );
    assert_eq!(crt_out.dimensions(), src.dimensions());
    assert_eq!(crt_out.get_pixel(0, 0).0, [0, 0, 0]);

    // Anamorphic
    let flare = anamorphic(
        &src,
        &AnamorphicConfig {
            threshold: 150,
            length: 24,
            intensity: 0.8,
            tint: [0, 255, 255],
        },
    );
    assert_eq!(flare.dimensions(), src.dimensions());

    // Blueprint
    let bp = blueprint(&src, &BlueprintConfig::default());
    assert_eq!(bp.dimensions(), src.dimensions());

    // Datamosh determinism
    let dm1 = datamosh(&src, &DatamoshConfig::default(), 42);
    let dm2 = datamosh(&src, &DatamoshConfig::default(), 42);
    assert_eq!(dm1.as_raw(), dm2.as_raw());

    // ANSI art modes
    for mode in [AnsiMode::Braille, AnsiMode::Blocks, AnsiMode::HalfBlock] {
        let out = ansi_art(
            &src,
            &AnsiArtConfig {
                mode,
                ..Default::default()
            },
        );
        assert_eq!(out.dimensions(), src.dimensions());
    }

    // Reorderable stack & mix/blend
    let mut s = StudioState::default_state();
    s.set_enabled("pixelate", true);
    s.set("pixel_size", 4i64);
    s.set_enabled("blueprint", true);
    s.set_group_mix("blueprint", 0.5);
    s.set_group_blend("blueprint", "screen");
    let before_move = cyberpunk_engine::process_state(&src, &s);
    assert!(s.move_group("blueprint", -1));
    let mut cache = PipelineCache::new();
    let params = EngineParams::from_state(&s);
    let seed = cyberpunk_engine::seed_for(&s);
    let cached1 = cache.process_cached(&src, &params, seed);
    let cached2 = cache.process_cached(&src, &params, seed);
    assert_eq!(cached1.as_raw(), cached2.as_raw());
    assert_eq!(cached1.dimensions(), before_move.dimensions());
    assert_eq!(BlendMode::parse("screen"), BlendMode::Screen);

    // Histogram pixel sum matches image dimensions
    let (r, g, b, l) = histogram(&src);
    let total = src.width() * src.height();
    assert_eq!(r.iter().sum::<u32>(), total);
    assert_eq!(g.iter().sum::<u32>(), total);
    assert_eq!(b.iter().sum::<u32>(), total);
    assert_eq!(l.iter().sum::<u32>(), total);
}

#[test]
fn disabling_all_groups_leaves_the_image_untouched() {
    let image = sample();
    let mut state = StudioState::default_state();
    for group in params::param_groups() {
        state.set_enabled(&group.id, false);
    }
    let out = cyberpunk_engine::process_state(&image, &state);
    assert_eq!(out, image);
}
