use cyberpunk_engine::aseprite::{decode_aseprite, encode_aseprite};
use cyberpunk_engine::color_space::{generate_hue_shifted_ramp, oklab_to_rgb, rgb_to_oklab};
use cyberpunk_engine::effects::pixel_art::{
    auto_outline, cleanup_orphans, defringe_alpha, detect_pixel_grid, scale2x_rgba, scale3x_rgba,
    scale_nearest_rgba, smart_pixelate, OutlineMode, PixelizeMethod,
};
use cyberpunk_engine::palette::{IndexedImage, Palette};
use cyberpunk_engine::pipeline::process_state_rgba;
use cyberpunk_engine::quantize::{apply_palette_ex, color_count_rgba, Dither, QuantMetric};
use cyberpunk_engine::sprite::{
    export_sprite_sheet, AnimationTag, LayerBlendMode, Selection, SheetLayout, SpriteDocument,
    TagDirection,
};
use cyberpunk_engine::tools::{
    bresenham_line, clean_pixel_perfect, draw_brush, draw_dither_brush, draw_ellipse, draw_rect,
    draw_shade_brush, flood_fill, lasso_selection, move_pixels, Symmetry,
};
use cyberpunk_engine::StudioState;
use image::{Rgb, RgbImage, Rgba, RgbaImage};

#[test]
fn oklab_roundtrip_is_accurate() {
    for c in [
        [0u8, 0, 0],
        [255, 255, 255],
        [229, 165, 128],
        [53, 41, 44],
        [0, 245, 212],
        [255, 0, 127],
    ] {
        let out = oklab_to_rgb(rgb_to_oklab(c));
        for ch in 0..3 {
            assert!((out[ch] as i32 - c[ch] as i32).abs() <= 1);
        }
    }
}

#[test]
fn hue_shifted_ramp_has_requested_steps() {
    let ramp = generate_hue_shifted_ramp([200, 80, 60], 5, 28.0, 0.8);
    assert_eq!(ramp.len(), 5);
    let lum = |c: [u8; 3]| 0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32;
    assert!(lum(ramp[0]) < lum(ramp[4]));
}

#[test]
fn all_dithering_modes_and_oklab_metric_work() {
    let img = RgbImage::from_fn(24, 24, |x, y| {
        Rgb([(x * 10) as u8, (y * 10) as u8, ((x + y) * 5) as u8])
    });
    let pal = [[16u8, 12, 13], [229, 165, 128], [245, 230, 216], [145, 180, 199]];
    for dither in [
        Dither::None,
        Dither::Floydsteinberg,
        Dither::Ordered,
        Dither::Bayer2,
        Dither::Bayer4,
        Dither::Atkinson,
        Dither::Stucki,
        Dither::JarvisJudiceNinke,
        Dither::BlueNoise,
    ] {
        let out = apply_palette_ex(&img, &pal, dither, 1.0, QuantMetric::Oklab);
        assert_eq!(out.dimensions(), (24, 24));
        for p in out.pixels() {
            assert!(pal.contains(&p.0));
        }
    }
}

#[test]
fn auto_outline_and_orphan_cleanup_work() {
    let mut img = RgbaImage::new(7, 7);
    img.put_pixel(3, 3, Rgba([255, 0, 0, 255]));
    img.put_pixel(4, 3, Rgba([255, 0, 0, 255]));
    let outlined = auto_outline(&img, [0, 0, 0, 255], OutlineMode::FourWay, 128);
    assert_eq!(outlined.get_pixel(2, 3).0, [0, 0, 0, 255]);
    assert_eq!(outlined.get_pixel(3, 2).0, [0, 0, 0, 255]);
    assert_eq!(outlined.get_pixel(2, 2).0[3], 0); // diagonal untouched in 4-way

    let outlined_8 = auto_outline(&img, [0, 0, 0, 255], OutlineMode::EightWay, 128);
    assert_eq!(outlined_8.get_pixel(2, 2).0, [0, 0, 0, 255]);

    let mut noisy = RgbaImage::new(5, 5);
    noisy.put_pixel(0, 0, Rgba([255, 255, 255, 255])); // orphan
    noisy.put_pixel(3, 3, Rgba([255, 255, 255, 255]));
    noisy.put_pixel(4, 3, Rgba([255, 255, 255, 255]));
    let cleaned = cleanup_orphans(&noisy, 128);
    assert_eq!(cleaned.get_pixel(0, 0).0[3], 0);
    assert_eq!(cleaned.get_pixel(3, 3).0[3], 255);

    let mut fringed = RgbaImage::new(2, 1);
    fringed.put_pixel(0, 0, Rgba([250, 250, 250, 120]));
    fringed.put_pixel(1, 0, Rgba([200, 30, 30, 180]));
    let df = defringe_alpha(&fringed, [255, 255, 255], 30);
    assert_eq!(df.get_pixel(0, 0).0[3], 0);
    assert_eq!(df.get_pixel(1, 0).0[3], 255);
}

#[test]
fn smart_pixelate_detect_grid_and_upscalers_work() {
    let base = RgbImage::from_fn(32, 32, |x, y| {
        if ((x / 4) + (y / 4)) % 2 == 0 {
            Rgb([220, 40, 80])
        } else {
            Rgb([20, 40, 90])
        }
    });
    assert_eq!(detect_pixel_grid(&base), 4);
    for method in [
        PixelizeMethod::Nearest,
        PixelizeMethod::Average,
        PixelizeMethod::Mode,
        PixelizeMethod::KMeans,
        PixelizeMethod::EdgeAware,
    ] {
        let out = smart_pixelate(&base, 4, method);
        assert_eq!(out.dimensions(), (32, 32));
    }

    let sprite = RgbaImage::from_fn(4, 4, |x, y| {
        if x == y {
            Rgba([255, 200, 0, 255])
        } else {
            Rgba([0, 0, 0, 0])
        }
    });
    assert_eq!(scale_nearest_rgba(&sprite, 3).dimensions(), (12, 12));
    assert_eq!(scale2x_rgba(&sprite).dimensions(), (8, 8));
    assert_eq!(scale3x_rgba(&sprite).dimensions(), (12, 12));
    assert_eq!(color_count_rgba(&sprite), 1);
}

#[test]
fn rgba_pipeline_preserves_alpha_and_applies_outline() {
    let mut img = RgbaImage::new(10, 10);
    for y in 3..7 {
        for x in 3..7 {
            img.put_pixel(x, y, Rgba([100, 200, 255, 255]));
        }
    }
    let mut state = StudioState::default_state();
    for g in ["pixelate", "quantize", "noise", "vignette", "scanlines"] {
        state.set_enabled(g, false);
    }
    state.set_enabled("auto_outline", true);
    state.set("outline_color", "#ff0055");
    state.set("outline_mode", "four_way");
    let out = process_state_rgba(&img, &state);
    assert_eq!(out.get_pixel(0, 0).0[3], 0);
    assert_eq!(out.get_pixel(2, 4).0, [255, 0, 85, 255]);
    assert_eq!(out.get_pixel(4, 4).0, [100, 200, 255, 255]);
}

#[test]
fn palette_formats_and_indexed_remap_roundtrip() {
    let pal = Palette::builtin("pico8").unwrap();
    assert_eq!(pal.len(), 16);

    let gpl = Palette::from_gpl(&pal.to_gpl()).unwrap();
    assert_eq!(gpl.colors, pal.colors);

    let hex = Palette::from_hex_file("test", &pal.to_hex_file()).unwrap();
    assert_eq!(hex.colors, pal.colors);

    let jasc = Palette::from_jasc_pal("test", &pal.to_jasc_pal()).unwrap();
    assert_eq!(jasc.colors, pal.colors);

    let ase = Palette::from_ase_bytes("test", &pal.to_ase_bytes()).unwrap();
    assert_eq!(ase.colors, pal.colors);

    let mut img = RgbaImage::new(4, 4);
    img.put_pixel(0, 0, Rgba(pal.colors[1]));
    let mut indexed = IndexedImage::from_rgba(&img, pal.clone());
    indexed.set_swatch(1, [12, 34, 56, 255]);
    assert_eq!(indexed.to_rgba().get_pixel(0, 0).0, [12, 34, 56, 255]);

    let mut prunable = pal.clone();
    let removed = prunable.prune_unused(&img);
    assert!(removed >= 14);
}

#[test]
fn sprite_document_layers_frames_onion_skin_and_sheet() {
    let mut doc = SpriteDocument::new_blank(8, 8, "hero");
    doc.active_cel_mut()
        .unwrap()
        .put_pixel(2, 2, Rgba([255, 0, 0, 255]));
    doc.add_layer(Some("Overlay".into()));
    doc.layers[1].blend_mode = LayerBlendMode::Add;
    doc.layers[1].opacity = 0.5;
    doc.active_cel_mut()
        .unwrap()
        .put_pixel(2, 2, Rgba([0, 255, 0, 255]));
    let comp = doc.composite_frame(0);
    assert!(comp.get_pixel(2, 2)[0] > 0 && comp.get_pixel(2, 2)[1] > 0);

    doc.add_frame(false);
    let onion = doc.composite_with_onion_skin(1, 1, 0, 0.4);
    assert!(onion.get_pixel(2, 2)[3] > 0);

    doc.tags.push(AnimationTag {
        name: "idle".into(),
        from_frame: 0,
        to_frame: 1,
        direction: TagDirection::PingPong,
    });
    let (sheet, meta) = export_sprite_sheet(&doc, "hero.png", SheetLayout::Horizontal, 1, 2);
    assert_eq!(sheet.dimensions(), (33, 16));
    assert_eq!(meta.frames.len(), 2);
    assert_eq!(meta.meta.frame_tags.len(), 1);
}

#[test]
fn drawing_tools_work() {
    let mut img = RgbaImage::new(16, 16);
    let sym = Symmetry {
        horizontal: true,
        vertical: false,
        radial_4: false,
    };
    draw_brush(&mut img, 2, 3, [255, 0, 0, 255], 1, sym, None);
    assert_eq!(img.get_pixel(2, 3).0, [255, 0, 0, 255]);
    assert_eq!(img.get_pixel(13, 3).0, [255, 0, 0, 255]);

    assert_eq!(clean_pixel_perfect(&[(0, 0), (1, 0), (1, 1), (2, 1)]).len(), 3);
    assert!(bresenham_line(0, 0, 5, 5).len() == 6);

    draw_rect(&mut img, 4, 4, 10, 10, [0, 255, 0, 255], false, 1, Symmetry::default(), None);
    flood_fill(&mut img, 6, 6, [0, 0, 255, 255], true, None);
    assert_eq!(img.get_pixel(6, 6).0, [0, 0, 255, 255]);
    assert_eq!(img.get_pixel(0, 0).0[3], 0);

    draw_ellipse(&mut img, 0, 0, 7, 7, [255, 255, 0, 255], true, Symmetry::default(), None);
    draw_dither_brush(&mut img, 12, 12, [255, 255, 255, 255], [0, 0, 0, 255], 4, Symmetry::default(), None);
    draw_shade_brush(&mut img, 6, 6, 2, true, 40, Symmetry::default(), None);

    let sel = lasso_selection(&[(0, 0), (8, 0), (8, 8), (0, 8)], 16, 16).unwrap();
    assert!(sel.contains(4, 4));
    assert!(!sel.contains(12, 12));

    let rect_sel = Selection::rect(5, 5, 3, 3);
    move_pixels(&mut img, 2, 0, Some(&rect_sel));
}

#[test]
fn aseprite_encode_decode_roundtrip() {
    let mut doc = SpriteDocument::new_blank(12, 10, "slime");
    doc.frames[0].duration_ms = 120;
    doc.active_cel_mut()
        .unwrap()
        .put_pixel(3, 4, Rgba([229, 165, 128, 255]));
    doc.add_layer(Some("Outline".into()));
    doc.layers[1].blend_mode = LayerBlendMode::Multiply;
    doc.layers[1].opacity = 0.8;
    doc.active_cel_mut()
        .unwrap()
        .put_pixel(2, 4, Rgba([16, 12, 13, 255]));
    doc.add_frame(true);
    doc.frames[1].duration_ms = 160;
    doc.tags.push(AnimationTag {
        name: "bounce".into(),
        from_frame: 0,
        to_frame: 1,
        direction: TagDirection::Forward,
    });

    let bytes = encode_aseprite(&doc).expect("encode aseprite");
    let decoded = decode_aseprite(&bytes, "slime").expect("decode aseprite");

    assert_eq!(decoded.width, 12);
    assert_eq!(decoded.height, 10);
    assert_eq!(decoded.layers.len(), 2);
    assert_eq!(decoded.layers[1].name, "Outline");
    assert_eq!(decoded.layers[1].blend_mode, LayerBlendMode::Multiply);
    assert_eq!(decoded.frames.len(), 2);
    assert_eq!(decoded.frames[0].duration_ms, 120);
    assert_eq!(decoded.frames[1].duration_ms, 160);
    assert_eq!(decoded.tags.len(), 1);
    assert_eq!(decoded.tags[0].name, "bounce");
    assert_eq!(
        decoded.layers[0].cels[0].as_ref().unwrap().get_pixel(3, 4).0,
        [229, 165, 128, 255]
    );
    assert_eq!(
        decoded.layers[1].cels[1].as_ref().unwrap().get_pixel(2, 4).0,
        [16, 12, 13, 255]
    );
}
