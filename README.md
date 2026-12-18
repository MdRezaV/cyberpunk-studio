# Cyberpunk Studio

A retro-futuristic image & pixel-art workstation. Pure-Rust desktop app built with **GPUI**
and a pure-Rust image/sprite processing engine.

Twenty-seven non-destructive effects, reorderable stack with per-effect blend modes and opacity,
full **RGBA transparency**, Oklab perceptual quantization, 9 dithering algorithms, auto-outline,
orphan cleanup, smart pixelation & pixel-grid detection, EPX Scale2x/3x upscalers, plus a built-in
**Pixel Art / Sprite Editor** with raster layers, drawing tools, symmetry, first-class palette
management (`.gpl`/`.hex`/`.pal`/`.ase`), frame-based animation timeline with onion skinning &
tags, sprite sheet + JSON atlas export, and native **Aseprite (`.ase`/`.aseprite`)** import/export.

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
cargo run -p cyberpunk-cli -- --help   # headless batch CLI / GIF / sprite sheet tool
cargo test --workspace                 # runs engine + studio tests
cargo test -p cyberpunk-engine         # runs engine + pixel-art tests only
cargo build --release -p cyberpunk-studio -p cyberpunk-cli
```

---

## Features

**FX Studio (Non-destructive pipeline)**

* Drag & drop any image or `.ase`/`.aseprite` file onto the window, or use **Open** (`Ctrl+O`).
* **27 reorderable effect groups**: `transform`, `tone`, `color`, `color_theme`, `posterize`,
  `pixelate` (nearest, average, mode, Oklab k-means, edge-aware), `irregular_pixels`,
  `typewriter`, `quantize` (redmean, Oklab, RGB + 9 dithering modes & dither strength),
  `chromatic`, `glitch`, `noise`, `neon`, `scanlines`, `vignette`, `vhs`, `halftone`, `bloom`,
  `pixelsort`, `gradient`, `crt`, `anamorphic`, `blueprint`, `datamosh`, `ansi_art`,
  `pixel_cleanup` (orphan removal & alpha de-fringing), and `auto_outline` (4-way, 8-way, inner).
* Comparison modes: **Wipe**, **Split**, **Processed**, **Original**.
* Live RGB/Luma histogram, eyedropper, A/B snapshots, 12 built-in looks, and custom JSON presets.
* Full **RGBA transparency** support across the engine, canvas checkerboard, and PNG/WebP/TIFF/GIF export.

**Pixel Art / Sprite Editor (`Tab` or `New` / `Pixel`)**

* **New blank sprite** dialog (`Ctrl+N`) with presets (`16x16`, `32x32`, `64x64`, `128x128`, `256x256`).
* **14 drawing tools**: Pencil (with pixel-perfect L-corner cleaner), Eraser, Flood Fill (contiguous/global),
  Line, Rect, Filled Rect, Ellipse, Filled Ellipse, Bayer 4×4 Dither Brush, Shade Brush (darken/lighten),
  Marquee, Lasso, Move, and Eyedropper.
* **Symmetry axes**: Mirror Horizontal, Mirror Vertical, Radial 4-way, with live canvas guide lines.
* **Raster Layer Stack**: add, duplicate, delete, reorder, visibility, lock, opacity, blend modes
  (`Normal`, `Multiply`, `Screen`, `Overlay`, `Diff`, `Add`, `Darken`, `Lighten`), Flatten, plus
  optional **Live FX** overlay on top of raw pixel layers.
* **Palette Manager**: visual swatches (left = FG, right = BG), hue-shifted ramp generator, live
  color usage & unused-swatch pruning, **Indexed Color Mode** (swatch edits remap pixels live),
  built-in classic palettes (`Sweetie 16`, `PICO-8`, `EDG 32`, `DB16`, `GameBoy DMG`, `CGA`,
  `Dark Mocha`, `Nord`, `Dracula`), and import/export for `.gpl`, `.hex`, `.pal`, and `.ase`.
* **Animation Timeline**: add/duplicate/delete frames, per-frame duration (`ms`), Play/Pause preview,
  **Onion Skinning**, and animation tags.
* **Canvas aids**: zoom up to **64×** (`6400%`), configurable pixel/tile grid (`1×1`, `8×8`, `16×16`,
  `32×32`), transparency checkerboard, hover pixel reticle + `(X, Y)` readout, and **3×3 seamless
  tiled preview**.

**Export & Interoperability**

* PNG, JPEG, WebP, TIFF, BMP, animated GIF (FX loop or real sprite timeline frames).
* **Integer & Pixel-Art Upscaling**: `1×`, `2×`, `4×`, `8×`, `16×` nearest-neighbor, plus **EPX Scale2x / Scale3x**.
* **Sprite Sheet + JSON metadata** sidecar export (Aseprite-compatible rects, durations, frameTags).
* Native **Aseprite (`.ase`/`.aseprite`)** binary import & export (layers, blend modes, opacity,
  zlib-compressed cels, frame durations, palette, and tags).

**CLI / Batch mode**

```bash
cyberpunk-cli input.png -p cyberpunk -o out.png
cyberpunk-cli photo.png --palette pico8 --dither atkinson --oklab --upscale 4x -o pixel.png
cyberpunk-cli sprite.png --outline 000000 --cleanup-orphans --upscale scale2x -o out.png
cyberpunk-cli hero.aseprite --sprite-sheet --upscale 2x -o hero_sheet.png
cyberpunk-cli input.png -p glitch_core --frames 12 --fps 10 -o loop.gif
cyberpunk-cli --list-presets
cyberpunk-cli --list-palettes
```

---

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+O` / `Ctrl+N` | Open image or `.aseprite` / New pixel sprite |
| `Ctrl+E` / `Ctrl+S` | Export / Save preset |
| `Tab` | Toggle FX Studio / Pixel Sprite Editor |
| `Ctrl+G` / `Ctrl+T` | Cycle pixel/tile grid / Toggle 3×3 seamless tile preview |
| `Space` | Play / Pause animation timeline |
| `B` / `E` / `G` / `L` / `U` / `M` | Pencil / Eraser / Fill / Line / Rect / Marquee |
| `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` | Undo / redo |
| `C` / `O` / `P` / `W` / `S` | Wipe toggle / Original / Processed / Wipe / Split view |
| `F11` | Focus the canvas |
| `Ctrl+0` / `Ctrl+1` | Fit to window / Actual size (100%) |
| `Ctrl++` / `Ctrl+-` | Zoom in (up to 64×) / Zoom out |
| `Ctrl+V` / `Ctrl+Shift+C` | Paste image / copy preview |
| `I` / `H` / `R` / `Ctrl+Shift+R` | Eyedropper / Histogram / Mutate / Reset all |

---

## Project layout

```
cyberpunk/
├── Cargo.toml
├── rust-toolchain.toml
└── crates/
    ├── cyberpunk-engine/   # pure Rust image & pixel-art engine (no UI, no I/O)
    ├── cyberpunk-studio/   # GPUI desktop app, sprite editor, storage, export, tests
    └── cyberpunk-cli/      # headless batch processor, sprite sheets, GIF loop generator
```
