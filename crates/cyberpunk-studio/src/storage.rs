//! Persistence: custom presets, application settings, the session and the
//! recent files list.

use cyberpunk_engine::params::{StudioState, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::fs;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Maximum number of entries kept in the recent files list.
pub const MAX_RECENT_FILES: usize = 10;

/// Maximum length of a sanitised preset file stem.
pub const MAX_NAME_LENGTH: usize = 64;

/// The persisted application settings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub preview_max_size: u32,
    pub export_quality: u8,
    pub preserve_exif: bool,
    pub last_export_dir: Option<String>,
    pub theme: String,
    pub recent_files: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preview_max_size: 1024,
            export_quality: 95,
            preserve_exif: false,
            last_export_dir: None,
            theme: "dark".into(),
            recent_files: Vec::new(),
        }
    }
}

/// The view of the studio: the comparison mode, the zoom and the divider.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewState {
    pub mode: String,
    pub zoom: f64,
    pub fit: bool,
    pub wipe: f64,
    pub focus: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            mode: "wipe".into(),
            zoom: 1.0,
            fit: true,
            wipe: 0.5,
            focus: false,
        }
    }
}

/// The session of the studio: the open picture, the effect state and the view.
///
/// It is written whenever something changes, so the next launch finds the
/// studio exactly as it was left.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionDocument {
    /// The version of the parameter schema the values belong to.
    pub schema: String,
    /// The path of the open picture.
    pub image: Option<String>,
    /// The value of every parameter.
    pub values: serde_json::Map<String, serde_json::Value>,
    /// Whether every effect group is enabled.
    pub enabled: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub mix: BTreeMap<String, f32>,
    #[serde(default)]
    pub blend: BTreeMap<String, String>,
    /// The comparison mode, the zoom and the divider.
    pub view: ViewState,
}

impl Default for SessionDocument {
    fn default() -> Self {
        Self {
            schema: SCHEMA_VERSION.into(),
            image: None,
            values: serde_json::Map::new(),
            enabled: serde_json::Map::new(),
            order: Vec::new(), mix: BTreeMap::new(), blend: BTreeMap::new(),
            view: ViewState::default(),
        }
    }
}

/// The size of the window.
///
/// It lives in a file of its own, so the window and the session never
/// overwrite each other.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct WindowState {
    pub width: u32,
    pub height: u32,
}

/// A preset as shown in the sidebar.
#[derive(Clone, Debug, Serialize)]
pub struct PresetInfo {
    pub name: String,
    pub builtin: bool,
    pub modified: bool,
}

/// A custom preset document.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetDocument {
    schema: String,
    name: String,
    values: serde_json::Map<String, serde_json::Value>,
    enabled: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub mix: BTreeMap<String, f32>,
    #[serde(default)]
    pub blend: BTreeMap<String, String>,
}

impl PresetDocument {
    fn from_state(name: &str, state: &StudioState) -> PresetDocument {
        let json = state.to_json();
        PresetDocument {
            schema: SCHEMA_VERSION.into(),
            order: state.order.clone(), mix: state.mix.clone(), blend: state.blend.clone(),
            name: name.to_string(),
            values: json["values"].as_object().cloned().unwrap_or_default(),
            enabled: json["enabled"].as_object().cloned().unwrap_or_default(),
        }
    }

    fn to_state(&self) -> StudioState {
        let json = serde_json::json!({
            "schema": self.schema,
            "values": self.values,
            "enabled": self.enabled,
            "order": self.order, "mix": self.mix, "blend": self.blend,
        });
        StudioState::from_json(&json)
    }
}

/// Storage errors.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("{0}")]
    Io(String),
    #[error("{0}")]
    Invalid(String),
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        StorageError::Io(error.to_string())
    }
}

/// Filesystem backed storage rooted at the app config directory.
#[derive(Clone, Debug)]
pub struct Storage {
    root: PathBuf,
}

impl Storage {
    /// Create the storage rooted at `root`.
    pub fn new(root: PathBuf) -> Storage {
        Storage { root }
    }

    fn presets_dir(&self) -> PathBuf {
        self.root.join("presets")
    }

    fn settings_path(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    fn session_path(&self) -> PathBuf {
        self.root.join("session.json")
    }

    fn window_path(&self) -> PathBuf {
        self.root.join("window.json")
    }

    /// Create the storage directories when needed.
    pub fn ensure_dirs(&self) -> Result<(), StorageError> {
        fs::create_dir_all(self.presets_dir())?;
        Ok(())
    }

    // -- settings ---------------------------------------------------------

    pub fn load_settings(&self) -> Settings {
        let Ok(text) = fs::read_to_string(self.settings_path()) else {
            return Settings::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        self.ensure_dirs()?;
        let text = serde_json::to_string_pretty(settings)
            .map_err(|error| StorageError::Invalid(error.to_string()))?;
        write_atomic(&self.settings_path(), text.as_bytes())
    }

    // -- session ----------------------------------------------------------

    /// The saved session, or the default one when there is none.
    pub fn load_session(&self) -> SessionDocument {
        let Ok(text) = fs::read_to_string(self.session_path()) else {
            return SessionDocument::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Store the session of the studio.
    pub fn save_session(&self, session: &SessionDocument) -> Result<(), StorageError> {
        self.ensure_dirs()?;
        let text = serde_json::to_string_pretty(session)
            .map_err(|error| StorageError::Invalid(error.to_string()))?;
        write_atomic(&self.session_path(), text.as_bytes())
    }

    // -- window -----------------------------------------------------------

    /// The saved size of the window, if it was ever saved.
    pub fn load_window(&self) -> Option<WindowState> {
        let text = fs::read_to_string(self.window_path()).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Store the size of the window.
    pub fn save_window(&self, window: &WindowState) -> Result<(), StorageError> {
        self.ensure_dirs()?;
        let text =
            serde_json::to_string(window).map_err(|error| StorageError::Invalid(error.to_string()))?;
        write_atomic(&self.window_path(), text.as_bytes())
    }

    // -- recent files -----------------------------------------------------
    pub fn push_recent(&self, path: &Path) -> Result<Vec<String>, StorageError> {
        let mut settings = self.load_settings();
        let entry = path.to_string_lossy().to_string();
        settings.recent_files.retain(|item| item != &entry);
        settings.recent_files.insert(0, entry);
        settings.recent_files.truncate(MAX_RECENT_FILES);
        self.save_settings(&settings)?;
        Ok(settings.recent_files)
    }

    // -- presets ----------------------------------------------------------

    /// Every preset: the built-ins first, then the custom ones.
    pub fn list_presets(&self, modified: Option<&str>) -> Vec<PresetInfo> {
        let mut presets: Vec<PresetInfo> = cyberpunk_engine::presets::builtin_names()
            .into_iter()
            .map(|name| PresetInfo {
                builtin: true,
                modified: modified == Some(name.as_str()),
                name,
            })
            .collect();

        for document in self.custom_documents() {
            if presets.iter().any(|preset| preset.name == document.name) {
                continue;
            }
            presets.push(PresetInfo {
                name: document.name,
                builtin: false,
                modified: false,
            });
        }
        presets
    }

    /// Every custom preset document.
    pub fn custom_documents(&self) -> Vec<PresetDocument> {
        let Ok(entries) = fs::read_dir(self.presets_dir()) else {
            return Vec::new();
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        paths.sort();
        paths
            .iter()
            .filter_map(|path| fs::read_to_string(path).ok())
            .filter_map(|text| serde_json::from_str::<PresetDocument>(&text).ok())
            .collect()
    }

    /// Load the state of a preset (built-in or custom).
    pub fn preset_state(&self, name: &str) -> Result<StudioState, StorageError> {
        if let Some(preset) = cyberpunk_engine::presets::builtin_preset(name) {
            return Ok(cyberpunk_engine::state_from_preset(&preset));
        }
        for document in self.custom_documents() {
            if document.name == name {
                return Ok(document.to_state());
            }
        }
        // Fall back to a file name match.
        let candidate = self.presets_dir().join(format!("{}.json", sanitize_name(name)));
        if candidate.is_file() {
            let text = fs::read_to_string(&candidate)?;
            let document: PresetDocument = serde_json::from_str(&text)
                .map_err(|error| StorageError::Invalid(error.to_string()))?;
            return Ok(document.to_state());
        }
        Err(StorageError::Invalid(format!("Unknown preset: {name}")))
    }

    /// Store a custom preset. Built-in presets are never overwritten.
    pub fn save_preset(&self, name: &str, state: &StudioState) -> Result<(), StorageError> {
        let display_name = validate_name(name)?;
        if cyberpunk_engine::presets::builtin_preset(&display_name).is_some() {
            return Err(StorageError::Invalid(format!(
                "'{display_name}' is a built-in preset and cannot be overwritten"
            )));
        }
        self.ensure_dirs()?;
        let document = PresetDocument::from_state(&display_name, state);
        let text = serde_json::to_string_pretty(&document)
            .map_err(|error| StorageError::Invalid(error.to_string()))?;
        let path = self.allocate_path(&display_name);
        write_atomic(&path, text.as_bytes())
    }

    /// Rename a custom preset.
    pub fn rename_preset(&self, old: &str, new: &str) -> Result<(), StorageError> {
        let display_name = validate_name(new)?;
        let document = self
            .custom_documents()
            .into_iter()
            .find(|document| document.name == old)
            .ok_or_else(|| StorageError::Invalid(format!("No custom preset named '{old}'")))?;
        let mut renamed = document;
        renamed.name = display_name.clone();
        renamed.schema = SCHEMA_VERSION.into();
        self.ensure_dirs()?;
        let text = serde_json::to_string_pretty(&renamed)
            .map_err(|error| StorageError::Invalid(error.to_string()))?;
        let target = self.presets_dir().join(format!("{}.json", sanitize_name(&display_name)));
        write_atomic(&target, text.as_bytes())?;
        // Remove the old file when it used a different stem.
        if let Some(old_path) = self.find_custom_file(old) {
            if old_path != target {
                let _ = fs::remove_file(old_path);
            }
        }
        Ok(())
    }

    /// Delete a custom preset. Unknown names are ignored.
    pub fn delete_preset(&self, name: &str) -> Result<(), StorageError> {
        if let Some(path) = self.find_custom_file(name) {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    fn find_custom_file(&self, name: &str) -> Option<PathBuf> {
        let entries = fs::read_dir(self.presets_dir()).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(document) = serde_json::from_str::<PresetDocument>(&text) else {
                continue;
            };
            if document.name == name {
                return Some(path);
            }
        }
        None
    }

    fn allocate_path(&self, display_name: &str) -> PathBuf {
        let base = sanitize_name(display_name);
        let mut candidate = self.presets_dir().join(format!("{base}.json"));
        let mut index = 2;
        while candidate.exists() {
            let existing = fs::read_to_string(&candidate)
                .ok()
                .and_then(|text| serde_json::from_str::<PresetDocument>(&text).ok());
            if existing.map(|document| document.name == display_name).unwrap_or(false) {
                return candidate;
            }
            candidate = self.presets_dir().join(format!("{base}_{index}.json"));
            index += 1;
        }
        candidate
    }

    /// Copy the presets of the old Python studio into the new location.
    ///
    /// Runs once; existing files are never overwritten.
    pub fn migrate_legacy_presets(&self) -> Result<usize, StorageError> {
        let legacy = legacy_preset_dir();
        if !legacy.is_dir() {
            return Ok(0);
        }
        self.ensure_dirs()?;
        let mut migrated = 0;
        let Ok(entries) = fs::read_dir(&legacy) else {
            return Ok(0);
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let Some(name) = json.get("name").and_then(|value| value.as_str()) else {
                continue;
            };
            let state = StudioState::from_json(&json);
            let target = self.presets_dir().join(format!("{}.json", sanitize_name(name)));
            if target.exists() {
                continue;
            }
            let document = PresetDocument::from_state(name, &state);
            let text = serde_json::to_string_pretty(&document)
                .map_err(|error| StorageError::Invalid(error.to_string()))?;
            write_atomic(&target, text.as_bytes())?;
            migrated += 1;
        }
        Ok(migrated)
    }
}

/// The directory the old Python studio stored its presets in.
fn legacy_preset_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("CYBERPUNK_STUDIO_PRESET_DIR") {
        return PathBuf::from(custom);
    }
    match std::env::var("HOME") {
        Ok(home) => PathBuf::from(home).join(".cyberpunk_studio").join("presets"),
        Err(_) => PathBuf::from(".cyberpunk_studio").join("presets"),
    }
}

/// Validate a display name and return its trimmed form.
pub fn validate_name(name: &str) -> Result<String, StorageError> {
    let cleaned = name.trim();
    if cleaned.is_empty() {
        return Err(StorageError::Invalid("The preset name must not be empty".into()));
    }
    if cleaned.contains("..") || cleaned.contains('/') || cleaned.contains('\\') {
        return Err(StorageError::Invalid(format!(
            "Illegal preset name: '{name}'"
        )));
    }
    if cleaned.chars().count() > MAX_NAME_LENGTH {
        return Err(StorageError::Invalid(format!(
            "The preset name is too long (max {MAX_NAME_LENGTH} characters)"
        )));
    }
    Ok(cleaned.to_string())
}

/// Turn a display name into a safe file stem.
pub fn sanitize_name(name: &str) -> String {
    let mut cleaned: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect();
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", "_");
    }
    cleaned = cleaned.trim_matches(|c| c == '.' || c == ' ').to_string();
    if cleaned.is_empty() {
        cleaned = "preset".into();
    }
    if cleaned.chars().count() > MAX_NAME_LENGTH {
        cleaned = cleaned.chars().take(MAX_NAME_LENGTH).collect();
        cleaned = cleaned.trim_matches(|c| c == '.' || c == ' ').to_string();
    }
    cleaned
}

/// Write a file atomically: a temporary file that is renamed into place.
fn write_atomic(path: &Path, content: &[u8]) -> Result<(), StorageError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, content)?;
    fs::rename(&temporary, path)?;
    Ok(())
}
