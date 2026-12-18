//! Headless CLI & batch processor for Cyberpunk Engine.
//!
//! Usage:
//!   cyberpunk-cli <input> -o <output> [options]
//!   cyberpunk-cli --list-presets

use cyberpunk_engine::params::{state_from_preset, StudioState};
use cyberpunk_engine::pipeline::{process, seed_for, EngineParams};
use cyberpunk_engine::presets;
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
cyberpunk-cli - headless batch processor for Cyberpunk Engine

USAGE:
  cyberpunk-cli <INPUT> [OPTIONS]
  cyberpunk-cli --list-presets

ARGS:
  <INPUT>                 Input image file or directory for batch processing

OPTIONS:
  -o, --output <PATH>     Output file (single image) or directory (batch)
  -p, --preset <NAME>     Built-in preset name or path to preset JSON file
  -f, --format <FMT>      Output format: png, jpg, webp, tiff, bmp, gif
  -q, --quality <1-100>   Quality for JPEG/WebP (default: 92)
      --scale <FACTOR>    Resize scale factor (e.g. 0.5 or 2.0)
      --max-edge <PX>     Downscale so longest edge <= PX
      --frames <N>        Render N animated loop frames (GIF output, default: 1)
      --fps <N>           Frame rate for animated GIF (default: 10)
      --list-presets      List available built-in presets and exit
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
    frames: u32,
    fps: u32,
    list_presets: bool,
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
            "-o" | "--output" => args.output = Some(PathBuf::from(next(&mut i)?)),
            "-p" | "--preset" => args.preset = Some(next(&mut i)?),
            "-f" | "--format" => args.format = Some(next(&mut i)?.to_ascii_lowercase()),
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
    let Some(input) = args.input else {
        print_help();
        return Err("Missing <INPUT> path".into());
    };
    let state = load_state(args.preset.as_deref())?;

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

    let src = image::open(&input).map_err(|e| e.to_string())?.to_rgb8();
    let src = resize_if_needed(src, args.scale, args.max_edge);
    if args.frames > 1 && fmt == "gif" {
        write_gif_loop(&src, &state, args.frames, args.fps, &out_path)?;
    } else {
        let out_img = process(&src, &EngineParams::from_state(&state), seed_for(&state));
        write_single(&out_img, &fmt, args.quality, &out_path)?;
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
