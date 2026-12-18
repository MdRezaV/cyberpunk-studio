//! Interactive pixel-art editor state: sprite document, undo/redo, drawing tools,
//! symmetry, grid/tile overlays, palette management, and animation playback.

use cyberpunk_engine::palette::Palette;
use cyberpunk_engine::sprite::{AnimationTag, LayerBlendMode, SpriteDocument, TagDirection};
use cyberpunk_engine::tools::{
    clean_pixel_perfect, draw_brush, draw_dither_brush, draw_ellipse, draw_line, draw_rect,
    draw_shade_brush, flip_cel, flood_fill, lasso_selection, move_pixels, Symmetry, Tool,
};
use cyberpunk_engine::Selection;
use image::RgbaImage;

const MAX_SPRITE_HISTORY: usize = 40;

#[derive(Clone, Debug)]
pub struct SpriteEditorState {
    pub active: bool,
    pub doc: Option<SpriteDocument>,
    pub past: Vec<SpriteDocument>,
    pub future: Vec<SpriteDocument>,

    pub tool: Tool,
    pub fg_color: [u8; 4],
    pub bg_color: [u8; 4],
    pub brush_size: u32,
    pub pixel_perfect: bool,
    pub contiguous: bool,
    pub symmetry: Symmetry,
    pub shade_darken: bool,

    pub grid_size: u32, // 0 = off, 1, 8, 16, 32
    pub tiled_preview: bool,
    pub checkerboard: bool,
    pub onion_skin: bool,
    pub apply_fx_to_sprite: bool,

    pub playing: bool,
    pub show_timeline: bool,
    pub hover_pixel: Option<(i32, i32)>,
    pub active_stroke: Vec<(i32, i32)>,
    pub stroke_snapshot: Option<SpriteDocument>,
}

impl Default for SpriteEditorState {
    fn default() -> Self {
        Self {
            active: false,
            doc: None,
            past: Vec::new(),
            future: Vec::new(),
            tool: Tool::Pencil,
            fg_color: [0xE5, 0xA5, 0x80, 255],
            bg_color: [0x10, 0x0C, 0x0D, 255],
            brush_size: 1,
            pixel_perfect: true,
            contiguous: true,
            symmetry: Symmetry::default(),
            shade_darken: false,
            grid_size: 0,
            tiled_preview: false,
            checkerboard: true,
            onion_skin: false,
            apply_fx_to_sprite: false,
            playing: false,
            show_timeline: true,
            hover_pixel: None,
            active_stroke: Vec::new(),
            stroke_snapshot: None,
        }
    }
}

impl SpriteEditorState {
    pub fn push_undo(&mut self) {
        if let Some(doc) = &self.doc {
            self.past.push(doc.clone());
            if self.past.len() > MAX_SPRITE_HISTORY {
                self.past.remove(0);
            }
            self.future.clear();
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.past.pop() else {
            return false;
        };
        if let Some(cur) = self.doc.replace(prev) {
            self.future.push(cur);
        }
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.future.pop() else {
            return false;
        };
        if let Some(cur) = self.doc.replace(next) {
            self.past.push(cur);
        }
        true
    }

    pub fn new_blank(&mut self, width: u32, height: u32) {
        self.doc = Some(SpriteDocument::new_blank(width, height, "sprite"));
        self.past.clear();
        self.future.clear();
        self.active = true;
        self.show_timeline = true;
        self.playing = false;
        if self.grid_size == 0 && width.max(height) <= 128 {
            self.grid_size = 1;
        }
    }

    pub fn from_rgba(&mut self, rgba: RgbaImage, name: &str) {
        self.doc = Some(SpriteDocument::from_rgba(rgba, name));
        self.past.clear();
        self.future.clear();
        self.active = true;
        self.playing = false;
    }

    pub fn set_doc(&mut self, doc: SpriteDocument) {
        self.doc = Some(doc);
        self.past.clear();
        self.future.clear();
        self.active = true;
        self.playing = false;
    }

    pub fn render_current_rgba(&self) -> Option<RgbaImage> {
        let doc = self.doc.as_ref()?;
        let frame = doc.active_frame.min(doc.frames.len().saturating_sub(1));
        if self.onion_skin && !self.playing && doc.frames.len() > 1 {
            Some(doc.composite_with_onion_skin(frame, 1, 1, 0.35))
        } else {
            Some(doc.composite_frame(frame))
        }
    }

    /// Begin a pointer stroke at sprite pixel `(x, y)`.
    pub fn begin_stroke(&mut self, x: i32, y: i32, right_button: bool) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        let color = if right_button {
            if matches!(self.tool, Tool::Pencil | Tool::DitherBrush) {
                [0, 0, 0, 0]
            } else {
                self.bg_color
            }
        } else {
            self.fg_color
        };

        if self.tool == Tool::Eyedropper {
            let comp = doc.composite_frame(doc.active_frame);
            if x >= 0 && y >= 0 && x < comp.width() as i32 && y < comp.height() as i32 {
                let p = comp.get_pixel(x as u32, y as u32).0;
                if p[3] > 0 {
                    if right_button {
                        self.bg_color = p;
                    } else {
                        self.fg_color = p;
                    }
                }
            }
            return;
        }

        self.stroke_snapshot = Some(doc.clone());
        self.active_stroke.clear();
        self.active_stroke.push((x, y));

        let sel = doc.selection.clone();
        match self.tool {
            Tool::Pencil if !right_button => {
                if let Some(cel) = doc.active_cel_mut() {
                    draw_brush(cel, x, y, color, self.brush_size, self.symmetry, sel.as_ref());
                }
            }
            Tool::Pencil | Tool::Eraser => {
                if let Some(cel) = doc.active_cel_mut() {
                    draw_brush(cel, x, y, [0, 0, 0, 0], self.brush_size, self.symmetry, sel.as_ref());
                }
            }
            Tool::DitherBrush => {
                if let Some(cel) = doc.active_cel_mut() {
                    draw_dither_brush(
                        cel,
                        x,
                        y,
                        self.fg_color,
                        self.bg_color,
                        self.brush_size,
                        self.symmetry,
                        sel.as_ref(),
                    );
                }
            }
            Tool::ShadeBrush => {
                if let Some(cel) = doc.active_cel_mut() {
                    draw_shade_brush(
                        cel,
                        x,
                        y,
                        self.brush_size,
                        self.shade_darken || right_button,
                        18,
                        self.symmetry,
                        sel.as_ref(),
                    );
                }
            }
            Tool::Fill => {
                if x >= 0 && y >= 0 {
                    if let Some(cel) = doc.active_cel_mut() {
                        flood_fill(cel, x as u32, y as u32, color, self.contiguous, sel.as_ref());
                    }
                }
            }
            _ => {}
        }
    }

    /// Continue a pointer stroke to sprite pixel `(x, y)`.
    pub fn continue_stroke(&mut self, x: i32, y: i32, right_button: bool) {
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        if self.active_stroke.is_empty() {
            return;
        }
        let prev = *self.active_stroke.last().unwrap();
        if prev == (x, y) {
            return;
        }
        self.active_stroke.push((x, y));

        let color = if right_button || self.tool == Tool::Eraser {
            [0, 0, 0, 0]
        } else {
            self.fg_color
        };
        let sel = doc.selection.clone();

        match self.tool {
            Tool::Pencil | Tool::Eraser => {
                if self.pixel_perfect && self.brush_size == 1 && !right_button && self.tool == Tool::Pencil {
                    if let Some(base) = &self.stroke_snapshot {
                        *doc = base.clone();
                    }
                    let cleaned = clean_pixel_perfect(&self.active_stroke);
                    if let Some(cel) = doc.active_cel_mut() {
                        for &(px, py) in &cleaned {
                            draw_brush(cel, px, py, color, 1, self.symmetry, sel.as_ref());
                        }
                    }
                } else if let Some(cel) = doc.active_cel_mut() {
                    draw_line(
                        cel,
                        prev.0,
                        prev.1,
                        x,
                        y,
                        color,
                        self.brush_size,
                        self.symmetry,
                        sel.as_ref(),
                    );
                }
            }
            Tool::DitherBrush => {
                if let Some(cel) = doc.active_cel_mut() {
                    draw_dither_brush(
                        cel,
                        x,
                        y,
                        self.fg_color,
                        self.bg_color,
                        self.brush_size,
                        self.symmetry,
                        sel.as_ref(),
                    );
                }
            }
            Tool::ShadeBrush => {
                if let Some(cel) = doc.active_cel_mut() {
                    draw_shade_brush(
                        cel,
                        x,
                        y,
                        self.brush_size,
                        self.shade_darken || right_button,
                        18,
                        self.symmetry,
                        sel.as_ref(),
                    );
                }
            }
            Tool::Line | Tool::Rect | Tool::FilledRect | Tool::Ellipse | Tool::FilledEllipse => {
                let start = self.active_stroke[0];
                if let Some(base) = &self.stroke_snapshot {
                    *doc = base.clone();
                }
                if let Some(cel) = doc.active_cel_mut() {
                    match self.tool {
                        Tool::Line => {
                            draw_line(cel, start.0, start.1, x, y, color, self.brush_size, self.symmetry, sel.as_ref());
                        }
                        Tool::Rect => {
                            draw_rect(cel, start.0, start.1, x, y, color, false, self.brush_size, self.symmetry, sel.as_ref());
                        }
                        Tool::FilledRect => {
                            draw_rect(cel, start.0, start.1, x, y, color, true, self.brush_size, self.symmetry, sel.as_ref());
                        }
                        Tool::Ellipse => {
                            draw_ellipse(cel, start.0, start.1, x, y, color, false, self.symmetry, sel.as_ref());
                        }
                        Tool::FilledEllipse => {
                            draw_ellipse(cel, start.0, start.1, x, y, color, true, self.symmetry, sel.as_ref());
                        }
                        _ => {}
                    }
                }
            }
            Tool::Move => {
                let start = self.active_stroke[0];
                if let Some(base) = &self.stroke_snapshot {
                    *doc = base.clone();
                }
                if let Some(cel) = doc.active_cel_mut() {
                    move_pixels(cel, x - start.0, y - start.1, sel.as_ref());
                }
            }
            _ => {}
        }
    }

    /// Finish a stroke and commit the snapshot to the undo stack.
    pub fn end_stroke(&mut self) {
        if let (Some(doc), Some(snapshot)) = (self.doc.as_mut(), self.stroke_snapshot.take()) {
            match self.tool {
                Tool::Marquee if self.active_stroke.len() >= 1 => {
                    let s = self.active_stroke[0];
                    let e = *self.active_stroke.last().unwrap();
                    let x0 = s.0.min(e.0).clamp(0, doc.width as i32 - 1) as u32;
                    let y0 = s.1.min(e.1).clamp(0, doc.height as i32 - 1) as u32;
                    let x1 = s.0.max(e.0).clamp(0, doc.width as i32 - 1) as u32;
                    let y1 = s.1.max(e.1).clamp(0, doc.height as i32 - 1) as u32;
                    doc.selection = Some(Selection::rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1));
                }
                Tool::Lasso if self.active_stroke.len() >= 3 => {
                    doc.selection = lasso_selection(&self.active_stroke, doc.width, doc.height);
                }
                Tool::Eyedropper => {}
                _ => {
                    self.past.push(snapshot);
                    if self.past.len() > MAX_SPRITE_HISTORY {
                        self.past.remove(0);
                    }
                    self.future.clear();
                }
            }
        }
        self.active_stroke.clear();
    }

    pub fn flip_active_cel(&mut self, horizontal: bool) {
        self.push_undo();
        if let Some(doc) = self.doc.as_mut() {
            if let Some(cel) = doc.active_cel_mut() {
                flip_cel(cel, horizontal);
            }
        }
    }

    pub fn apply_palette_preset(&mut self, id: &str) {
        if let (Some(doc), Some(pal)) = (self.doc.as_mut(), Palette::builtin(id)) {
            doc.palette = pal;
        }
    }

    pub fn add_tag_for_active(&mut self, name: String) {
        if let Some(doc) = self.doc.as_mut() {
            doc.tags.push(AnimationTag {
                name,
                from_frame: doc.active_frame,
                to_frame: doc.frames.len().saturating_sub(1),
                direction: TagDirection::Forward,
            });
        }
    }

    pub fn cycle_layer_blend(&mut self, idx: usize) {
        if let Some(doc) = self.doc.as_mut() {
            if let Some(layer) = doc.layers.get_mut(idx) {
                let all = LayerBlendMode::all();
                let pos = all.iter().position(|m| *m == layer.blend_mode).unwrap_or(0);
                layer.blend_mode = all[(pos + 1) % all.len()];
            }
        }
    }

    pub fn step_frame(&mut self) {
        if let Some(doc) = self.doc.as_mut() {
            if doc.frames.len() > 1 {
                doc.active_frame = (doc.active_frame + 1) % doc.frames.len();
            }
        }
    }
}
