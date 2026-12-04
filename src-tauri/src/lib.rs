//! Cyberpunk Studio - the Tauri application.

mod commands;
pub mod export;
pub mod session;
pub mod storage;

pub use commands::{
    export_image_in, open_image_in, render_preview_in, AppState, ExportInfo, ImageInfo,
    PreviewPayload,
};

use storage::Storage;
use tauri::Manager;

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
            app.manage(AppState::new(storage));
            Ok(())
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
            commands::config_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Cyberpunk Studio");
}
