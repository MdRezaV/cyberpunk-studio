//! The IPC surface of the studio.
//!
//! The commands that decode, render or encode an image run on a blocking
//! thread, so the web view never freezes while an image is processed.

use crate::export::{self, OutputFormat};
use crate::session::{self, Session};
use crate::storage::{PresetInfo, SessionDocument, Settings, Storage};
use cyberpunk_engine::params::StudioState;
use cyberpunk_engine::Schema;
use image::imageops::FilterType;
use image::ImageEncoder;
use serde::Serialize;
use std::path::Path;
use std::time::Instant;
use tauri::{command, AppHandle, Manager, State};

/// Information about the open image.
#[derive(Clone, Debug, Serialize)]
pub struct ImageInfo {
    pub path: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// A rendered preview.
#[derive(Clone, Debug, Serialize)]
pub struct PreviewPayload {
    /// The encoded PNG bytes of the preview.
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// How long the render took, in milliseconds.
    pub duration_ms: u64,
}

/// The result of an export.
#[derive(Clone, Debug, Serialize)]
pub struct ExportInfo {
    pub path: String,
    pub bytes: u64,
}

/// The application state shared by the commands.
pub struct AppState {
    pub session: Session,
    pub storage: Storage,
    /// The window size that was written to disk last, so a resize does not
    /// write the same size over and over.
    pub window: std::sync::Mutex<Option<crate::storage::WindowState>>,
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

/// Run a blocking job on the async runtime and await its result.
async fn blocking<T, F>(job: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|error| error.to_string())?
}

/// The parameter schema of every effect group.
#[command]
pub fn get_schema() -> Schema {
    cyberpunk_engine::schema()
}

/// Open an image and keep it as the source of every render.
#[command]
pub async fn open_image(app: AppHandle, path: String) -> Result<ImageInfo, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        open_image_in(&state, Path::new(&path))
    })
    .await
}

/// The body of `open_image`, without the Tauri plumbing.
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

/// Forget the open image.
#[command]
pub fn close_image(state: State<'_, AppState>) {
    state.session.clear();
}

/// Render a preview of the current state.
#[command]
pub async fn render_preview(
    app: AppHandle,
    studio_state: serde_json::Value,
    max_edge: u32,
) -> Result<PreviewPayload, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        render_preview_in(&state, &studio_state, max_edge)
    })
    .await
}

/// The body of `render_preview`, without the Tauri plumbing.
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

    // The preview always starts from the immutable original.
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

/// Render a small preview of a built-in preset (used for the thumbnails).
#[command]
pub async fn render_preset_thumbnail(name: String, size: u32) -> Result<Vec<u8>, String> {
    blocking(move || {
        let Some(preset) = cyberpunk_engine::presets::builtin_preset(&name) else {
            return Err(format!("Unknown preset: {name}"));
        };
        let state = cyberpunk_engine::state_from_preset(&preset);
        let source = thumbnail_source(size);
        let rendered = cyberpunk_engine::process_state(&source, &state);
        encode_png(&rendered)
    })
    .await
}

/// Export the current state at the full resolution of the source image.
#[command]
pub async fn export_image(
    app: AppHandle,
    studio_state: serde_json::Value,
    path: String,
    quality: u8,
    preserve_exif: bool,
) -> Result<ExportInfo, String> {
    blocking(move || {
        let state = app.state::<AppState>();
        export_image_in(&state, &studio_state, Path::new(&path), quality, preserve_exif)
    })
    .await
}

/// The body of `export_image`, without the Tauri plumbing.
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

/// Every preset: the built-ins first, then the custom ones.
#[command]
pub fn list_presets(state: State<'_, AppState>) -> Vec<PresetInfo> {
    state.storage.list_presets(None)
}

/// The state of a preset.
#[command]
pub fn load_preset(state: State<'_, AppState>, name: String) -> Result<serde_json::Value, String> {
    let studio_state = state
        .storage
        .preset_state(&name)
        .map_err(|error| error.to_string())?;
    Ok(studio_state.to_json())
}

/// Store the current state as a custom preset.
#[command]
pub fn save_preset(
    state: State<'_, AppState>,
    name: String,
    studio_state: serde_json::Value,
) -> Result<(), String> {
    let studio_state = StudioState::from_json(&studio_state);
    state
        .storage
        .save_preset(&name, &studio_state)
        .map_err(|error| error.to_string())
}

/// Rename a custom preset.
#[command]
pub fn rename_preset(
    state: State<'_, AppState>,
    old_name: String,
    new_name: String,
) -> Result<(), String> {
    state
        .storage
        .rename_preset(&old_name, &new_name)
        .map_err(|error| error.to_string())
}

/// Delete a custom preset.
#[command]
pub fn delete_preset(state: State<'_, AppState>, name: String) -> Result<(), String> {
    state
        .storage
        .delete_preset(&name)
        .map_err(|error| error.to_string())
}

/// The persisted application settings.
#[command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.storage.load_settings()
}

/// Store the application settings.
#[command]
pub fn set_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    state
        .storage
        .save_settings(&settings)
        .map_err(|error| error.to_string())
}

/// Remember a file in the recent list.
#[command]
pub fn push_recent(state: State<'_, AppState>, path: String) -> Result<Vec<String>, String> {
    state
        .storage
        .push_recent(Path::new(&path))
        .map_err(|error| error.to_string())
}

/// The saved session: the open picture, the effect state and the view.
#[command]
pub fn get_session(state: State<'_, AppState>) -> SessionDocument {
    state.storage.load_session()
}

/// Store the session, so the next launch finds the studio as it was left.
#[command]
pub fn set_session(state: State<'_, AppState>, session: SessionDocument) -> Result<(), String> {
    state
        .storage
        .save_session(&session)
        .map_err(|error| error.to_string())
}

/// The directory the studio stores its data in.
#[command]
pub fn config_dir(app: AppHandle) -> String {
    app.path()
        .app_config_dir()
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Scale an image down so that its longest edge is at most `max_edge`.
fn downscale(image: &image::RgbImage, max_edge: u32) -> image::RgbImage {
    let (width, height) = (image.width(), image.height());
    let longest = width.max(height);
    if max_edge == 0 || longest <= max_edge {
        return image.clone();
    }
    let ratio = max_edge as f32 / longest as f32;
    let target = (
        ((width as f32 * ratio).round() as u32).max(1),
        ((height as f32 * ratio).round() as u32).max(1),
    );
    image::imageops::resize(image, target.0, target.1, FilterType::Lanczos3)
}

/// Encode an image as PNG.
fn encode_png(image: &image::RgbImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    {
        let encoder = image::codecs::png::PngEncoder::new_with_quality(
            std::io::Cursor::new(&mut bytes),
            image::codecs::png::CompressionType::Fast,
            image::codecs::png::FilterType::Adaptive,
        );
        encoder
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(bytes)
}

/// A small synthetic image used for the preset thumbnails.
fn thumbnail_source(size: u32) -> image::RgbImage {
    let size = size.max(16);
    let mut image = image::RgbImage::new(size, size);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let fx = x as f32 / size as f32;
        let fy = y as f32 / size as f32;
        let gradient = (fx * 0.6 + fy * 0.4).min(1.0);
        let highlight = if (x + y) % 24 < 6 { 0.35 } else { 0.0 };
        let value = (gradient * 0.75 + highlight).min(1.0);
        *pixel = image::Rgb([
            (value * 255.0) as u8,
            ((1.0 - gradient) * 120.0 + value * 90.0) as u8,
            ((1.0 - value) * 200.0 + value * 55.0) as u8,
        ]);
    }
    image
}

#[cfg(test)]
mod tests {
    /// The metadata of a command, generated by the `#[command]` macro.
    fn metadata(command: &str) -> tauri::ipc::CommandMetadata {
        match command {
            "get_schema" => tauri::command_metadata!(get_schema),
            "open_image" => tauri::command_metadata!(open_image),
            "close_image" => tauri::command_metadata!(close_image),
            "render_preview" => tauri::command_metadata!(render_preview),
            "render_preset_thumbnail" => tauri::command_metadata!(render_preset_thumbnail),
            "export_image" => tauri::command_metadata!(export_image),
            "list_presets" => tauri::command_metadata!(list_presets),
            "load_preset" => tauri::command_metadata!(load_preset),
            "save_preset" => tauri::command_metadata!(save_preset),
            "rename_preset" => tauri::command_metadata!(rename_preset),
            "delete_preset" => tauri::command_metadata!(delete_preset),
            "get_settings" => tauri::command_metadata!(get_settings),
            "set_settings" => tauri::command_metadata!(set_settings),
            "push_recent" => tauri::command_metadata!(push_recent),
            "get_session" => tauri::command_metadata!(get_session),
            "set_session" => tauri::command_metadata!(set_session),
            "config_dir" => tauri::command_metadata!(config_dir),
            other => panic!("unknown command: {other}"),
        }
    }

    /// Every command of the studio, with the arguments the frontend sends.
    const COMMANDS: &[(&str, &[&str])] = &[
        ("get_schema", &[]),
        ("open_image", &["path"]),
        ("close_image", &[]),
        ("render_preview", &["studioState", "maxEdge"]),
        ("render_preset_thumbnail", &["name", "size"]),
        (
            "export_image",
            &["studioState", "path", "quality", "preserveExif"],
        ),
        ("list_presets", &[]),
        ("load_preset", &["name"]),
        ("save_preset", &["name", "studioState"]),
        ("rename_preset", &["oldName", "newName"]),
        ("delete_preset", &["name"]),
        ("get_settings", &[]),
        ("set_settings", &["settings"]),
        ("push_recent", &["path"]),
        ("get_session", &[]),
        ("set_session", &["session"]),
        ("config_dir", &[]),
    ];

    #[test]
    fn the_command_names_match_the_frontend() {
        for (command, _) in COMMANDS {
            assert_eq!(metadata(command).name, *command);
        }
    }

    #[test]
    fn the_argument_names_match_the_frontend() {
        for (command, keys) in COMMANDS {
            // The keys the frontend passes in `invoke(...)`; the arguments
            // Tauri injects (the app handle and the state) are filtered out.
            let injected: Vec<&str> = metadata(command)
                .arguments
                .iter()
                .copied()
                .filter(|key| *key != "app" && *key != "state" && !key.is_empty())
                .collect();
            assert_eq!(
                injected,
                keys.to_vec(),
                "the arguments of `{command}` do not match the frontend"
            );
        }
    }
}
