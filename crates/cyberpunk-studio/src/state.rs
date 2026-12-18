//! Central application state, undo/redo history, debounced preview rendering,
//! and session persistence.

use crate::backend::{
    default_config_dir, open_image_in, render_preset_thumbnail_gpu, render_preview_gpu,
    rgba_to_render_image, sample_preview_pixel, AppState, HistogramBins, ImageInfo,
};
use crate::sprite_state::SpriteEditorState;
use crate::storage::{PresetInfo, SessionDocument, Settings, Storage, ViewState};
use cyberpunk_engine::params::{StudioState, Value};
use cyberpunk_engine::Schema;
use gpui::{App, AppContext, Context, Entity, RenderImage, Task};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const COALESCE_MS: u64 = 600;
const SESSION_DEBOUNCE_MS: u64 = 250;
const MAX_HISTORY: usize = 50;

pub struct StudioModel {
    pub backend: Arc<AppState>,
    pub schema: Schema,
    pub state: StudioState,
    pub past: Vec<StudioState>,
    pub future: Vec<StudioState>,
    last_edit: Option<(String, Instant)>,

    pub image: Option<ImageInfo>,
    pub original_image: Option<Arc<RenderImage>>,
    pub preview_image: Option<Arc<RenderImage>>,
    pub preview_width: u32,
    pub preview_height: u32,
    pub preview_duration_ms: u64,
    pub histogram: Option<HistogramBins>,
    pub show_histogram: bool,
    pub eyedropper: bool,
    pub last_picked_hex: Option<String>,
    pub snapshot_a: Option<StudioState>,
    pub snapshot_b: Option<StudioState>,
    pub rendering: bool,
    pub sprite: SpriteEditorState,
    pub sprite_render: Option<Arc<RenderImage>>,
    playback_task: Option<Task<()>>,

    pub view: ViewState,
    pub settings: Settings,
    pub presets: Vec<PresetInfo>,
    pub preset_thumbnails: HashMap<String, Arc<RenderImage>>,
    pub status: String,

    preview_generation: u64,
    preview_dirty: bool,
    preview_in_flight: bool,
    preview_task: Option<Task<()>>,
    session_task: Option<Task<()>>,
}

impl StudioModel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let root = default_config_dir();
        let storage = Storage::new(root);
        let _ = storage.ensure_dirs();
        let _ = storage.migrate_legacy_presets();

        let settings = storage.load_settings();
        let presets = storage.list_presets(None);
        let doc = storage.load_session();
        let schema = cyberpunk_engine::schema();

        let json = serde_json::json!({
            "schema": doc.schema,
            "values": doc.values,
            "enabled": doc.enabled,
        });
        let state = StudioState::from_json(&json);
        let mut view = doc.view;
        if view.mode.is_empty() {
            view.mode = "wipe".into();
        }
        let restored_image_path = doc.image;

        let backend = Arc::new(AppState::new(storage));

        let mut model = Self {
            backend,
            schema,
            state,
            past: Vec::new(),
            future: Vec::new(),
            last_edit: None,

            image: None,
            original_image: None,
            preview_image: None,
            preview_width: 0,
            preview_height: 0,
            preview_duration_ms: 0,
            histogram: None,
            show_histogram: false,
            eyedropper: false,
            last_picked_hex: None,
            snapshot_a: None,
            snapshot_b: None,
            rendering: false,
            sprite: SpriteEditorState::default(),
            sprite_render: None,
            playback_task: None,

            view,
            settings,
            presets,
            preset_thumbnails: HashMap::new(),
            status: "Ready".into(),

            preview_generation: 0,
            preview_dirty: false,
            preview_in_flight: false,
            preview_task: None,
            session_task: None,
        };

        model.load_builtin_thumbnails(cx);

        if let Some(path) = restored_image_path {
            let p = PathBuf::from(&path);
            if p.exists() {
                model.open_path(p, true, cx);
            }
        }

        model
    }

    fn load_builtin_thumbnails(&mut self, cx: &mut Context<Self>) {
        let names: Vec<String> = self
            .presets
            .iter()
            .filter(|p| p.builtin)
            .map(|p| p.name.clone())
            .collect();

        for name in names {
            cx.spawn(async move |this, cx| {
                let name_clone = name.clone();
                let rendered = cx
                    .background_executor()
                    .spawn(async move { render_preset_thumbnail_gpu(&name_clone, 128) })
                    .await;
                if let Ok(img) = rendered {
                    let _ = this.update(cx, |model, cx| {
                        model.preset_thumbnails.insert(name, img);
                        cx.notify();
                    });
                }
            })
            .detach();
        }
    }

    pub fn open_path(&mut self, path: PathBuf, quiet: bool, cx: &mut Context<Self>) {
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if matches!(ext.to_ascii_lowercase().as_str(), "ase" | "aseprite") {
                self.open_aseprite_path(path, cx);
                return;
            }
        }
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let path_clone = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let info = open_image_in(&backend, &path_clone)?;
                    let orig = backend
                        .session
                        .get()
                        .map(|loaded| rgba_to_render_image(&loaded.rgba));
                    let settings = backend.storage.load_settings();
                    Ok::<_, String>((info, orig, settings))
                })
                .await;

            let _ = this.update(cx, |model, cx| match result {
                Ok((info, orig, settings)) => {
                    model.status = format!("Opened {}", info.name);
                    model.image = Some(info);
                    model.original_image = orig;
                    model.preview_image = None;
                    model.settings = settings;
                    model.schedule_preview(cx);
                    model.schedule_session_save(cx);
                    cx.notify();
                }
                Err(err) => {
                    if quiet {
                        model.status = "The last picture could not be opened".into();
                    } else {
                        model.status = format!("Could not open the image: {err}");
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn push_history(&mut self, edit_key: Option<&str>) {
        let now = Instant::now();
        if let Some(key) = edit_key {
            if let Some((last_key, last_time)) = &self.last_edit {
                if last_key == key && now.duration_since(*last_time).as_millis() < COALESCE_MS as u128 {
                    self.last_edit = Some((key.to_string(), now));
                    return;
                }
            }
            self.last_edit = Some((key.to_string(), now));
        } else {
            self.last_edit = None;
        }

        self.past.push(self.state.clone());
        if self.past.len() > MAX_HISTORY {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn set_value(&mut self, key: &str, value: Value, cx: &mut Context<Self>) {
        if self.state.values.get(key) == Some(&value) {
            return;
        }
        self.push_history(Some(key));
        self.state.values.insert(key.to_string(), value);
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn set_group_enabled(&mut self, group_id: &str, enabled: bool, cx: &mut Context<Self>) {
        if self.state.enabled.get(group_id).copied() == Some(enabled) {
            return;
        }
        self.push_history(None);
        self.state.enabled.insert(group_id.to_string(), enabled);
        if enabled {
            match group_id {
                "irregular_pixels" => {
                    self.state.enabled.insert("pixelate".to_string(), false);
                    self.state.enabled.insert("typewriter".to_string(), false);
                }
                "pixelate" => {
                    self.state
                        .enabled
                        .insert("irregular_pixels".to_string(), false);
                    self.state.enabled.insert("typewriter".to_string(), false);
                }
                "typewriter" => {
                    self.state.enabled.insert("pixelate".to_string(), false);
                    self.state
                        .enabled
                        .insert("irregular_pixels".to_string(), false);
                }
                "color_theme" => {
                    self.state.enabled.insert("quantize".to_string(), false);
                }
                "quantize" => {
                    self.state.enabled.insert("color_theme".to_string(), false);
                }
                _ => {}
            }
        }
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn reset_group(&mut self, group_id: &str, cx: &mut Context<Self>) {
        let Some(group) = self.schema.groups.iter().find(|g| g.id == group_id).cloned() else {
            return;
        };
        self.push_history(None);
        self.state
            .enabled
            .insert(group.id.clone(), group.default_enabled);
        self.state.mix.remove(&group.id);
        self.state.blend.remove(&group.id);
        for param in &group.params {
            self.state
                .values
                .insert(param.key.clone(), param.default.clone());
        }
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn reset_all(&mut self, cx: &mut Context<Self>) {
        self.push_history(None);
        self.state = StudioState::default_state();
        self.status = "All effects reset".into();
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn clear_all(&mut self, cx: &mut Context<Self>) {
        self.push_history(None);
        for group in &self.schema.groups {
            self.state.enabled.insert(group.id.clone(), false);
        }
        self.status = "All effects cleared".into();
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.sprite.active {
            if self.sprite.undo() {
                self.refresh_sprite_render(cx);
            }
            return;
        }
        let Some(prev) = self.past.pop() else {
            return;
        };
        self.last_edit = None;
        self.future.push(self.state.clone());
        self.state = prev;
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.sprite.active {
            if self.sprite.redo() {
                self.refresh_sprite_render(cx);
            }
            return;
        }
        let Some(next) = self.future.pop() else {
            return;
        };
        self.last_edit = None;
        self.past.push(self.state.clone());
        self.state = next;
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn apply_preset(&mut self, name: &str, cx: &mut Context<Self>) {
        match self.backend.storage.preset_state(name) {
            Ok(next_state) => {
                self.push_history(None);
                self.state = next_state;
                self.status = format!("Applied preset: {name}");
                self.schedule_preview(cx);
                self.schedule_session_save(cx);
                cx.notify();
            }
            Err(err) => {
                self.status = format!("Could not load preset: {err}");
                cx.notify();
            }
        }
    }

    pub fn save_preset(&mut self, name: &str, cx: &mut Context<Self>) {
        match self.backend.storage.save_preset(name, &self.state) {
            Ok(()) => {
                self.refresh_presets();
                self.status = format!("Preset saved: {name}");
            }
            Err(err) => {
                self.status = format!("Could not save preset: {err}");
            }
        }
        cx.notify();
    }

    pub fn rename_preset(&mut self, old_name: &str, new_name: &str, cx: &mut Context<Self>) {
        match self.backend.storage.rename_preset(old_name, new_name) {
            Ok(()) => {
                self.refresh_presets();
                self.status = format!("Preset renamed to {new_name}");
            }
            Err(err) => {
                self.status = format!("Could not rename preset: {err}");
            }
        }
        cx.notify();
    }

    pub fn delete_preset(&mut self, name: &str, cx: &mut Context<Self>) {
        match self.backend.storage.delete_preset(name) {
            Ok(()) => {
                self.refresh_presets();
                self.status = format!("Preset deleted: {name}");
            }
            Err(err) => {
                self.status = format!("Could not delete preset: {err}");
            }
        }
        cx.notify();
    }

    pub fn refresh_presets(&mut self) {
        self.presets = self.backend.storage.list_presets(None);
    }

    pub fn set_view_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        if self.view.mode == mode {
            return;
        }
        self.view.mode = mode.to_string();
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn set_zoom(&mut self, fit: bool, zoom: f64, cx: &mut Context<Self>) {
        self.view.fit = fit;
        self.view.zoom = zoom.clamp(0.1, 64.0);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn set_wipe(&mut self, wipe: f64, cx: &mut Context<Self>) {
        self.view.wipe = wipe.clamp(0.0, 1.0);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn toggle_focus(&mut self, cx: &mut Context<Self>) {
        self.view.focus = !self.view.focus;
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn move_group(&mut self, group_id: &str, delta: isize, cx: &mut Context<Self>) {
        let mut next = self.state.clone();
        if next.move_group(group_id, delta) {
            self.push_history(None);
            self.state = next;
            self.status = format!("Reordered {group_id}");
            self.schedule_preview(cx);
            self.schedule_session_save(cx);
            cx.notify();
        }
    }

    pub fn set_group_mix(&mut self, group_id: &str, mix: f32, cx: &mut Context<Self>) {
        self.push_history(Some(&format!("mix:{group_id}")));
        self.state.set_group_mix(group_id, mix);
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn cycle_group_blend(&mut self, group_id: &str, cx: &mut Context<Self>) {
        let modes = ["normal", "screen", "overlay", "multiply", "difference"];
        let current = self.state.group_blend(group_id);
        let pos = modes.iter().position(|m| *m == current).unwrap_or(0);
        let next = modes[(pos + 1) % modes.len()];
        self.push_history(None);
        self.state.set_group_blend(group_id, next);
        self.status = format!("{group_id} blend: {next}");
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn toggle_histogram(&mut self, cx: &mut Context<Self>) {
        self.show_histogram = !self.show_histogram;
        if self.show_histogram && self.histogram.is_none() {
            self.schedule_preview(cx);
        }
        cx.notify();
    }

    pub fn toggle_eyedropper(&mut self, cx: &mut Context<Self>) {
        self.eyedropper = !self.eyedropper;
        self.status = if self.eyedropper {
            "Eyedropper active — click on canvas to sample color".into()
        } else {
            "Ready".into()
        };
        cx.notify();
    }

    pub fn pick_color_at(&mut self, u: f32, v: f32, cx: &mut Context<Self>) {
        if let Some([r, g, b]) = sample_preview_pixel(&self.backend, u, v) {
            let hex = format!("#{r:02x}{g:02x}{b:02x}");
            self.last_picked_hex = Some(hex.clone());
            self.status = format!("Picked {hex} (RGB {r}, {g}, {b}) — copied");
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(hex));
            self.eyedropper = false;
            cx.notify();
        }
    }

    pub fn save_snapshot_a(&mut self, cx: &mut Context<Self>) {
        self.snapshot_a = Some(self.state.clone());
        self.status = "Saved Snapshot A".into();
        cx.notify();
    }

    pub fn load_snapshot_a(&mut self, cx: &mut Context<Self>) {
        if let Some(snap) = self.snapshot_a.clone() {
            self.push_history(None);
            self.state = snap;
            self.status = "Loaded Snapshot A".into();
            self.schedule_preview(cx);
            self.schedule_session_save(cx);
            cx.notify();
        } else {
            self.save_snapshot_a(cx);
        }
    }

    pub fn save_snapshot_b(&mut self, cx: &mut Context<Self>) {
        self.snapshot_b = Some(self.state.clone());
        self.status = "Saved Snapshot B".into();
        cx.notify();
    }

    pub fn load_snapshot_b(&mut self, cx: &mut Context<Self>) {
        if let Some(snap) = self.snapshot_b.clone() {
            self.push_history(None);
            self.state = snap;
            self.status = "Loaded Snapshot B".into();
            self.schedule_preview(cx);
            self.schedule_session_save(cx);
            cx.notify();
        } else {
            self.save_snapshot_b(cx);
        }
    }

    pub fn randomize_effects(&mut self, cx: &mut Context<Self>) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
            .unwrap_or(1337);
        let pick = |s: u64, shift: u32, max: usize| -> usize {
            let x = s.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (shift as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            (x as usize) % max.max(1)
        };
        let names = cyberpunk_engine::presets::builtin_names();
        let chosen = &names[pick(seed, 1, names.len())];
        if let Some(preset) = cyberpunk_engine::presets::builtin_preset(chosen) {
            self.push_history(None);
            let mut next = cyberpunk_engine::state_from_preset(&preset);
            // Sprinkle one bonus retro effect for creative variation
            let extras = ["crt", "anamorphic", "blueprint", "datamosh", "bloom", "scanlines"];
            let bonus = extras[pick(seed, 2, extras.len())];
            next.set_enabled(bonus, true);
            if bonus == "datamosh" {
                next.set("datamosh_seed", ((seed % 999) + 1) as i64);
            }
            self.state = next;
            self.status = format!("Mutated: {chosen} + {bonus}");
            self.schedule_preview(cx);
            self.schedule_session_save(cx);
            cx.notify();
        }
    }

    pub fn paste_image_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let tmp = std::env::temp_dir().join("cyberpunk_studio_clipboard.png");
        let got_image = std::process::Command::new("wl-paste")
            .args(["--type", "image/png"])
            .output()
            .ok()
            .filter(|o| o.status.success() && !o.stdout.is_empty())
            .or_else(|| {
                std::process::Command::new("xclip")
                    .args(["-selection", "clipboard", "-t", "image/png", "-o"])
                    .output()
                    .ok()
                    .filter(|o| o.status.success() && !o.stdout.is_empty())
            });
        if let Some(output) = got_image {
            if std::fs::write(&tmp, &output.stdout).is_ok() {
                self.open_path(tmp, false, cx);
                self.status = "Pasted image from clipboard".into();
                cx.notify();
                return;
            }
        }
        self.status = "No PNG image found in clipboard (requires wl-paste or xclip)".into();
        cx.notify();
    }

    pub fn copy_image_to_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(img) = self.backend.last_preview_rgb.lock().ok().and_then(|g| g.clone()) else {
            self.status = "No preview to copy".into();
            cx.notify();
            return;
        };
        let tmp = std::env::temp_dir().join("cyberpunk_studio_copy.png");
        if img.save(&tmp).is_err() {
            self.status = "Failed to encode clipboard image".into();
            cx.notify();
            return;
        }
        let copied = std::process::Command::new("wl-copy")
            .args(["--type", "image/png"])
            .stdin(std::process::Stdio::from(std::fs::File::open(&tmp).unwrap()))
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
            || std::process::Command::new("xclip")
                .args(["-selection", "clipboard", "-t", "image/png", "-i"])
                .arg(&tmp)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
        self.status = if copied {
            "Copied preview image to clipboard".into()
        } else {
            "Copy requires wl-copy or xclip on Linux".into()
        };
        cx.notify();
    }

    pub fn import_preset_file(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Ok(text) = std::fs::read_to_string(path) else {
            self.status = "Could not read preset file".into();
            cx.notify();
            return;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
            self.status = "Invalid preset JSON file".into();
            cx.notify();
            return;
        };
        let name = json
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("imported")
                    .to_string()
            });
        let imported = if json.get("values").is_some() {
            StudioState::from_json(&json)
        } else {
            cyberpunk_engine::state_from_preset(&json)
        };
        self.push_history(None);
        self.state = imported;
        self.save_preset(&name, cx);
        self.status = format!("Imported preset: {name}");
        self.schedule_preview(cx);
        self.schedule_session_save(cx);
        cx.notify();
    }

    pub fn export_preset_file(&mut self, name: &str, path: &Path, cx: &mut Context<Self>) {
        let mut json = self.state.to_json();
        if let Some(obj) = json.as_object_mut() {
            obj.insert("name".into(), serde_json::Value::String(name.to_string()));
        }
        let Ok(bytes) = serde_json::to_vec_pretty(&json) else {
            return;
        };
        match std::fs::write(path, bytes) {
            Ok(_) => self.status = format!("Exported preset to {}", path.display()),
            Err(e) => self.status = format!("Preset export failed: {e}"),
        }
        cx.notify();
    }

    pub fn set_preview_max_size(&mut self, max_size: u32, cx: &mut Context<Self>) {
        self.settings.preview_max_size = max_size;
        let _ = self.backend.storage.save_settings(&self.settings);
        self.schedule_preview(cx);
        cx.notify();
    }

    pub fn update_export_settings(
        &mut self,
        quality: u8,
        preserve_exif: bool,
        last_export_dir: Option<String>,
    ) {
        self.settings.export_quality = quality;
        self.settings.preserve_exif = preserve_exif;
        if last_export_dir.is_some() {
            self.settings.last_export_dir = last_export_dir;
        }
        let _ = self.backend.storage.save_settings(&self.settings);
    }

    pub fn schedule_preview(&mut self, cx: &mut Context<Self>) {
        if self.sprite.active && self.sprite.apply_fx_to_sprite {
            self.refresh_sprite_render(cx);
        }
        if self.image.is_none() {
            return;
        }
        self.preview_generation = self.preview_generation.wrapping_add(1);
        self.preview_dirty = true;
        if self.preview_in_flight {
            // Single-flight coalescing: the active worker will pick up the
            // latest state immediately upon completing its current frame.
            return;
        }
        self.spawn_preview_worker(cx);
    }

    fn spawn_preview_worker(&mut self, cx: &mut Context<Self>) {
        self.preview_in_flight = true;
        self.preview_dirty = false;
        self.rendering = true;

        let state_snapshot = self.state.clone();
        let max_edge = self.settings.preview_max_size;
        let compute_histogram = self.show_histogram;
        let backend = self.backend.clone();

        self.preview_task = Some(cx.spawn(async move |this, cx| {
            let rendered = cx
                .background_executor()
                .spawn(async move {
                    render_preview_gpu(&backend, &state_snapshot, max_edge, compute_histogram)
                })
                .await;

            let _ = this.update(cx, |model, cx| {
                model.preview_in_flight = false;
                match rendered {
                    Ok(payload) => {
                        model.preview_image = Some(payload.image);
                        model.preview_width = payload.width;
                        model.preview_height = payload.height;
                        model.preview_duration_ms = payload.duration_ms;
                        if let Some(hist) = payload.histogram {
                            model.histogram = Some(hist);
                        }
                    }
                    Err(err) => {
                        model.status = format!("Render failed: {err}");
                    }
                }
                if model.preview_dirty && model.image.is_some() {
                    model.spawn_preview_worker(cx);
                } else {
                    model.rendering = false;
                }
                cx.notify();
            });
        }));
    }

    pub fn refresh_sprite_render(&mut self, cx: &mut Context<Self>) {
        if let Some(mut rgba) = self.sprite.render_current_rgba() {
            if self.sprite.apply_fx_to_sprite {
                rgba = cyberpunk_engine::process_state_rgba(&rgba, &self.state);
            }
            self.sprite_render = Some(rgba_to_render_image(&rgba));
        } else {
            self.sprite_render = None;
        }
        cx.notify();
    }

    pub fn new_blank_sprite(&mut self, width: u32, height: u32, cx: &mut Context<Self>) {
        self.sprite.new_blank(width, height);
        self.status = format!("New sprite {width}×{height}");
        self.set_zoom(true, 1.0, cx);
        self.refresh_sprite_render(cx);
    }

    pub fn convert_image_to_sprite(&mut self, cx: &mut Context<Self>) {
        let Some(loaded) = self.backend.session.get() else {
            self.status = "Open an image first or create a new sprite".into();
            cx.notify();
            return;
        };
        let name = self
            .image
            .as_ref()
            .map(|i| i.name.clone())
            .unwrap_or_else(|| "sprite".into());
        self.sprite.from_rgba(loaded.rgba.clone(), &name);
        self.status = format!("Editing sprite {}×{}", loaded.width(), loaded.height());
        self.refresh_sprite_render(cx);
    }

    pub fn toggle_sprite_mode(&mut self, cx: &mut Context<Self>) {
        if !self.sprite.active {
            if self.sprite.doc.is_none() {
                if self.backend.session.get().is_some() {
                    self.convert_image_to_sprite(cx);
                } else {
                    self.new_blank_sprite(32, 32, cx);
                }
                return;
            }
            self.sprite.active = true;
            self.status = "Sprite Editor active".into();
            self.refresh_sprite_render(cx);
        } else {
            self.sprite.active = false;
            self.sprite.playing = false;
            self.playback_task = None;
            self.status = "FX Studio active".into();
            cx.notify();
        }
    }

    pub fn toggle_sprite_playback(&mut self, cx: &mut Context<Self>) {
        if !self.sprite.active {
            return;
        }
        self.sprite.playing = !self.sprite.playing;
        if !self.sprite.playing {
            self.playback_task = None;
            self.refresh_sprite_render(cx);
            return;
        }
        self.playback_task = Some(cx.spawn(async move |this, cx| {
            loop {
                let delay_ms = this
                    .read_with(cx, |m, _| {
                        if !m.sprite.playing {
                            return None;
                        }
                        m.sprite
                            .doc
                            .as_ref()
                            .and_then(|d| d.frames.get(d.active_frame))
                            .map(|f| f.duration_ms.max(20))
                    })
                    .ok()
                    .flatten();
                let Some(ms) = delay_ms else {
                    break;
                };
                cx.background_executor()
                    .timer(Duration::from_millis(ms as u64))
                    .await;
                let keep_going = this
                    .update(cx, |m, cx| {
                        if !m.sprite.playing {
                            return false;
                        }
                        m.sprite.step_frame();
                        m.refresh_sprite_render(cx);
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
        cx.notify();
    }

    pub fn cycle_grid_size(&mut self, cx: &mut Context<Self>) {
        self.sprite.grid_size = match self.sprite.grid_size {
            0 => 1,
            1 => 8,
            8 => 16,
            16 => 32,
            _ => 0,
        };
        self.status = if self.sprite.grid_size == 0 {
            "Grid hidden".into()
        } else {
            format!("Grid {}×{}", self.sprite.grid_size, self.sprite.grid_size)
        };
        cx.notify();
    }

    pub fn toggle_tiled_preview(&mut self, cx: &mut Context<Self>) {
        self.sprite.tiled_preview = !self.sprite.tiled_preview;
        self.status = if self.sprite.tiled_preview {
            "3×3 seamless tile preview ON".into()
        } else {
            "Tile preview OFF".into()
        };
        cx.notify();
    }

    pub fn open_aseprite_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("sprite")
            .to_string();
        match std::fs::read(&path).and_then(|bytes| {
            cyberpunk_engine::decode_aseprite(&bytes, &name)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
        }) {
            Ok(doc) => {
                let (w, h) = (doc.width, doc.height);
                self.sprite.set_doc(doc);
                self.status = format!("Opened Aseprite {name} ({w}×{h})");
                self.refresh_sprite_render(cx);
            }
            Err(e) => {
                self.status = format!("Failed to open Aseprite: {e}");
                cx.notify();
            }
        }
    }

    pub fn save_aseprite_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(doc) = self.sprite.doc.as_ref() else {
            self.status = "No sprite open to save".into();
            cx.notify();
            return;
        };
        match cyberpunk_engine::encode_aseprite(doc)
            .and_then(|b| crate::export::write_atomic(&path, &b).map_err(|e| e.to_string()))
        {
            Ok(()) => {
                self.status = format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy());
            }
            Err(e) => {
                self.status = format!("Aseprite save failed: {e}");
            }
        }
        cx.notify();
    }

    pub fn import_palette_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported")
            .to_string();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        match std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| cyberpunk_engine::Palette::from_bytes(&name, &ext, &bytes))
        {
            Ok(pal) => {
                let count = pal.len();
                let csv = pal.to_hex_csv();
                if let Some(doc) = self.sprite.doc.as_mut() {
                    doc.palette = pal;
                }
                self.state.set("palette", csv);
                self.state.set("theme_custom_colors", self.state.get("palette").cloned().unwrap_or(Value::None));
                self.status = format!("Imported palette '{name}' ({count} colors)");
                self.refresh_sprite_render(cx);
                self.schedule_preview(cx);
            }
            Err(e) => {
                self.status = format!("Palette import failed: {e}");
                cx.notify();
            }
        }
    }

    pub fn export_palette_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let pal = self
            .sprite
            .doc
            .as_ref()
            .map(|d| d.palette.clone())
            .unwrap_or_default();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("gpl")
            .to_ascii_lowercase();
        let bytes = match ext.as_str() {
            "ase" => pal.to_ase_bytes(),
            "hex" => pal.to_hex_file().into_bytes(),
            "pal" => pal.to_jasc_pal().into_bytes(),
            _ => pal.to_gpl().into_bytes(),
        };
        match crate::export::write_atomic(&path, &bytes) {
            Ok(()) => {
                self.status = format!("Exported palette {}", path.file_name().unwrap_or_default().to_string_lossy());
            }
            Err(e) => {
                self.status = format!("Palette export failed: {e}");
            }
        }
        cx.notify();
    }

    pub fn schedule_session_save(&mut self, cx: &mut Context<Self>) {
        let json = self.state.to_json();
        let doc = SessionDocument {
            schema: cyberpunk_engine::SCHEMA_VERSION.into(),
            image: self.image.as_ref().map(|i| i.path.clone()),
            values: json["values"].as_object().cloned().unwrap_or_default(),
            enabled: json["enabled"].as_object().cloned().unwrap_or_default(),
            view: self.view.clone(),
        };
        let backend = self.backend.clone();

        self.session_task = Some(cx.spawn(async move |_this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(SESSION_DEBOUNCE_MS))
                .await;
            cx.background_executor()
                .spawn(async move {
                    let _ = backend.storage.save_session(&doc);
                })
                .await;
        }));
    }
}

pub fn create_studio_model(cx: &mut App) -> Entity<StudioModel> {
    cx.new(StudioModel::new)
}

pub fn save_window_size(backend: &Arc<AppState>, width: u32, height: u32) {
    let width = width.clamp(960, 3840);
    let height = height.clamp(600, 2160);
    let mut last = backend.window.lock().unwrap_or_else(|e| e.into_inner());
    if last.map(|s| s.width == width && s.height == height) == Some(true) {
        return;
    }
    let _ = backend
        .storage
        .save_window(&crate::storage::WindowState { width, height });
    *last = Some(crate::storage::WindowState { width, height });
}

pub fn is_supported_image_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff" | "ase" | "aseprite"
    )
}
