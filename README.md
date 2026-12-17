# Cyberpunk Studio

A retro-futuristic image workstation. Pure-Rust desktop app built with **GPUI**
and a pure-Rust image processing engine.

Fifteen effects, live preview, presets, before/after comparison and full
resolution export — rendered directly to the GPU without any webview or Node.js
runtime.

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
cargo test --workspace                 # runs engine + studio tests
cargo test -p cyberpunk-engine         # runs engine tests only
cargo build --release -p cyberpunk-studio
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

All 15 groups are generated from `cyberpunk-engine`'s parameter schema. Each
group has an on/off switch and a per-group reset; every parameter has a slider,
switch, selector, hex color, or palette control, and rarely-used knobs live in
an *Advanced* section.

**Library**

* Twelve built-in looks with live-rendered thumbnails: `cyberpunk`, `retro_wave`,
  `blade_runner`, `dark_mocha`, `nord`, `dracula`, `gameboy_dmg`, `matrix_code`,
  `glitch_core`, `riso_print`, `landscape_vivid`, `clean_sharp`.
* Custom presets: save, rename, delete. Stored as one JSON file per preset in
  `~/.config/studio.cyberpunk.app/presets` on Linux.
* Recent files list.

**Export**

PNG, JPEG and WebP at the full resolution of the source image, rendered from the
current parameter state. JPEG/WebP expose a quality setting, EXIF can be
preserved, and overwriting an existing file asks first.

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
| `Ctrl+Shift+R` | Reset every effect |

---

## Project layout

```
cyberpunk/
├── Cargo.toml
├── rust-toolchain.toml
└── crates/
    ├── cyberpunk-engine/   # pure Rust image engine (no UI, no I/O)
    └── cyberpunk-studio/   # GPUI desktop app, storage, export, and tests
```
