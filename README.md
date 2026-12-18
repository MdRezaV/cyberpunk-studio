# Cyberpunk Studio

A retro-futuristic image workstation. Pure-Rust desktop app built with **GPUI**
and a pure-Rust image processing engine.

Twenty-five effects, reorderable stack with per-effect blend modes and opacity,
incremental stage caching, live RGB histogram, A/B snapshots, presets,
before/after comparison, headless batch CLI, and full-resolution or animated GIF
export — rendered directly to the GPU without any webview or Node.js runtime.

---

## Requirements

| Tool | Version |
|---|---|
| Rust | 1.100.1+ (configured via `rust-toolchain.toml`) |
| System (Linux) | Wayland / X11, Vulkan, xkbcommon, Fontconfig, FreeType, GTK3/xdg-desktop-portal (for native file dialogs) |

---

## Quick start

```bash
cargo run -p cyberpunk-studio          # launches the GPUI desktop app
cargo run -p cyberpunk-cli -- --help   # headless batch CLI / GIF loop generator
cargo test --workspace                 # runs engine + studio tests
cargo test -p cyberpunk-engine         # runs engine tests only
cargo build --release -p cyberpunk-studio -p cyberpunk-cli
```

---

## Features

**Workspace**

* Drag & drop an image onto the window, or use **Open** (`Ctrl+O`).
* Live preview: the pipeline re-runs from the *immutable original* whenever a
  parameter changes (120 ms debounce, stale results are dropped) and uploads
  directly to a GPUI `RenderImage`.
* Comparison modes: before/after **Wipe** (draggable divider), **Split**
  (side-by-side), **Processed**, **Original**.
* Zoom around cursor / pan / fit, actual size (`1:1`), focus mode (`F11` hides
  the side panels).
* Undo / redo with 600 ms coalescing of quick edits.

**The session**

The studio remembers what it was doing, so the next launch finds it as it was
left:

| What | Where |
|---|---|
| The open picture, parameters, enabled groups, view mode & zoom | `session.json` |
| Preview quality, export quality, EXIF, last export folder, recent files | `settings.json` |
| The size of the window | `window.json` |

**Effect stack**

* **Reorderable stack & blending**: All 25 effect groups are generated from
  `cyberpunk-engine`'s parameter schema (`transform`, `tone`, `color`,
  `color_theme`, `posterize`, `pixelate`, `irregular_pixels`, `typewriter`,
  `quantize`, `chromatic`, `glitch`, `noise`, `neon`, `scanlines`, `vignette`,
  `vhs`, `halftone`, `bloom`, `pixelsort`, `gradient`, `crt`, `anamorphic`,
  `blueprint`, `datamosh`, `ansi_art`). Each group has up/down reorder buttons,
  per-group `BLEND` mode (`normal`, `screen`, `overlay`, `multiply`,
  `difference`), `MIX` opacity, on/off switch, and per-group reset.
* **Stage caching**: `PipelineCache` caches intermediate buffers so tweaking
  late effects skips earlier heavy stages.

**Library**

* Twelve built-in looks with live-rendered thumbnails: `cyberpunk`, `retro_wave`,
  `blade_runner`, `dark_mocha`, `nord`, `dracula`, `gameboy_dmg`, `matrix_code`,
  `glitch_core`, `riso_print`, `landscape_vivid`, `clean_sharp`.
* Custom presets: save, rename, delete. Stored as one JSON file per preset in
  `~/.config/studio.cyberpunk.app/presets` on Linux.
* Recent files list.

**Export**

PNG, JPEG, WebP, TIFF, BMP, and animated looping **GIF** (deterministic seed +
glitch/VHS pulse progression). JPEG/WebP expose a quality setting, EXIF can be
preserved, and overwriting an existing file asks first.

**CLI / Batch mode**

```bash
cyberpunk-cli input.png -p cyberpunk -o out.png
cyberpunk-cli ./photos -p retro_wave -f webp -o ./out
cyberpunk-cli input.png -p glitch_core --frames 12 --fps 10 -o loop.gif
cyberpunk-cli --list-presets
```

---

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+O` | Open image |
| `Ctrl+E` | Export |
| `Ctrl+S` | Save preset |
| `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` | Undo / redo |
| `C` | Toggle before/after wipe |
| `O` / `P` / `W` / `S` | Original / processed / wipe / split view |
| `F11` | Focus the canvas |
| `Ctrl+0` | Fit to window |
| `Ctrl+1` | Actual size (100%) |
| `Ctrl++` / `Ctrl+-` | Zoom in / out |
| `Ctrl+V` / `Ctrl+Shift+C` | Paste image / copy preview (Linux `wl-paste`/`xclip`) |
| `I` | Toggle canvas eyedropper |
| `H` | Toggle live RGB/Luma histogram |
| `R` | Mutate / randomize effects |
| `Ctrl+Shift+R` | Reset every effect |

---

## Project layout

```
cyberpunk/
├── Cargo.toml
├── rust-toolchain.toml
└── crates/
    ├── cyberpunk-engine/   # pure Rust image engine (no UI, no I/O)
    ├── cyberpunk-studio/   # GPUI desktop app, storage, export, and tests
    └── cyberpunk-cli/      # headless batch processor & GIF loop generator
```
