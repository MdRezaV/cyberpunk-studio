//! Pure-Rust image loading, preview rendering, and export operations.

use crate::export::{self, OutputFormat};
use crate::session::{self, Session};
use crate::storage::{Storage, WindowState};
use cyberpunk_engine::params::StudioState;
use gpui::RenderImage;
use image::imageops::FilterType;
use image::{Frame, ImageEncoder, RgbImage, RgbaImage};
use smallvec::smallvec;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// Information about the open image.
#[derive(Clone, Debug)]
pub struct ImageInfo {
    pub path: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// A rendered preview.
#[derive(Clone, Debug)]
pub struct PreviewPayload {
    /// The encoded PNG bytes of the preview (used by headless tests).
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// How long the render took, in milliseconds.
    pub duration_ms: u64,
}

/// A rendered GPU-ready preview.
#[derive(Clone)]
pub struct RenderedPreview {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
}

/// The result of an export.
#[derive(Clone, Debug)]
pub struct ExportInfo {
    pub path: String,
    pub bytes: u64,
}

/// The application state shared by the backend operations.
pub struct AppState {
    pub session: Session,
    pub storage: Storage,
    pub window: std::sync::Mutex<Option<WindowState>>,
}

impl AppState {
    pub fn new(storage: Storage) -> AppState {
        AppState {
            session: Session::new(),
            storage,
            window: std::sync::Mutex::new(None),
        }
    }
}

/// Default config directory for Cyberpunk Studio.
pub fn default_config_dir() -> std::path::PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("studio.cyberpunk.app")
}

/// Open an image and keep it as the source of every render.
pub fn open_image_in(state: &AppState, path: &Path) -> Result<ImageInfo, String> {
    let loaded = session::load_image(path).map_err(|error| error.to_string())?;
    let info = ImageInfo {
        path: path.to_string_lossy().to_string(),
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
        width: loaded.width(),
        height: loaded.height(),
    };
    state.session.set(loaded);
    let _ = state.storage.push_recent(path);
    Ok(info)
}

/// Convert an `RgbImage` directly into a GPUI `RenderImage` (BGRA8).
pub fn rgb_to_render_image(rgb: &RgbImage) -> Arc<RenderImage> {
    let (w, h) = rgb.dimensions();
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for pixel in rgb.pixels() {
        let [r, g, b] = pixel.0;
        bgra.extend_from_slice(&[b, g, r, 255]);
    }
    let rgba_img = RgbaImage::from_raw(w, h, bgra).expect("valid BGRA buffer");
    Arc::new(RenderImage::new(smallvec![Frame::new(rgba_img)]))
}

/// Render a preview of the current state as PNG bytes (for tests).
pub fn render_preview_in(
    state: &AppState,
    studio_state: &serde_json::Value,
    max_edge: u32,
) -> Result<PreviewPayload, String> {
    let Some(loaded) = state.session.get() else {
        return Err("No image is open".into());
    };
    let started = Instant::now();
    let studio_state = StudioState::from_json(studio_state);

    let source = if max_edge > 0 {
        downscale(&loaded.image, max_edge)
    } else {
        loaded.image.clone()
    };

    let rendered = cyberpunk_engine::process_state(&source, &studio_state);
    let png = encode_png(&rendered)?;
    Ok(PreviewPayload {
        png,
        width: rendered.width(),
        height: rendered.height(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

/// Render a preview of the current state directly into a GPUI `RenderImage`.
pub fn render_preview_gpu(
    state: &AppState,
    studio_state: &StudioState,
    max_edge: u32,
) -> Result<RenderedPreview, String> {
    let Some(loaded) = state.session.get() else {
        return Err("No image is open".into());
    };
    let started = Instant::now();
    let source = if max_edge > 0 {
        downscale(&loaded.image, max_edge)
    } else {
        loaded.image.clone()
    };
    let rendered = cyberpunk_engine::process_state(&source, studio_state);
    let width = rendered.width();
    let height = rendered.height();
    let image = rgb_to_render_image(&rendered);
    Ok(RenderedPreview {
        image,
        width,
        height,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

/// Render a small preview of a built-in preset directly into a GPUI `RenderImage`.
pub fn render_preset_thumbnail_gpu(name: &str, size: u32) -> Result<Arc<RenderImage>, String> {
    let Some(preset) = cyberpunk_engine::presets::builtin_preset(name) else {
        return Err(format!("Unknown preset: {name}"));
    };
    let state = cyberpunk_engine::state_from_preset(&preset);
    let source = thumbnail_source(size);
    let rendered = cyberpunk_engine::process_state(&source, &state);
    Ok(rgb_to_render_image(&rendered))
}

/// Export the current state at the full resolution of the source image.
pub fn export_image_in(
    state: &AppState,
    studio_state: &serde_json::Value,
    path: &Path,
    quality: u8,
    preserve_exif: bool,
) -> Result<ExportInfo, String> {
    let Some(loaded) = state.session.get() else {
        return Err("No image is open".into());
    };
    let format = OutputFormat::from_path(path).ok_or_else(|| {
        format!(
            "Unsupported output format: {} (expected .png, .jpg or .webp)",
            path.extension()
                .map(|extension| extension.to_string_lossy().to_string())
                .unwrap_or_default()
        )
    })?;

    let studio_state = StudioState::from_json(studio_state);
    let rendered = cyberpunk_engine::process_state(&loaded.image, &studio_state);
    let bytes = export::encode(
        &rendered,
        format,
        quality,
        loaded.exif.as_deref(),
        preserve_exif,
    )
    .map_err(|error| error.to_string())?;
    export::write_atomic(path, &bytes).map_err(|error| error.to_string())?;

    let mut settings = state.storage.load_settings();
    if let Some(parent) = path.parent() {
        settings.last_export_dir = Some(parent.to_string_lossy().to_string());
    }
    let _ = state.storage.save_settings(&settings);

    Ok(ExportInfo {
        path: path.to_string_lossy().to_string(),
        bytes: bytes.len() as u64,
    })
}

/// Resize an image so its longer edge is at most `max_edge`.
fn downscale(image: &RgbImage, max_edge: u32) -> RgbImage {
    let (width, height) = image.dimensions();
    let longest = width.max(height);
    if longest <= max_edge || longest == 0 {
        return image.clone();
    }
    let scale = max_edge as f64 / longest as f64;
    let next_width = ((width as f64 * scale).round() as u32).max(1);
    let next_height = ((height as f64 * scale).round() as u32).max(1);
    image::imageops::resize(image, next_width, next_height, FilterType::Triangle)
}

/// Encode an RGB image as PNG.
fn encode_png(image: &RgbImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(std::io::Cursor::new(&mut bytes));
    encoder
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// A synthetic synthwave horizon swatch used to render the preset thumbnails.
fn thumbnail_source(size: u32) -> RgbImage {
    let size = size.clamp(32, 256);
    RgbImage::from_fn(size, size, |x, y| {
        let u = x as f32 / size as f32;
        let v = y as f32 / size as f32;

        // Horizon sits at v = 0.56
        if v < 0.56 {
            let sky_t = v / 0.56;
            let mut r = 18.0 + sky_t * 145.0;
            let mut g = 14.0 + sky_t * 36.0;
            let mut b = 52.0 + (1.0 - sky_t) * 65.0 + sky_t * 60.0;

            // Sun disc + glow
            let dx = u - 0.5;
            let dy = (v - 0.36) * 1.1;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.19 {
                let sun_t = ((v - 0.17) / 0.38).clamp(0.0, 1.0);
                let stripe = v > 0.36 && ((y / 3) % 3 == 0);
                if !stripe {
                    r = 255.0;
                    g = (230.0 - sun_t * 145.0).max(60.0);
                    b = (120.0 - sun_t * 70.0).max(40.0);
                }
            } else {
                let halo = ((0.35 - dist) / 0.35).max(0.0).powf(2.0);
                r += halo * 110.0;
                g += halo * 45.0;
                b += halo * 60.0;
            }

            // Twin mountain silhouettes near horizon
            let ridge = 0.50
                - 0.08 * ((u * 6.0).sin().abs())
                - 0.04 * ((u * 13.0 + 1.2).cos());
            if v > ridge {
                r *= 0.22;
                g *= 0.20;
                b *= 0.35;
            }

            image::Rgb([
                r.clamp(0.0, 255.0) as u8,
                g.clamp(0.0, 255.0) as u8,
                b.clamp(0.0, 255.0) as u8,
            ])
        } else {
            // Perspective neon grid floor
            let depth = (v - 0.56) / 0.44;
            let px_world = (u - 0.5) / (0.12 + depth * 0.9);
            let py_world = 1.0 / (0.08 + depth * 0.92);
            let gx = (px_world * 4.0).fract().abs();
            let gy = (py_world * 2.2).fract().abs();
            let line = gx < 0.09 || gx > 0.91 || gy < 0.09 || gy > 0.91;

            let r = if line { 45.0 + depth * 175.0 } else { 14.0 + depth * 16.0 };
            let g = if line { 210.0 - depth * 90.0 } else { 10.0 + depth * 8.0 };
            let b = if line { 245.0 } else { 32.0 + depth * 24.0 };
            image::Rgb([
                r.clamp(0.0, 255.0) as u8,
                g.clamp(0.0, 255.0) as u8,
                b.clamp(0.0, 255.0) as u8,
            ])
        }
    })
}
