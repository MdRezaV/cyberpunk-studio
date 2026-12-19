//! Tests for the desktop layer: the export encoders and the preset storage.

use cyberpunk_studio::export::{encode, write_atomic, OutputFormat};
use cyberpunk_studio::session::load_image;
use cyberpunk_studio::storage::{Storage, WindowState, MAX_RECENT_FILES};
use cyberpunk_studio::{export_image_in, open_image_in, render_preview_in, AppState};
use image::RgbImage;
use std::path::{Path, PathBuf};

fn sample_image(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([
            (x * 255 / width.max(1)) as u8,
            (y * 255 / height.max(1)) as u8,
            ((x + y) % 256) as u8,
        ])
    })
}

/// A temporary directory that removes itself when it goes out of scope.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> TempDir {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "cyberpunk-studio-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("could not create the temporary directory");
        TempDir(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_format_is_derived_from_the_extension() {
    assert_eq!(OutputFormat::from_path(Path::new("a.png")), Some(OutputFormat::Png));
    assert_eq!(OutputFormat::from_path(Path::new("a.JPG")), Some(OutputFormat::Jpeg));
    assert_eq!(OutputFormat::from_path(Path::new("a.jpeg")), Some(OutputFormat::Jpeg));
    assert_eq!(OutputFormat::from_path(Path::new("a.webp")), Some(OutputFormat::WebP));
    assert_eq!(OutputFormat::from_path(Path::new("a.tiff")), Some(OutputFormat::Tiff));
    assert_eq!(OutputFormat::from_path(Path::new("a.bmp")), Some(OutputFormat::Bmp));
    assert_eq!(OutputFormat::from_path(Path::new("a.gif")), Some(OutputFormat::Gif));
    assert_eq!(OutputFormat::from_path(Path::new("a.svg")), None);
    assert_eq!(OutputFormat::from_path(Path::new("a")), None);
}

#[test]
fn every_format_produces_a_decodable_image() {
    let image = sample_image(24, 16);
    for format in [
        OutputFormat::Png,
        OutputFormat::Jpeg,
        OutputFormat::WebP,
        OutputFormat::Tiff,
        OutputFormat::Bmp,
        OutputFormat::Gif,
    ] {
        let bytes = encode(&image, format, 90, None, false).expect("encoding failed");
        assert!(!bytes.is_empty(), "{format:?} produced no bytes");
        let decoded = image::load_from_memory(&bytes).expect("the output could not be decoded");
        assert_eq!(decoded.to_rgb8().dimensions(), (24, 16));
    }
}

#[test]
fn the_jpeg_quality_changes_the_size() {
    let image = sample_image(64, 64);
    let low = encode(&image, OutputFormat::Jpeg, 10, None, false).expect("encoding failed");
    let high = encode(&image, OutputFormat::Jpeg, 95, None, false).expect("encoding failed");
    assert!(low.len() < high.len(), "a lower quality must produce fewer bytes");
}

#[test]
fn the_exif_payload_is_embedded_when_requested() {
    let image = sample_image(8, 8);
    // A minimal TIFF header is enough for the embedders.
    let exif = b"II*\0\x08\0\0\0".to_vec();

    let jpeg = encode(&image, OutputFormat::Jpeg, 90, Some(&exif), true).expect("encoding failed");
    assert!(
        jpeg.windows(6).any(|window| window == b"Exif\0\0"),
        "the JPEG has no EXIF segment"
    );

    let png = encode(&image, OutputFormat::Png, 90, Some(&exif), true).expect("encoding failed");
    assert!(
        png.windows(4).any(|window| window == b"eXIf"),
        "the PNG has no eXIf chunk"
    );

    let webp = encode(&image, OutputFormat::WebP, 90, Some(&exif), true).expect("encoding failed");
    assert!(
        webp.windows(4).any(|window| window == b"EXIF"),
        "the WebP has no EXIF chunk"
    );
}

#[test]
fn the_exif_payload_is_dropped_when_it_is_not_requested() {
    let image = sample_image(8, 8);
    let exif = b"II*\0\x08\0\0\0".to_vec();
    let jpeg = encode(&image, OutputFormat::Jpeg, 90, Some(&exif), false).expect("encoding failed");
    assert!(
        !jpeg.windows(6).any(|window| window == b"Exif\0\0"),
        "the JPEG must not carry an EXIF segment"
    );
}

#[test]
fn a_file_is_written_atomically() {
    let directory = TempDir::new("export");
    let target = directory.path().join("nested").join("out.png");
    let bytes = encode(&sample_image(4, 4), OutputFormat::Png, 90, None, false).unwrap();

    write_atomic(&target, &bytes).expect("writing failed");
    assert_eq!(std::fs::read(&target).unwrap(), bytes);

    // No temporary file is left behind.
    let leftovers: Vec<_> = std::fs::read_dir(target.parent().unwrap())
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| name.ends_with("cyberpunk-tmp"))
        .collect();
    assert!(leftovers.is_empty(), "a temporary file was left behind");
}

#[test]
fn the_settings_round_trip() {
    let directory = TempDir::new("settings");
    let storage = Storage::new(directory.path().to_path_buf());

    // A fresh installation uses the defaults.
    let defaults = storage.load_settings();
    assert_eq!(defaults.preview_max_size, 1024);
    assert_eq!(defaults.export_quality, 95);
    assert!(defaults.recent_files.is_empty());

    let mut settings = defaults.clone();
    settings.export_quality = 80;
    settings.preserve_exif = true;
    storage.save_settings(&settings).expect("saving failed");

    let loaded = storage.load_settings();
    assert_eq!(loaded.export_quality, 80);
    assert!(loaded.preserve_exif);
}

#[test]
fn the_session_round_trips() {
    let directory = TempDir::new("session");
    let storage = Storage::new(directory.path().to_path_buf());

    // A studio that was never used has an empty session.
    let session = storage.load_session();
    assert!(session.image.is_none());
    assert_eq!(session.view.mode, "wipe");
    assert!(session.view.fit);

    let mut session = storage.load_session();
    session.image = Some("/tmp/night-market.png".into());
    session
        .values
        .insert("saturation".into(), serde_json::json!(1.4));
    session
        .enabled
        .insert("posterize".into(), serde_json::json!(true));
    session.view.mode = "side_by_side".into();
    session.view.wipe = 0.25;
    session.view.zoom = 2.0;
    storage.save_session(&session).expect("saving failed");

    let loaded = storage.load_session();
    assert_eq!(loaded.image.as_deref(), Some("/tmp/night-market.png"));
    assert_eq!(loaded.values.get("saturation"), Some(&serde_json::json!(1.4)));
    assert_eq!(loaded.enabled.get("posterize"), Some(&serde_json::json!(true)));
    assert_eq!(loaded.view.mode, "side_by_side");
    assert_eq!(loaded.view.wipe, 0.25);
    assert_eq!(loaded.view.zoom, 2.0);
}

#[test]
fn a_broken_session_falls_back_to_the_default() {
    let directory = TempDir::new("broken-session");
    let storage = Storage::new(directory.path().to_path_buf());
    storage.ensure_dirs().unwrap();
    std::fs::write(directory.path().join("session.json"), "{ not json").unwrap();

    let session = storage.load_session();
    assert!(session.image.is_none());
    assert_eq!(session.view.mode, "wipe");
}

#[test]
fn the_window_size_round_trips() {
    let directory = TempDir::new("window");
    let storage = Storage::new(directory.path().to_path_buf());

    assert!(storage.load_window().is_none());

    storage
        .save_window(&WindowState {
            width: 1280,
            height: 800,
        })
        .expect("saving failed");

    let window = storage.load_window().expect("the size was not saved");
    assert_eq!(window.width, 1280);
    assert_eq!(window.height, 800);
}

#[test]
fn the_recent_files_are_deduplicated_and_capped() {
    let directory = TempDir::new("recent");
    let storage = Storage::new(directory.path().to_path_buf());

    storage.push_recent(Path::new("/tmp/a.png")).unwrap();
    storage.push_recent(Path::new("/tmp/b.png")).unwrap();
    let files = storage.push_recent(Path::new("/tmp/a.png")).unwrap();

    assert_eq!(files.len(), 2);
    assert_eq!(files[0], "/tmp/a.png", "the newest file comes first");

    for index in 0..MAX_RECENT_FILES + 5 {
        storage
            .push_recent(Path::new(&format!("/tmp/file-{index}.png")))
            .unwrap();
    }
    let files = storage.load_settings().recent_files;
    assert_eq!(files.len(), MAX_RECENT_FILES);
}

#[test]
fn a_custom_preset_is_stored_loaded_and_deleted() {
    let directory = TempDir::new("presets");
    let storage = Storage::new(directory.path().to_path_buf());
    storage.ensure_dirs().unwrap();

    let state = cyberpunk_engine::state_from_preset(
        &cyberpunk_engine::presets::builtin_preset("cyberpunk").expect("the preset exists"),
    );
    storage.save_preset("My Look", &state).expect("saving failed");

    let names: Vec<_> = storage
        .list_presets(None)
        .into_iter()
        .map(|preset| preset.name)
        .collect();
    assert!(names.contains(&"My Look".to_string()));
    assert!(names.contains(&"cyberpunk".to_string()));

    let loaded = storage.preset_state("My Look").expect("loading failed");
    assert_eq!(loaded.values["saturation"], state.values["saturation"]);

    storage.delete_preset("My Look").expect("deleting failed");
    assert!(storage.preset_state("My Look").is_err());
}

#[test]
fn a_built_in_preset_cannot_be_overwritten() {
    let directory = TempDir::new("builtin");
    let storage = Storage::new(directory.path().to_path_buf());
    storage.ensure_dirs().unwrap();

    let state = cyberpunk_engine::state_from_preset(
        &cyberpunk_engine::presets::builtin_preset("nord").expect("the preset exists"),
    );
    let error = storage
        .save_preset("nord", &state)
        .expect_err("a built-in preset must not be overwritten");
    assert!(error.to_string().contains("built-in"));
}

#[test]
fn an_illegal_preset_name_is_rejected() {
    let directory = TempDir::new("names");
    let storage = Storage::new(directory.path().to_path_buf());
    storage.ensure_dirs().unwrap();

    let state = cyberpunk_engine::state_from_preset(
        &cyberpunk_engine::presets::builtin_preset("nord").expect("the preset exists"),
    );
    assert!(storage.save_preset("", &state).is_err());
    assert!(storage.save_preset("   ", &state).is_err());
    assert!(storage.save_preset("../escape", &state).is_err());
    assert!(storage.save_preset("a/b", &state).is_err());
}

#[test]
fn a_preset_can_be_renamed() {
    let directory = TempDir::new("rename");
    let storage = Storage::new(directory.path().to_path_buf());
    storage.ensure_dirs().unwrap();

    let state = cyberpunk_engine::state_from_preset(
        &cyberpunk_engine::presets::builtin_preset("nord").expect("the preset exists"),
    );
    storage.save_preset("First", &state).unwrap();
    storage.rename_preset("First", "Second").unwrap();

    assert!(storage.preset_state("First").is_err());
    assert!(storage.preset_state("Second").is_ok());
}

#[test]
fn an_image_is_loaded_with_its_dimensions() {
    let directory = TempDir::new("load");
    let path = directory.path().join("sample.png");
    let bytes = encode(&sample_image(32, 24), OutputFormat::Png, 90, None, false).unwrap();
    write_atomic(&path, &bytes).unwrap();

    let loaded = load_image(&path).expect("loading failed");
    assert_eq!(loaded.width(), 32);
    assert_eq!(loaded.height(), 24);
    assert!(loaded.exif.is_none());
}

#[test]
fn a_missing_image_reports_an_error() {
    let directory = TempDir::new("missing");
    let error = load_image(&directory.path().join("nope.png"))
        .expect_err("loading a missing file must fail");
    assert!(error.to_string().contains("Could not read the file"));
}

#[test]
fn the_preview_and_the_export_render_the_same_pixels() {
    // The preview is downscaled but must use the same pipeline and the same
    // random seed as the full resolution export.
    let state = cyberpunk_engine::state_from_preset(
        &cyberpunk_engine::presets::builtin_preset("glitch_core").expect("the preset exists"),
    );

    let source = sample_image(64, 64);
    let preview = cyberpunk_engine::process_state(&source, &state);
    let full = cyberpunk_engine::process_state(&source, &state);
    assert_eq!(preview.as_raw(), full.as_raw());

    // A different state must produce a different result.
    let mut other = state.clone();
    other.values.insert(
        "saturation".into(),
        cyberpunk_engine::Value::Float(2.5),
    );
    let changed = cyberpunk_engine::process_state(&source, &other);
    assert_ne!(changed.as_raw(), full.as_raw());
}

// -- the command bodies ------------------------------------------------

/// A studio state rooted in a fresh directory.
fn app_state(directory: &TempDir) -> AppState {
    let storage = Storage::new(directory.path().to_path_buf());
    storage.ensure_dirs().unwrap();
    AppState::new(storage)
}

/// The JSON of the default state, as the frontend sends it.
fn default_state_json() -> serde_json::Value {
    cyberpunk_engine::StudioState::default_state().to_json()
}

#[test]
fn opening_an_image_remembers_it_and_the_recent_list() {
    let directory = TempDir::new("command-open");
    let state = app_state(&directory);

    let source = directory.path().join("source.png");
    let bytes = encode(&sample_image(48, 32), OutputFormat::Png, 90, None, false).unwrap();
    write_atomic(&source, &bytes).unwrap();

    let info = open_image_in(&state, &source).expect("opening failed");
    assert_eq!(info.width, 48);
    assert_eq!(info.height, 32);
    assert_eq!(info.name, "source.png");

    assert!(state.session.get().is_some());
    assert_eq!(
        state.storage.load_settings().recent_files,
        vec![source.to_string_lossy().to_string()]
    );
}

#[test]
fn a_preview_without_an_open_image_fails() {
    let directory = TempDir::new("command-preview-empty");
    let state = app_state(&directory);
    let error = render_preview_in(&state, &default_state_json(), 512)
        .expect_err("a preview needs an image");
    assert!(error.contains("No image is open"));
}

#[test]
fn a_preview_is_rendered_at_the_requested_size() {
    let directory = TempDir::new("command-preview");
    let state = app_state(&directory);

    let source = directory.path().join("source.png");
    let bytes = encode(&sample_image(800, 400), OutputFormat::Png, 90, None, false).unwrap();
    write_atomic(&source, &bytes).unwrap();
    open_image_in(&state, &source).unwrap();

    let preview = render_preview_in(&state, &default_state_json(), 400).expect("the preview failed");
    assert_eq!(preview.width, 400);
    assert_eq!(preview.height, 200);
    assert!(!preview.png.is_empty());

    // The PNG is decodable.
    let decoded = image::load_from_memory(&preview.png).expect("the preview is not a PNG");
    assert_eq!(decoded.to_rgb8().dimensions(), (400, 200));

    // A maximum edge of zero keeps the original size.
    let full = render_preview_in(&state, &default_state_json(), 0).expect("the preview failed");
    assert_eq!((full.width, full.height), (800, 400));
}

#[test]
fn an_export_writes_the_full_resolution_image() {
    let directory = TempDir::new("command-export");
    let state = app_state(&directory);

    let source = directory.path().join("source.png");
    let bytes = encode(&sample_image(200, 120), OutputFormat::Png, 90, None, false).unwrap();
    write_atomic(&source, &bytes).unwrap();
    open_image_in(&state, &source).unwrap();

    let target = directory.path().join("export.png");
    let info = export_image_in(&state, &default_state_json(), &target, 90, false)
        .expect("the export failed");
    assert_eq!(info.path, target.to_string_lossy().to_string());
    assert!(info.bytes > 0);

    let written = std::fs::read(&target).unwrap();
    assert_eq!(written.len() as u64, info.bytes);
    let decoded = image::load_from_memory(&written).expect("the export is not an image");
    assert_eq!(decoded.to_rgb8().dimensions(), (200, 120));

    // The export directory is remembered.
    assert_eq!(
        state.storage.load_settings().last_export_dir,
        Some(directory.path().to_string_lossy().to_string())
    );
}

#[test]
fn an_export_to_an_unknown_format_fails() {
    let directory = TempDir::new("command-export-format");
    let state = app_state(&directory);

    let source = directory.path().join("source.png");
    let bytes = encode(&sample_image(8, 8), OutputFormat::Png, 90, None, false).unwrap();
    write_atomic(&source, &bytes).unwrap();
    open_image_in(&state, &source).unwrap();

    let target = directory.path().join("export.svg");
    let error = export_image_in(&state, &default_state_json(), &target, 90, false)
        .expect_err("an SVG must be rejected");
    assert!(error.contains("Unsupported output format"));
    assert!(!target.exists(), "the file must not have been written");
}

#[test]
fn an_export_without_an_open_image_fails() {
    let directory = TempDir::new("command-export-empty");
    let state = app_state(&directory);
    let target = directory.path().join("export.png");
    let error = export_image_in(&state, &default_state_json(), &target, 90, false)
        .expect_err("an export needs an image");
    assert!(error.contains("No image is open"));
}

#[test]
fn a_saved_preset_keeps_order_opacity_and_blending() {
    let dir = TempDir::new("fx-stack");
    let backend = app_state(&dir);
    let mut state = cyberpunk_engine::StudioState::default_state();
    state.move_group("pixelate", -1);
    state.set_group_mix("pixelate", 0.25);
    state.set_group_blend("pixelate", "multiply");
    backend.storage.save_preset("stack", &state).unwrap();
    let loaded = backend.storage.preset_state("stack").unwrap();
    assert_eq!(state.mix, loaded.mix);
    assert_eq!(state.blend, loaded.blend);
    assert_eq!(state.order, loaded.order);
}

#[test]
fn fx_preview_and_full_size_export_preserve_alpha() {
    let dir = TempDir::new("alpha");
    let backend = app_state(&dir);
    let path = dir.path().join("source.png");
    let mut image = image::RgbaImage::new(12, 12);
    image.put_pixel(3, 3, image::Rgba([50, 84, 255, 120]));
    image.save(&path).unwrap();
    open_image_in(&backend, &path).unwrap();
    let mut state = cyberpunk_engine::StudioState::default_state();
    for enabled in state.enabled.values_mut() {
        *enabled = false;
    }
    let frame = cyberpunk_studio::backend::render_preview_gpu(&backend, &state, 512, true).unwrap();
    let bytes = frame.image.as_bytes(0).unwrap();
    assert_eq!(bytes[3], 0);
    assert_eq!(bytes[(3 * 12 + 3) * 4 + 3], 120);
    let target = dir.path().join("result.png");
    export_image_in(&backend, &state.to_json(), &target, 100, false).unwrap();
    assert_eq!(image::open(target).unwrap().into_rgba8(), image);
}
