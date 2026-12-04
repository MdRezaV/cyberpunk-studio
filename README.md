# Cyberpunk Studio

A retro-futuristic image workstation. Desktop app built with **Tauri v2**,
**Rust** and **React + shadcn/ui**.

Fifteen effects, live preview, presets, before/after comparison and full
resolution export — all rendered by a pure-Rust image engine.

---

## Requirements

| Tool | Version |
|---|---|
| Rust | 1.77+ (stable) |
| Node.js | 20+ |
| pnpm | 9+ |
| System | WebKitGTK 4.1 and the usual Tauri v2 Linux dependencies |

On Debian/Ubuntu the Tauri runtime needs:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

---

## Quick start

```bash
pnpm install          # root: Tauri CLI
pnpm --dir frontend install
pnpm dev              # launches the desktop app (Vite + cargo)
```

`pnpm dev` starts the Vite dev server on <http://localhost:1430>, compiles the
Rust workspace and opens the window.

```bash
pnpm build            # production bundle (tauri build)
pnpm test             # engine tests (cargo) + frontend tests (vitest)
pnpm engine:test      # cargo test -p cyberpunk-engine
pnpm frontend:test    # vitest
```

---

## Features

**Workspace**

* Drag & drop an image onto the window, or use **Open** (`Ctrl+O`).
* Live preview: the pipeline re-runs from the *immutable original* whenever a
  parameter changes (120 ms debounce, stale results are dropped).
* Comparison modes: before/after **wipe** (draggable divider), **split**,
  **processed**, **original**.
* Zoom / pan / fit, actual size, focus mode (`F11` hides the side panels).
* Undo / redo with 600 ms coalescing of quick edits.

**The session**

The studio remembers what it was doing, so the next launch finds it as it was
left:

| What | Where |
|---|---|
| The open picture | `session.json` |
| The value of every parameter and which effect groups are on | `session.json` |
| The comparison mode, the zoom, the divider and the focus mode | `session.json` |
| The preview quality, the export quality, EXIF, the last export folder, the recent files | `settings.json` |
| The size of the window | `window.json` |

The session is written whenever something changes (debounced by 250 ms) and read
back at startup. A picture that has been moved or deleted in the meantime is
simply skipped: the studio starts without it instead of failing.

**Effect stack**

All 15 groups are generated from the engine's parameter schema — the UI holds
no duplicated control definitions. Each group has an on/off switch and a
per-group reset; every parameter has a numeric entry, a slider or a select, and
rarely-used knobs live in an *Advanced* section.

| Group | Effect |
|---|---|
| Color & Saturation | saturation |
| Posterize | bit-depth reduction |
| Pixelation | block size |
| Color Quantization | palette size, dithering, quantizer algorithm |
| Chromatic Aberration | RGB channel split |
| Glitch Distortion | block shifting |
| Noise & Grain | gaussian noise |
| Neon Edge Glow | edge detection + glow |
| CRT Scanlines | scanline overlay |
| Vignette | radial darkening |
| VHS Tracking | tape distortion |
| Halftone | dot screen |
| Bloom Glow | threshold bloom |
| Pixel Sorting | column/row sorting |
| Gradient Map | luminance to gradient |

**Library**

* Eight built-in looks with live-rendered thumbnails: `nord`, `dracula`,
  `cyberpunk`, `clean_sharp`, `landscape_vivid`, `retro_wave`, `matrix_code`,
  `glitch_core`.
* Custom presets: save, rename, delete. Stored as one JSON file per preset in
  the Tauri config directory (`~/.config/studio.cyberpunk.app/presets` on Linux).
* Recent files list.

**Export**

PNG, JPEG and WebP at the full resolution of the source image, rendered from the
current parameter state (never from a stale preview). JPEG/WebP expose a
quality setting, EXIF can be preserved, and overwriting an existing file asks
first. Export runs off the UI thread.

---

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+O` | Open image |
| `Ctrl+E` | Export |
| `Ctrl+S` | Save the current configuration as a custom preset |
| `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` | Undo / redo |
| `C` | Toggle the before/after wipe |
| `O` / `P` / `W` | Original / processed / wipe view |
| `F11` | Focus the canvas |
| `Ctrl+0` | Fit to window |
| `Ctrl+1` | Actual size (100 %) |
| `Ctrl++` / `Ctrl+-` | Zoom in / out |
| `Ctrl+Shift+R` | Reset every effect |

---

## Project layout

```
cyberpunk/
├── crates/cyberpunk-engine/   # pure Rust image engine (no UI, no I/O)
│   ├── src/params.rs          # ParamSpec / EffectGroup / StudioState (schema)
│   ├── src/pipeline.rs        # fixed effect order, state -> params
│   ├── src/effects/           # color, geometry, glow, halftone, noise, pixel_sort
│   ├── src/quantize.rs        # 4 palette algorithms + dithering
│   ├── src/presets.rs         # the 8 built-in looks
│   └── tests/engine.rs        # behavioural test suite
├── src-tauri/                 # Tauri app: IPC commands, storage, export
│   ├── src/commands.rs        # async command surface
│   ├── src/session.rs         # loaded image + Arc-shared pixels
│   ├── src/storage.rs         # presets, settings, recent files
│   └── src/export.rs          # PNG / JPEG / WebP encoders + EXIF
├── frontend/                  # Vite + React + Tailwind v4 + shadcn/ui
│   ├── src/components/app/    # canvas, effect panel, library, toolbar, dialogs
│   ├── src/state/store.ts     # zustand store, undo/redo
│   ├── src/hooks/             # preview debounce, keyboard shortcuts
│   └── src/lib/               # IPC wrappers, types, utils
├── scripts/icons.mjs          # regenerates the app icons from the master
├── Cargo.toml                 # workspace root
└── package.json               # task runner for the whole repo
```

### The icon

The app icon is the product in one shape: a picture split by the wipe
divider, the graded half on the right and a single cyan line between
them. `src-tauri/icons/master.svg` is the artwork, everything else in
`src-tauri/icons/` is generated from it:

```bash
pnpm icons
```

The same shape is the mark next to the wordmark in the toolbar
(`frontend/src/components/app/mark.tsx`).

### Typography

The interface uses the font of the operating system (`system-ui`), so the app
looks native everywhere and ships no web font. The numeric fields use the
system monospace font so the values stay aligned.

### The schema contract

The engine owns the parameter schema. `get_schema` ships it to the frontend,
which renders every control from it. Adding a parameter to the engine
automatically adds the control to the UI — no frontend change needed.

Disabled groups contribute their schema `neutral` value, so switching a group
off is the same as setting it to its neutral state. The quantisation stage is
skipped entirely when its group is off.

### Determinism

`glitch`, `noise` and `vhs_tracking` use a seeded RNG (`rand_chacha`) whose seed
is derived from the parameter state. The preview and the export therefore agree
exactly for the same settings.

---

## Tests

```bash
pnpm test
```

* `crates/cyberpunk-engine/tests/engine.rs` — 35 behavioural tests covering the
  pipeline order, every effect, quantisation, presets and the schema.
* `src-tauri/tests/desktop.rs` — 24 tests covering the export encoders (format
  detection, quality, EXIF embedding, atomic writes), the storage layer
  (settings, the session, the window size, recent files, preset CRUD and name
  validation), the image session and the command bodies (open, preview,
  export).
* `src-tauri/src/commands.rs` — the IPC contract: the command names and the
  camelCase argument keys are compared with the ones the frontend sends.
* `frontend/src/state/store.test.ts` — store behaviour: undo/redo, edit
  coalescing, group resets, preset application.
* `frontend/src/lib/ipc.test.ts` — the IPC contract from the frontend side.
* `frontend/src/lib/session.test.ts` — the session: the saved values are put
  back into the schema, unknown keys are dropped and a broken view is refused.
* `frontend/src/components/app/canvas.test.tsx` — the canvas: the comparison
  divider follows the pointer and the wheel zooms around it.

---

## License

MIT — see [LICENSE](LICENSE).
