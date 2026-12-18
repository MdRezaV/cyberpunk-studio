//! Writing the processed image to disk.

use cyberpunk_engine::effects::pixel_art::{scale2x_rgba, scale3x_rgba, scale_nearest_rgba};
use cyberpunk_engine::sprite::{export_sprite_sheet, SheetLayout, SpriteDocument};
use image::{ImageEncoder, RgbImage, RgbaImage};
use std::io::Cursor;
use std::path::Path;

/// Integer / pixel-art upscaler applied on export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExportScale {
    #[default]
    X1,
    X2,
    X4,
    X8,
    X16,
    Scale2x,
    Scale3x,
}

impl ExportScale {
    pub fn apply_rgba(self, image: &RgbaImage) -> RgbaImage {
        match self {
            Self::X1 => image.clone(),
            Self::X2 => scale_nearest_rgba(image, 2),
            Self::X4 => scale_nearest_rgba(image, 4),
            Self::X8 => scale_nearest_rgba(image, 8),
            Self::X16 => scale_nearest_rgba(image, 16),
            Self::Scale2x => scale2x_rgba(image),
            Self::Scale3x => scale3x_rgba(image),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X1 => "1x",
            Self::X2 => "2x",
            Self::X4 => "4x",
            Self::X8 => "8x",
            Self::X16 => "16x",
            Self::Scale2x => "EPX 2x",
            Self::Scale3x => "EPX 3x",
        }
    }
}

/// The output formats the studio can write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Png,
    Jpeg,
    WebP,
    Tiff,
    Bmp,
    Gif,
}

impl OutputFormat {
    /// Derive the format from a file extension.
    pub fn from_path(path: &Path) -> Option<OutputFormat> {
        let extension = path.extension()?.to_string_lossy().to_lowercase();
        match extension.as_str() {
            "png" => Some(OutputFormat::Png),
            "jpg" | "jpeg" => Some(OutputFormat::Jpeg),
            "webp" => Some(OutputFormat::WebP),
            "tif" | "tiff" => Some(OutputFormat::Tiff),
            "bmp" => Some(OutputFormat::Bmp),
            "gif" => Some(OutputFormat::Gif),
            _ => None,
        }
    }
}

/// Errors raised while writing an image.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("Could not encode the image: {0}")]
    Encode(String),
    #[error("Could not write the file: {0}")]
    Io(String),
}

/// Encode an image into the requested format.
///
/// `exif` is the raw TIFF payload of the source image; it is embedded when
/// `preserve_exif` is set.
pub fn encode(
    image: &RgbImage,
    format: OutputFormat,
    quality: u8,
    exif: Option<&[u8]>,
    preserve_exif: bool,
) -> Result<Vec<u8>, ExportError> {
    let exif = if preserve_exif { exif } else { None };
    match format {
        OutputFormat::Png => {
            let mut bytes = Vec::new();
            {
                let encoder = image::codecs::png::PngEncoder::new_with_quality(
                    Cursor::new(&mut bytes),
                    image::codecs::png::CompressionType::Default,
                    image::codecs::png::FilterType::Adaptive,
                );
                encoder
                    .write_image(
                        image.as_raw(),
                        image.width(),
                        image.height(),
                        image::ExtendedColorType::Rgb8,
                    )
                    .map_err(|error| ExportError::Encode(error.to_string()))?;
            }
            if let Some(exif) = exif {
                insert_png_exif(&mut bytes, exif);
            }
            Ok(bytes)
        }
        OutputFormat::Jpeg => {
            let quality = quality.clamp(1, 95);
            let mut bytes = Vec::new();
            {
                let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
                    Cursor::new(&mut bytes),
                    quality,
                );
                encoder
                    .write_image(
                        image.as_raw(),
                        image.width(),
                        image.height(),
                        image::ExtendedColorType::Rgb8,
                    )
                    .map_err(|error| ExportError::Encode(error.to_string()))?;
            }
            if let Some(exif) = exif {
                insert_jpeg_exif(&mut bytes, exif);
            }
            Ok(bytes)
        }
        OutputFormat::WebP => {
            let mut bytes = Vec::new();
            {
                let mut cursor = Cursor::new(&mut bytes);
                let mut encoder = image_webp::WebPEncoder::new(&mut cursor);
                let mut params = image_webp::EncoderParams::default();
                params.use_lossy = quality < 100;
                params.lossy_quality = quality.clamp(1, 100);
                encoder.set_params(params);
                if let Some(exif) = exif {
                    encoder.set_exif_metadata(exif.to_vec());
                }
                encoder
                    .encode(
                        image.as_raw(),
                        image.width(),
                        image.height(),
                        image_webp::ColorType::Rgb8,
                    )
                    .map_err(|error| ExportError::Encode(error.to_string()))?;
            }
            Ok(bytes)
        }
        OutputFormat::Tiff => {
            let mut bytes = Vec::new();
            image::codecs::tiff::TiffEncoder::new(Cursor::new(&mut bytes))
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map_err(|error| ExportError::Encode(error.to_string()))?;
            Ok(bytes)
        }
        OutputFormat::Bmp => {
            let mut bytes = Vec::new();
            image::codecs::bmp::BmpEncoder::new(&mut bytes)
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map_err(|error| ExportError::Encode(error.to_string()))?;
            Ok(bytes)
        }
        OutputFormat::Gif => {
            let mut bytes = Vec::new();
            {
                let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut bytes, 10);
                let rgba = image::RgbaImage::from_fn(image.width(), image.height(), |x, y| {
                    let px = image.get_pixel(x, y);
                    image::Rgba([px[0], px[1], px[2], 255])
                });
                encoder
                    .encode_frame(image::Frame::new(rgba))
                    .map_err(|error| ExportError::Encode(error.to_string()))?;
            }
            Ok(bytes)
        }
    }
}

/// Encode an RGBA image preserving transparency where supported (PNG, WebP, TIFF, GIF).
pub fn encode_rgba(
    image: &RgbaImage,
    format: OutputFormat,
    quality: u8,
    exif: Option<&[u8]>,
    preserve_exif: bool,
) -> Result<Vec<u8>, ExportError> {
    let exif = if preserve_exif { exif } else { None };
    match format {
        OutputFormat::Png => {
            let mut bytes = Vec::new();
            {
                let encoder = image::codecs::png::PngEncoder::new_with_quality(
                    Cursor::new(&mut bytes),
                    image::codecs::png::CompressionType::Default,
                    image::codecs::png::FilterType::Adaptive,
                );
                encoder
                    .write_image(
                        image.as_raw(),
                        image.width(),
                        image.height(),
                        image::ExtendedColorType::Rgba8,
                    )
                    .map_err(|error| ExportError::Encode(error.to_string()))?;
            }
            if let Some(exif) = exif {
                insert_png_exif(&mut bytes, exif);
            }
            Ok(bytes)
        }
        OutputFormat::WebP => {
            let mut bytes = Vec::new();
            {
                let mut cursor = Cursor::new(&mut bytes);
                let mut encoder = image_webp::WebPEncoder::new(&mut cursor);
                let mut params = image_webp::EncoderParams::default();
                params.use_lossy = quality < 100;
                params.lossy_quality = quality.clamp(1, 100);
                encoder.set_params(params);
                if let Some(exif) = exif {
                    encoder.set_exif_metadata(exif.to_vec());
                }
                encoder
                    .encode(
                        image.as_raw(),
                        image.width(),
                        image.height(),
                        image_webp::ColorType::Rgba8,
                    )
                    .map_err(|error| ExportError::Encode(error.to_string()))?;
            }
            Ok(bytes)
        }
        OutputFormat::Tiff => {
            let mut bytes = Vec::new();
            image::codecs::tiff::TiffEncoder::new(Cursor::new(&mut bytes))
                .write_image(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|error| ExportError::Encode(error.to_string()))?;
            Ok(bytes)
        }
        OutputFormat::Gif => {
            let mut bytes = Vec::new();
            {
                let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut bytes, 10);
                encoder
                    .encode_frame(image::Frame::new(image.clone()))
                    .map_err(|error| ExportError::Encode(error.to_string()))?;
            }
            Ok(bytes)
        }
        OutputFormat::Jpeg | OutputFormat::Bmp => {
            let rgb = RgbImage::from_fn(image.width(), image.height(), |x, y| {
                let p = image.get_pixel(x, y).0;
                image::Rgb([p[0], p[1], p[2]])
            });
            encode(&rgb, format, quality, exif, preserve_exif)
        }
    }
}

/// Encode an animated GIF from a `SpriteDocument`'s real timeline frames and durations.
pub fn encode_sprite_gif(
    doc: &SpriteDocument,
    fx_state: Option<&cyberpunk_engine::params::StudioState>,
    scale: u32,
) -> Result<Vec<u8>, ExportError> {
    let scale = scale.max(1);
    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut bytes, 10);
        encoder
            .set_repeat(image::codecs::gif::Repeat::Infinite)
            .map_err(|error| ExportError::Encode(error.to_string()))?;
        for i in 0..doc.frames.len() {
            let mut frame = doc.composite_frame(i);
            if let Some(st) = fx_state {
                frame = cyberpunk_engine::process_state_rgba(&frame, st);
            }
            if scale > 1 {
                frame = scale_nearest_rgba(&frame, scale);
            }
            let ms = doc.frames[i].duration_ms.max(10) as u64;
            let delay = image::Delay::from_saturating_duration(std::time::Duration::from_millis(ms));
            encoder
                .encode_frame(image::Frame::from_parts(frame, 0, 0, delay))
                .map_err(|error| ExportError::Encode(error.to_string()))?;
        }
    }
    Ok(bytes)
}

/// Write a sprite sheet PNG and its Aseprite-compatible JSON metadata sidecar.
pub fn write_sprite_sheet(
    doc: &SpriteDocument,
    png_path: &Path,
    layout: SheetLayout,
    padding: u32,
    scale: u32,
) -> Result<(u64, u64), ExportError> {
    let img_name = png_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "sheet.png".into());
    let (sheet, meta) = export_sprite_sheet(doc, &img_name, layout, padding, scale);
    let png_bytes = encode_rgba(&sheet, OutputFormat::Png, 100, None, false)?;
    let json_bytes = serde_json::to_vec_pretty(&meta)
        .map_err(|e| ExportError::Encode(format!("JSON metadata error: {e}")))?;
    let json_path = png_path.with_extension("json");
    write_atomic(png_path, &png_bytes)?;
    write_atomic(&json_path, &json_bytes)?;
    Ok((png_bytes.len() as u64, json_bytes.len() as u64))
}

/// Encode an animated looping GIF from multiple frames with deterministic seed progression.
pub fn encode_gif_loop(
    source: &RgbImage,
    state: &cyberpunk_engine::params::StudioState,
    frames: u32,
    fps: u32,
) -> Result<Vec<u8>, ExportError> {
    let frames = frames.clamp(2, 60);
    let delay = image::Delay::from_saturating_duration(std::time::Duration::from_millis(
        (1000 / fps.max(1)) as u64,
    ));
    let base_seed = cyberpunk_engine::pipeline::seed_for(state);
    let base_params = cyberpunk_engine::pipeline::EngineParams::from_state(state);

    let mut bytes = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut bytes, 10);
        encoder
            .set_repeat(image::codecs::gif::Repeat::Infinite)
            .map_err(|error| ExportError::Encode(error.to_string()))?;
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
            let rendered = cyberpunk_engine::pipeline::process(
                source,
                &p,
                base_seed.wrapping_add((i as u64).wrapping_mul(0x9E37_79B9)),
            );
            let rgba = image::RgbaImage::from_fn(rendered.width(), rendered.height(), |x, y| {
                let px = rendered.get_pixel(x, y);
                image::Rgba([px[0], px[1], px[2], 255])
            });
            encoder
                .encode_frame(image::Frame::from_parts(rgba, 0, 0, delay))
                .map_err(|error| ExportError::Encode(error.to_string()))?;
        }
    }
    Ok(bytes)
}

/// Write the bytes to disk atomically.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| ExportError::Io(error.to_string()))?;
    }
    let temporary = path.with_extension("cyberpunk-tmp");
    std::fs::write(&temporary, bytes).map_err(|error| ExportError::Io(error.to_string()))?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        ExportError::Io(error.to_string())
    })
}

/// Insert an APP1 EXIF segment into an encoded JPEG.
fn insert_jpeg_exif(bytes: &mut Vec<u8>, exif: &[u8]) {
    if bytes.len() < 2 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return;
    }
    let mut segment = Vec::with_capacity(exif.len() + 8);
    segment.extend_from_slice(&[0xFF, 0xE1]);
    let length = (exif.len() + 6) as u16;
    segment.extend_from_slice(&length.to_be_bytes());
    segment.extend_from_slice(b"Exif\0\0");
    segment.extend_from_slice(exif);
    bytes.splice(2..2, segment);
}

/// Insert an `eXIf` chunk into an encoded PNG.
fn insert_png_exif(bytes: &mut Vec<u8>, exif: &[u8]) {
    // The IEND chunk is the last one; the eXIf chunk goes right before it.
    let Some(position) = find_png_chunk(bytes, b"IEND") else {
        return;
    };
    let mut chunk = Vec::with_capacity(exif.len() + 12);
    chunk.extend_from_slice(b"eXIf");
    chunk.extend_from_slice(&(exif.len() as u32).to_be_bytes());
    chunk.extend_from_slice(exif);
    let mut crc_input = Vec::with_capacity(exif.len() + 4);
    crc_input.extend_from_slice(b"eXIf");
    crc_input.extend_from_slice(exif);
    chunk.extend_from_slice(&crc32(&crc_input).to_be_bytes());
    bytes.splice(position..position, chunk);
}

/// The offset of a PNG chunk's data.
fn find_png_chunk(bytes: &[u8], kind: &[u8; 4]) -> Option<usize> {
    let mut position = 8usize;
    while position + 8 <= bytes.len() {
        let length = u32::from_be_bytes([
            bytes[position],
            bytes[position + 1],
            bytes[position + 2],
            bytes[position + 3],
        ]) as usize;
        if &bytes[position + 4..position + 8] == kind {
            return Some(position);
        }
        position += 12 + length;
    }
    None
}

/// The CRC-32 of a buffer (as used by PNG).
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
