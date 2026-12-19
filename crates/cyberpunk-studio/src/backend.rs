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

/// Compact 64-bin normalized histogram for live UI display.
#[derive(Clone, Debug)]
pub struct HistogramBins {
    pub r: [f32; 64],
    pub g: [f32; 64],
    pub b: [f32; 64],
    pub l: [f32; 64],
}

impl HistogramBins {
    pub fn from_image(img: &RgbImage) -> Self {
        let (r256, g256, b256, l256) = cyberpunk_engine::histogram(img);
        let mut r = [0f32; 64];
        let mut g = [0f32; 64];
        let mut b = [0f32; 64];
        let mut l = [0f32; 64];
        let mut max_val = 1f32;
        for i in 0..64 {
            for k in 0..4 {
                r[i] += r256[i * 4 + k] as f32;
                g[i] += g256[i * 4 + k] as f32;
                b[i] += b256[i * 4 + k] as f32;
                l[i] += l256[i * 4 + k] as f32;
            }
            max_val = max_val.max(r[i]).max(g[i]).max(b[i]).max(l[i]);
        }
        for i in 0..64 {
            r[i] /= max_val;
            g[i] /= max_val;
            b[i] /= max_val;
            l[i] /= max_val;
        }
        Self { r, g, b, l }
    }
}

/// A rendered GPU-ready preview.
#[derive(Clone)]
pub struct RenderedPreview {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub histogram: Option<HistogramBins>,
}

/// Cached downscaled source buffer to avoid resizing on every slider tick.
struct DownscaleCache {
    source: std::sync::Weak<session::LoadedImage>,
    source_w: u32,
    source_h: u32,
    max_edge: u32,
    image: Arc<RgbImage>,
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
    pub preview_cache: std::sync::Mutex<cyberpunk_engine::PipelineCache>,
    downscale_cache: std::sync::Mutex<Option<DownscaleCache>>,
    pub last_preview_rgb: std::sync::Mutex<Option<Arc<RgbImage>>>,
}

impl AppState {
    pub fn new(storage: Storage) -> AppState {
        AppState {
            session: Session::new(),
            storage,
            window: std::sync::Mutex::new(None),
            preview_cache: std::sync::Mutex::new(cyberpunk_engine::PipelineCache::new()),
            downscale_cache: std::sync::Mutex::new(None),
            last_preview_rgb: std::sync::Mutex::new(None),
        }
    }

    pub fn cached_preview_source(&self, loaded: &Arc<session::LoadedImage>, max_edge: u32) -> Arc<RgbImage> {
        let source = Arc::downgrade(loaded);
        let (sw, sh) = loaded.image.dimensions();
        if let Ok(guard) = self.downscale_cache.lock() {
            if let Some(cache) = guard.as_ref() {
                if cache.source.ptr_eq(&source)
                    && cache.source_w == sw
                    && cache.source_h == sh
                    && cache.max_edge == max_edge
                {
                    return cache.image.clone();
                }
            }
        }
        let image = if max_edge > 0 {
            Arc::new(downscale(&loaded.image, max_edge))
        } else {
            Arc::new(loaded.image.clone())
        };
        if let Ok(mut guard) = self.downscale_cache.lock() {
            *guard = Some(DownscaleCache {
                source,
                source_w: sw,
                source_h: sh,
                max_edge,
                image: image.clone(),
            });
        }
        image
    }
}

/// Sample a pixel from the latest rendered preview at normalized coordinates (0..=1).
pub fn sample_preview_pixel(state: &AppState, u: f32, v: f32) -> Option<[u8; 3]> {
    let guard = state.last_preview_rgb.lock().ok()?;
    let img = guard.as_ref()?;
    if img.width() == 0 || img.height() == 0 {
        return None;
    }
    let x = ((u.clamp(0.0, 1.0)) * (img.width() - 1) as f32).round() as u32;
    let y = ((v.clamp(0.0, 1.0)) * (img.height() - 1) as f32).round() as u32;
    Some(img.get_pixel(x, y).0)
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
    let src = rgb.as_raw();
    let mut bgra = vec![255u8; (w as usize) * (h as usize) * 4];
    for (dst, px) in bgra.chunks_exact_mut(4).zip(src.chunks_exact(3)) {
        dst[0] = px[2];
        dst[1] = px[1];
        dst[2] = px[0];
        dst[3] = 255;
    }
    let rgba_img = RgbaImage::from_raw(w, h, bgra).expect("valid BGRA buffer");
    Arc::new(RenderImage::new(smallvec![Frame::new(rgba_img)]))
}

/// Convert an `RgbaImage` directly into a GPUI `RenderImage` (BGRA8), preserving alpha.
pub fn rgba_to_render_image(rgba: &RgbaImage) -> Arc<RenderImage> {
    let (w, h) = rgba.dimensions();
    let src = rgba.as_raw();
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    for (dst, px) in bgra.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        dst[0] = px[2];
        dst[1] = px[1];
        dst[2] = px[0];
        dst[3] = px[3];
    }
    let img = RgbaImage::from_raw(w, h, bgra).expect("valid BGRA buffer");
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

/// Render an RGBA image with optional effects & integer/EPX upscaling to disk.
pub fn export_rgba_scaled_in(
    rgba: &RgbaImage,
    path: &Path,
    quality: u8,
    scale: export::ExportScale,
    exif: Option<&[u8]>,
    preserve_exif: bool,
) -> Result<ExportInfo, String> {
    let format = OutputFormat::from_path(path).ok_or_else(|| {
        format!(
            "Unsupported output format: {}",
            path.extension()
                .map(|extension| extension.to_string_lossy().to_string())
                .unwrap_or_default()
        )
    })?;
    let scaled = scale.apply_rgba(rgba);
    let bytes = export::encode_rgba(&scaled, format, quality, exif, preserve_exif)
        .map_err(|e| e.to_string())?;
    export::write_atomic(path, &bytes).map_err(|e| e.to_string())?;
    Ok(ExportInfo {
        path: path.to_string_lossy().to_string(),
        bytes: bytes.len() as u64,
    })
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
    compute_histogram: bool,
) -> Result<RenderedPreview, String> {
    let Some(loaded) = state.session.get() else {
        return Err("No image is open".into());
    };
    let started = Instant::now();
    let params = cyberpunk_engine::EngineParams::from_state(studio_state);
    let seed = cyberpunk_engine::seed_for(studio_state);
    // Use a single pipeline per preview. Histogram, picker, and display must
    // all describe the same processed pixels, including transparent sources.
    let (rendered,image) = if loaded.has_alpha {
        let resized;
        let source = if max_edge > 0 && loaded.width().max(loaded.height()) > max_edge {
            let scale = max_edge as f64 / loaded.width().max(loaded.height()) as f64;
            let nw = ((loaded.width() as f64 * scale).round() as u32).max(1);
            let nh = ((loaded.height() as f64 * scale).round() as u32).max(1);
            resized=image::imageops::resize(&loaded.rgba,nw,nh,FilterType::Nearest);
            &resized
        } else { &loaded.rgba };
        let rgba = cyberpunk_engine::process_rgba(source,&params,seed);
        let image = rgba_to_render_image(&rgba);
        (image::DynamicImage::ImageRgba8(rgba).into_rgb8(),image)
    } else {
        let source = state.cached_preview_source(&loaded, max_edge);
        let rendered = match state.preview_cache.lock() {
            Ok(mut cache) => cache.process_cached(&source, &params, seed),
            Err(_) => cyberpunk_engine::process(&source, &params, seed),
        };
        let image=rgb_to_render_image(&rendered);
        (rendered,image)
    };
    let (width,height) = rendered.dimensions();
    let histogram = compute_histogram.then(|| HistogramBins::from_image(&rendered));
    if let Ok(mut guard) = state.last_preview_rgb.lock() {
        *guard = Some(Arc::new(rendered));
    }
    Ok(RenderedPreview {
        image,
        width,
        height,
        duration_ms: started.elapsed().as_millis() as u64,
        histogram,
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
            "Unsupported output format: {} (expected .png, .jpg, .webp, .tiff, .bmp or .gif)",
            path.extension()
                .map(|extension| extension.to_string_lossy().to_string())
                .unwrap_or_default()
        )
    })?;

    let studio_state = StudioState::from_json(studio_state);
    let bytes = if loaded.has_alpha {
        let rendered=cyberpunk_engine::process_state_rgba(&loaded.rgba,&studio_state);
        export::encode_rgba(&rendered,format,quality,loaded.exif.as_deref(),preserve_exif)
    } else {
    let rendered = cyberpunk_engine::process_state(&loaded.image, &studio_state);
    export::encode(
        &rendered,
        format,
        quality,
        loaded.exif.as_deref(),
        preserve_exif,
    )
    }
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

/// Export an animated looping GIF from the open image.
pub fn export_gif_loop_in(
    state: &AppState,
    studio_state: &serde_json::Value,
    path: &Path,
    frames: u32,
    fps: u32,
) -> Result<ExportInfo, String> {
    let Some(loaded) = state.session.get() else {
        return Err("No image is open".into());
    };
    let studio_state = StudioState::from_json(studio_state);
    let source = downscale(&loaded.image, 1280);
    let bytes = export::encode_gif_loop(&source, &studio_state, frames, fps)
        .map_err(|error| error.to_string())?;
    export::write_atomic(path, &bytes).map_err(|error| error.to_string())?;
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
