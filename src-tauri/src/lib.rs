//! Cyberpunk Studio - the Tauri application.

mod commands;
pub mod export;
pub mod session;
pub mod storage;

pub use commands::{
    export_image_in, open_image_in, render_preview_in, AppState, ExportInfo, ImageInfo,
    PreviewPayload,
};

use storage::{Storage, WindowState};
use tauri::{LogicalSize, Manager, WindowEvent};

/// The bounds of the window, so a restored size always fits a screen.
const MIN_WINDOW_WIDTH: u32 = 960;
const MIN_WINDOW_HEIGHT: u32 = 600;
const MAX_WINDOW_WIDTH: u32 = 3840;
const MAX_WINDOW_HEIGHT: u32 = 2160;

/// Build and run the application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let root = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));
            let storage = Storage::new(root);
            let _ = storage.ensure_dirs();
            let _ = storage.migrate_legacy_presets();

            // The window comes back the size it was left.
            if let Some(window) = app.get_webview_window("main") {
                if let Some(size) = storage.load_window() {
                    let width = size.width.clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_WIDTH);
                    let height = size.height.clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT);
                    let _ = window.set_size(LogicalSize::new(width as f64, height as f64));
                }
            }

            app.manage(AppState::new(storage));
            Ok(())
        })
        .on_window_event(|window, event| {
            // The window is remembered separately from the session, so the
            // two never overwrite each other.
            if let WindowEvent::Resized(size) = event {
                let Ok(scale) = window.scale_factor() else {
                    return;
                };
                let logical = size.to_logical::<f64>(scale);
                let state = window.state::<AppState>();
                let width = (logical.width.round() as u32).clamp(MIN_WINDOW_WIDTH, MAX_WINDOW_WIDTH);
                let height =
                    (logical.height.round() as u32).clamp(MIN_WINDOW_HEIGHT, MAX_WINDOW_HEIGHT);
                let mut last = state.window.lock().unwrap_or_else(|error| error.into_inner());
                if last.map(|saved| saved.width == width && saved.height == height) == Some(true) {
                    return;
                }
                let _ = state.storage.save_window(&WindowState { width, height });
                *last = Some(WindowState { width, height });
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_schema,
            commands::open_image,
            commands::close_image,
            commands::render_preview,
            commands::render_preset_thumbnail,
            commands::export_image,
            commands::list_presets,
            commands::load_preset,
            commands::save_preset,
            commands::rename_preset,
            commands::delete_preset,
            commands::get_settings,
            commands::set_settings,
            commands::push_recent,
            commands::get_session,
            commands::set_session,
            commands::config_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Cyberpunk Studio");
}
