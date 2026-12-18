use cyberpunk_engine::sprite::{AnimationTag, SpriteDocument, TagDirection};
use cyberpunk_engine::SheetLayout;
use cyberpunk_studio::export::{
    encode_rgba, encode_sprite_gif, write_sprite_sheet, ExportScale, OutputFormat,
};
use image::{Rgba, RgbaImage};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("cyberpunk_pixel_{tag}_{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn rgba_png_and_webp_preserve_alpha() {
    let mut img = RgbaImage::new(6, 6);
    img.put_pixel(2, 2, Rgba([229, 165, 128, 255]));
    img.put_pixel(0, 0, Rgba([0, 0, 0, 0]));

    for (fmt, quality) in [(OutputFormat::Png, 100), (OutputFormat::WebP, 100)] {
        let bytes = encode_rgba(&img, fmt, quality, None, false).expect("encode rgba");
        let decoded = image::load_from_memory(&bytes).expect("decode").to_rgba8();
        assert_eq!(decoded.get_pixel(0, 0)[3], 0);
        assert_eq!(decoded.get_pixel(2, 2).0, [229, 165, 128, 255]);
    }
}

#[test]
fn export_scale_upscalers_preserve_dimensions() {
    let img = RgbaImage::from_fn(4, 4, |x, y| Rgba([x as u8 * 40, y as u8 * 40, 120, 255]));
    assert_eq!(ExportScale::X1.apply_rgba(&img).dimensions(), (4, 4));
    assert_eq!(ExportScale::X2.apply_rgba(&img).dimensions(), (8, 8));
    assert_eq!(ExportScale::X4.apply_rgba(&img).dimensions(), (16, 16));
    assert_eq!(ExportScale::X8.apply_rgba(&img).dimensions(), (32, 32));
    assert_eq!(ExportScale::X16.apply_rgba(&img).dimensions(), (64, 64));
    assert_eq!(ExportScale::Scale2x.apply_rgba(&img).dimensions(), (8, 8));
    assert_eq!(ExportScale::Scale3x.apply_rgba(&img).dimensions(), (12, 12));
}

#[test]
fn sprite_gif_and_sheet_export_write_valid_artifacts() {
    let mut doc = SpriteDocument::new_blank(8, 8, "bot");
    doc.active_cel_mut()
        .unwrap()
        .put_pixel(3, 3, Rgba([0, 245, 212, 255]));
    doc.add_frame(true);
    doc.frames[1].duration_ms = 80;
    doc.tags.push(AnimationTag {
        name: "idle".into(),
        from_frame: 0,
        to_frame: 1,
        direction: TagDirection::Forward,
    });

    let gif = encode_sprite_gif(&doc, None, 2).expect("encode sprite gif");
    assert!(gif.starts_with(b"GIF8"));

    let dir = temp_dir("sheet");
    let png_path = dir.join("bot_sheet.png");
    let (png_b, json_b) =
        write_sprite_sheet(&doc, &png_path, SheetLayout::Horizontal, 1, 2).expect("write sheet");
    assert!(png_b > 0 && json_b > 0);
    let json_text = std::fs::read_to_string(dir.join("bot_sheet.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(parsed["meta"]["frameTags"][0]["name"], "idle");
    let _ = std::fs::remove_dir_all(&dir);
}
