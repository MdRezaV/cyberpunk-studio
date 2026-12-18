//! Headless CLI & batch processor for Cyberpunk Engine.
//!
//! Usage:
//!   cyberpunk-cli <input> -o <output> [options]
//!   cyberpunk-cli --list-presets

use cyberpunk_engine::effects::pixel_art::{scale2x_rgba, scale3x_rgba, scale_nearest_rgba};
use cyberpunk_engine::palette::Palette;
use cyberpunk_engine::params::{state_from_preset, StudioState};
use cyberpunk_engine::pipeline::{process, process_state_rgba, seed_for, EngineParams};
use cyberpunk_engine::presets;
use cyberpunk_engine::sprite::{export_sprite_sheet, SheetLayout};
use image::codecs::gif::{GifEncoder, Repeat};
use image::imageops::FilterType;
use image::{Delay, Frame, ImageEncoder, RgbImage, RgbaImage};
use std::fs::{self, File};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn print_help() {
    println!(
        "\
cyberpunk-cli - headless batch processor & pixel-art tool for Cyberpunk Engine

USAGE:
  cyberpunk-cli <INPUT> [OPTIONS]
  cyberpunk-cli --list-presets
  cyberpunk-cli --list-palettes

ARGS:
  <INPUT>                 Input image file, .aseprite file, or directory

OPTIONS:
  -o, --output <PATH>     Output file (single image) or directory (batch)
  -p, --preset <NAME>     Built-in preset name or path to preset JSON file
  -f, --format <FMT>      Output format: png, jpg, webp, tiff, bmp, gif
  -q, --quality <1-100>   Quality for JPEG/WebP (default: 92)
      --scale <FACTOR>    Resize scale factor (e.g. 0.5 or 2.0)
      --max-edge <PX>     Downscale so longest edge <= PX
      --palette <ID|FILE> Built-in palette id or .gpl/.hex/.pal/.ase file
      --dither <ALG>      none, floydsteinberg, ordered, bayer2, bayer4,
                          atkinson, stucki, jarvis_judice_ninke, blue_noise
      --dither-strength F Scale dithering strength (0.0 - 2.0)
      --oklab             Use perceptual Oklab color matching
      --outline <HEX>     Add alpha-aware 4-way auto-outline in HEX color
      --cleanup-orphans   Remove isolated single opaque pixels
      --upscale <MODE>    Integer factor (2,4,8,16) or scale2x | scale3x
      --sprite-sheet      Export .aseprite input as PNG sprite sheet + JSON
      --frames <N>        Render N animated loop frames (GIF output, default: 1)
      --fps <N>           Frame rate for animated GIF (default: 10)
      --list-presets      List available built-in presets and exit
      --list-palettes     List available built-in pixel-art palettes and exit
  -h, --help              Show this help message"
    );
}

#[derive(Default)]
struct Args {
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    preset: Option<String>,
    format: Option<String>,
    quality: u8,
    scale: Option<f32>,
    max_edge: Option<u32>,
    palette: Option<String>,
    dither: Option<String>,
    dither_strength: Option<f64>,
    oklab: bool,
    outline: Option<String>,
    cleanup_orphans: bool,
    upscale: Option<String>,
    sprite_sheet: bool,
    frames: u32,
    fps: u32,
    list_presets: bool,
    list_palettes: bool,
    help: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        quality: 92,
        frames: 1,
        fps: 10,
        ..Default::default()
    };
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < raw.len() {
        let a = &raw[i];
        let next = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            raw.get(*i)
                .cloned()
                .ok_or_else(|| format!("Missing value for {a}"))
        };
        match a.as_str() {
            "-h" | "--help" => args.help = true,
            "--list-presets" => args.list_presets = true,
            "--list-palettes" => args.list_palettes = true,
            "--oklab" => args.oklab = true,
            "--cleanup-orphans" => args.cleanup_orphans = true,
            "--sprite-sheet" => args.sprite_sheet = true,
            "-o" | "--output" => args.output = Some(PathBuf::from(next(&mut i)?)),
            "-p" | "--preset" => args.preset = Some(next(&mut i)?),
            "-f" | "--format" => args.format = Some(next(&mut i)?.to_ascii_lowercase()),
            "--palette" => args.palette = Some(next(&mut i)?),
            "--dither" => args.dither = Some(next(&mut i)?),
            "--dither-strength" => {
                args.dither_strength = Some(
                    next(&mut i)?
                        .parse::<f64>()
                        .map_err(|_| "Invalid --dither-strength")?
                        .clamp(0.0, 2.0),
                );
            }
            "--outline" => args.outline = Some(next(&mut i)?),
            "--upscale" => args.upscale = Some(next(&mut i)?.to_ascii_lowercase()),
            "-q" | "--quality" => {
                args.quality = next(&mut i)?
                    .parse::<u8>()
                    .map_err(|_| "Invalid --quality (expected 1-100)")?
                    .clamp(1, 100);
            }
            "--scale" => {
                args.scale = Some(
                    next(&mut i)?
                        .parse::<f32>()
                        .map_err(|_| "Invalid --scale")?
                        .clamp(0.05, 8.0),
                );
            }
            "--max-edge" => {
                args.max_edge = Some(
                    next(&mut i)?
                        .parse::<u32>()
                        .map_err(|_| "Invalid --max-edge")?,
                );
            }
            "--frames" => {
                args.frames = next(&mut i)?
                    .parse::<u32>()
                    .map_err(|_| "Invalid --frames")?
                    .clamp(1, 120);
            }
            "--fps" => {
                args.fps = next(&mut i)?
                    .parse::<u32>()
                    .map_err(|_| "Invalid --fps")?
                    .clamp(1, 60);
            }
            flag if flag.starts_with('-') => {
                return Err(format!("Unknown flag: {flag}"));
            }
            pos => {
                if args.input.is_none() {
                    args.input = Some(PathBuf::from(pos));
                } else {
                    return Err(format!("Unexpected argument: {pos}"));
                }
            }
        }
        i += 1;
    }
    Ok(args)
}

fn load_state(preset: Option<&str>) -> Result<StudioState, String> {
    let Some(name) = preset else {
        return Ok(StudioState::default_state());
    };
    let path = Path::new(name);
    if path.exists() {
        let text = fs::read_to_string(path).map_err(|e| format!("Failed reading {name}: {e}"))?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("Invalid preset JSON: {e}"))?;
        if json.get("values").is_some() {
            return Ok(StudioState::from_json(&json));
        }
        return Ok(state_from_preset(&json));
    }
    if let Some(builtin) = presets::builtin_preset(name) {
        return Ok(state_from_preset(&builtin));
    }
    Err(format!("Unknown preset '{name}'. Run --list-presets to see built-ins."))
}

fn resize_if_needed(mut img: RgbImage, scale: Option<f32>, max_edge: Option<u32>) -> RgbImage {
    if let Some(s) = scale {
        if (s - 1.0).abs() > 1e-3 {
            let nw = ((img.width() as f32 * s).round() as u32).max(1);
            let nh = ((img.height() as f32 * s).round() as u32).max(1);
            img = image::imageops::resize(&img, nw, nh, FilterType::Lanczos3);
        }
    }
    if let Some(max) = max_edge {
        let longest = img.width().max(img.height());
        if max > 0 && longest > max {
            let ratio = max as f32 / longest as f32;
            let nw = ((img.width() as f32 * ratio).round() as u32).max(1);
            let nh = ((img.height() as f32 * ratio).round() as u32).max(1);
            img = image::imageops::resize(&img, nw, nh, FilterType::Lanczos3);
        }
    }
    img
}

fn is_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff")
    )
}

fn write_gif_loop(src: &RgbImage, state: &StudioState, frames: u32, fps: u32, out: &Path) -> Result<(), String> {
    let base_seed = seed_for(state);
    let mut file = File::create(out).map_err(|e| e.to_string())?;
    let mut encoder = GifEncoder::new_with_speed(&mut file, 10);
    encoder.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
    let delay = Delay::from_saturating_duration(Duration::from_millis((1000 / fps.max(1)) as u64));

    let base_params = EngineParams::from_state(state);
    for i in 0..frames {
        let phase = (i as f32 / frames as f32) * std::f32::consts::TAU;
        let pulse = 0.5 + 0.5 * phase.sin();
        let mut p = base_params.clone();
        if p.glitch > 0.0 {
            p.glitch = (p.glitch * (0.65 + 0.7 * pulse)).clamp(0.0, 1.0);
        }
        if p.vhs_tracking > 0.0 {
            p.vhs_tracking = (p.vhs_tracking * (0.7 + 0.6 * pulse)).clamp(0.0, 1.0);
        }
        let rendered = process(src, &p, base_seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9)));
        let rgba = RgbaImage::from_fn(rendered.width(), rendered.height(), |x, y| {
            let px = rendered.get_pixel(x, y);
            image::Rgba([px[0], px[1], px[2], 255])
        });
        let frame = Frame::from_parts(rgba, 0, 0, delay);
        encoder.encode_frame(frame).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_single(img: &RgbImage, fmt: &str, quality: u8, out: &Path) -> Result<(), String> {
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    match fmt {
        "jpg" | "jpeg" => {
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(Cursor::new(&mut bytes), quality.clamp(1, 95))
                .write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgb8)
                .map_err(|e| e.to_string())?;
            fs::write(out, bytes).map_err(|e| e.to_string())
        }
        "tiff" | "tif" => img.save_with_format(out, image::ImageFormat::Tiff).map_err(|e| e.to_string()),
        "bmp" => img.save_with_format(out, image::ImageFormat::Bmp).map_err(|e| e.to_string()),
        "webp" => img.save_with_format(out, image::ImageFormat::WebP).map_err(|e| e.to_string()),
        "gif" => img.save_with_format(out, image::ImageFormat::Gif).map_err(|e| e.to_string()),
        _ => img.save_with_format(out, image::ImageFormat::Png).map_err(|e| e.to_string()),
    }
}

fn apply_upscale(img: RgbaImage, mode: Option<&str>) -> Result<RgbaImage, String> {
    let Some(m) = mode else { return Ok(img) };
    match m {
        "scale2x" | "epx2x" => Ok(scale2x_rgba(&img)),
        "scale3x" | "epx3x" => Ok(scale3x_rgba(&img)),
        other => {
            let factor = other
                .trim_end_matches('x')
                .parse::<u32>()
                .map_err(|_| format!("Invalid --upscale mode '{other}'"))?
                .clamp(1, 16);
            Ok(scale_nearest_rgba(&img, factor))
        }
    }
}

fn apply_pixel_art_overrides(state: &mut StudioState, args: &Args) -> Result<(), String> {
    if let Some(pal_arg) = &args.palette {
        let path = Path::new(pal_arg);
        let pal = if path.exists() {
            let bytes = fs::read(path).map_err(|e| format!("Failed reading palette: {e}"))?;
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("palette");
            Palette::from_bytes(name, ext, &bytes)?
        } else {
            Palette::builtin(pal_arg)
                .ok_or_else(|| format!("Unknown palette '{pal_arg}'. Run --list-palettes."))?
        };
        state.set_enabled("quantize", true);
        state.set("palette", pal.to_hex_csv());
    }
    if let Some(d) = &args.dither {
        state.set_enabled("quantize", true);
        state.set("dither", d.as_str());
    }
    if let Some(s) = args.dither_strength {
        state.set("dither_strength", s);
    }
    if args.oklab {
        state.set("quant_metric", "oklab");
    }
    if let Some(hex) = &args.outline {
        state.set_enabled("auto_outline", true);
        state.set("outline_color", hex.as_str());
    }
    if args.cleanup_orphans {
        state.set_enabled("pixel_cleanup", true);
        state.set("cleanup_orphans", true);
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args = parse_args()?;
    if args.help {
        print_help();
        return Ok(());
    }
    if args.list_presets {
        for name in presets::builtin_names() {
            println!("{name}");
        }
        return Ok(());
    }
    if args.list_palettes {
        for id in Palette::builtin_ids() {
            println!("{id}");
        }
        return Ok(());
    }
    let Some(input) = args.input.clone() else {
        print_help();
        return Err("Missing <INPUT> path".into());
    };
    let mut state = load_state(args.preset.as_deref())?;
    apply_pixel_art_overrides(&mut state, &args)?;

    // Handle .aseprite -> sprite sheet + JSON directly
    let in_ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if args.sprite_sheet && (in_ext == "ase" || in_ext == "aseprite") {
        let bytes = fs::read(&input).map_err(|e| e.to_string())?;
        let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("sprite");
        let doc = cyberpunk_engine::decode_aseprite(&bytes, stem)?;
        let out_png = args
            .output
            .clone()
            .unwrap_or_else(|| input.with_file_name(format!("{stem}_sheet.png")));
        let img_name = out_png
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("sheet.png");
        let scale = args
            .upscale
            .as_deref()
            .and_then(|s| s.trim_end_matches('x').parse::<u32>().ok())
            .unwrap_or(1)
            .clamp(1, 16);
        let (sheet, meta) =
            export_sprite_sheet(&doc, img_name, SheetLayout::Horizontal, 0, scale);
        sheet
            .save_with_format(&out_png, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        let json_path = out_png.with_extension("json");
        let json = serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?;
        fs::write(&json_path, json).map_err(|e| e.to_string())?;
        println!("Saved {} and {}", out_png.display(), json_path.display());
        return Ok(());
    }

    if input.is_dir() {
        let out_dir = args
            .output
            .unwrap_or_else(|| input.join("cyberpunk_out"));
        fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
        let fmt = args
            .format
            .as_deref()
            .unwrap_or(if args.frames > 1 { "gif" } else { "png" });
        let mut count = 0usize;
        for entry in fs::read_dir(&input).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if !path.is_file() || !is_image(&path) {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
            let dest = out_dir.join(format!("{stem}.{fmt}"));
            let src = image::open(&path).map_err(|e| e.to_string())?.to_rgb8();
            let src = resize_if_needed(src, args.scale, args.max_edge);
            if args.frames > 1 && fmt == "gif" {
                write_gif_loop(&src, &state, args.frames, args.fps, &dest)?;
            } else {
                let out_img = process(&src, &EngineParams::from_state(&state), seed_for(&state));
                write_single(&out_img, fmt, args.quality, &dest)?;
            }
            println!("{} -> {}", path.display(), dest.display());
            count += 1;
        }
        println!("Processed {count} image(s).");
        return Ok(());
    }

    let fmt = args
        .format
        .clone()
        .or_else(|| {
            args.output
                .as_ref()
                .and_then(|p| p.extension())
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
        })
        .unwrap_or_else(|| if args.frames > 1 { "gif".into() } else { "png".into() });

    let out_path = args.output.unwrap_or_else(|| {
        let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("output");
        input.with_file_name(format!("{stem}_cyberpunk.{fmt}"))
    });

    let src_rgba = if in_ext == "ase" || in_ext == "aseprite" {
        let bytes = fs::read(&input).map_err(|e| e.to_string())?;
        let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("sprite");
        cyberpunk_engine::decode_aseprite(&bytes, stem)?.composite_frame(0)
    } else {
        image::open(&input).map_err(|e| e.to_string())?.to_rgba8()
    };
    if args.frames > 1 && fmt == "gif" {
        let src = RgbImage::from_fn(src_rgba.width(), src_rgba.height(), |x, y| {
            let p = src_rgba.get_pixel(x, y).0;
            image::Rgb([p[0], p[1], p[2]])
        });
        let src = resize_if_needed(src, args.scale, args.max_edge);
        write_gif_loop(&src, &state, args.frames, args.fps, &out_path)?;
    } else {
        let has_alpha = src_rgba.pixels().any(|p| p[3] < 255) || args.outline.is_some() || args.cleanup_orphans;
        if has_alpha || args.upscale.is_some() {
            let rendered = process_state_rgba(&src_rgba, &state);
            let final_rgba = apply_upscale(rendered, args.upscale.as_deref())?;
            if let Some(parent) = out_path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
            }
            if fmt == "png" {
                final_rgba
                    .save_with_format(&out_path, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())?;
            } else {
                let rgb = RgbImage::from_fn(final_rgba.width(), final_rgba.height(), |x, y| {
                    let p = final_rgba.get_pixel(x, y).0;
                    image::Rgb([p[0], p[1], p[2]])
                });
                write_single(&rgb, &fmt, args.quality, &out_path)?;
            }
        } else {
            let src = RgbImage::from_fn(src_rgba.width(), src_rgba.height(), |x, y| {
                let p = src_rgba.get_pixel(x, y).0;
                image::Rgb([p[0], p[1], p[2]])
            });
            let src = resize_if_needed(src, args.scale, args.max_edge);
            let out_img = process(&src, &EngineParams::from_state(&state), seed_for(&state));
            write_single(&out_img, &fmt, args.quality, &out_path)?;
        }
    }
    println!("Saved {}", out_path.display());
    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
