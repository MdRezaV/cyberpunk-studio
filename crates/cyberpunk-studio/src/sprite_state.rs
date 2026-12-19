//! Interactive pixel-art editor state: sprite document, undo/redo, drawing tools,
//! symmetry, grid/tile overlays, palette management, and animation playback.

use cyberpunk_engine::palette::Palette;
use cyberpunk_engine::sprite::{AnimationTag, LayerBlendMode, SpriteDocument, TagDirection};
use cyberpunk_engine::tools::{
    bresenham_line, symmetry_points, draw_brush, draw_dither_brush, draw_ellipse, draw_line, draw_rect,
    draw_shade_brush, flip_cel, flood_fill, lasso_selection, move_pixels, Symmetry, Tool,
};
use cyberpunk_engine::Selection;
use image::RgbaImage;

const MAX_SPRITE_HISTORY: usize = 40;

#[derive(Clone, Debug)]
pub struct SpriteEditorState {
    pub active: bool,
    pub doc: Option<SpriteDocument>,
    saved: Option<SpriteDocument>,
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
    last_stamp: Vec<(u32,u32,image::Rgba<u8>)>,
    pub active_stroke: Vec<(i32, i32)>,
    pub stroke_snapshot: Option<SpriteDocument>,
}

impl Default for SpriteEditorState {
    fn default() -> Self {
        Self {
            active: false,
            doc: None,
            saved:None,
            past: Vec::new(),
            future: Vec::new(),
            tool: Tool::Pencil,
            fg_color: [0x73, 0xef, 0xf7, 255],
            bg_color: [0x1a, 0x1c, 0x2c, 255],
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
            last_stamp: Vec::new(),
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
        self.set_doc(SpriteDocument::new_blank(width, height, "sprite"));
        self.show_timeline = true;
        self.playing = false;
        if self.grid_size == 0 && width.max(height) <= 128 {
            self.grid_size = 1;
        }
    }

    pub fn from_rgba(&mut self, rgba: RgbaImage, name: &str) {
        self.set_doc(SpriteDocument::from_rgba(rgba, name));
    }

    pub fn set_doc(&mut self, doc: SpriteDocument) {
        self.cancel_stroke();
        if doc.width != doc.height { self.symmetry.radial_4=false; }
        self.saved = Some(doc.clone());
        self.doc = Some(doc);
        self.past.clear();
        self.future.clear();
        self.active = true;
        self.playing = false;
    }

    pub fn mark_saved(&mut self) { self.saved=self.doc.clone(); }

    /// Compare content identities, not pixel buffers. Frame/layer navigation
    /// and moving a selection do not on their own modify the saved file.
    pub fn is_dirty(&self) -> bool {
        let (Some(doc),Some(saved))=(&self.doc,&self.saved) else {return false};
        doc.frames!=saved.frames || doc.tags!=saved.tags || doc.palette!=saved.palette ||
        doc.layers.len()!=saved.layers.len() || doc.layers.iter().zip(&saved.layers).any(|(a,b)| {
            a.id!=b.id || a.name!=b.name || a.locked!=b.locked || a.visible!=b.visible ||
            a.opacity!=b.opacity || a.blend_mode!=b.blend_mode ||
            a.cels.iter().zip(&b.cels).any(|(a,b)|match (a,b){
                (None,None)=>false,
                (Some(a),Some(b))=>!std::sync::Arc::ptr_eq(a,b),
                _=>true,
            })
        })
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

    pub fn can_paint(&self) -> bool {
        self.doc.as_ref().and_then(|d| d.layers.get(d.active_layer))
            .is_some_and(|l| !l.locked && l.visible)
    }

    pub fn begin_stroke(&mut self, x: i32, y: i32, right_button: bool) {
        if self.stroke_snapshot.is_some() { return; }
        let Some(doc) = self.doc.as_ref() else { return };
        if self.tool == Tool::Eyedropper {
            let p = cyberpunk_engine::sprite::sample_frame_at(doc, doc.active_frame, &[x as u32], &[y as u32]).get_pixel(0, 0).0;
            if p[3] > 0 {
                if right_button { self.bg_color = p; } else { self.fg_color = p; }
            }
            return;
        }
        if !self.can_paint() && !matches!(self.tool, Tool::Marquee | Tool::Lasso) { return; }
        self.stroke_snapshot = Some(doc.clone());
        self.active_stroke.clear();
        self.last_stamp.clear();
        self.continue_stroke(x, y, right_button);
    }

    /// Only the last one-pixel stamp can become a redundant corner.
    /// Restore its exact previous pixels (including mirrored and revisited
    /// points), then stamp the next point. No path replay or cel copy.
    fn perfect_point(
        path: &mut Vec<(i32, i32)>,
        last_stamp: &mut Vec<(u32, u32, image::Rgba<u8>)>,
        cel: &mut RgbaImage,
        point: (i32, i32),
        color: [u8; 4],
        symmetry: Symmetry,
        sel: Option<&Selection>,
    ) {
        if path.len() >= 2 {
            let a = path[path.len() - 2];
            let b = path[path.len() - 1];
            if (a.0 == b.0 || a.1 == b.1)
                && (b.0 == point.0 || b.1 == point.1)
                && a.0 != point.0 && a.1 != point.1
            {
                path.pop();
                for &(x, y, old) in last_stamp.iter() { cel.put_pixel(x, y, old); }
            }
        }
        path.push(point);
        last_stamp.clear();
        for (x, y) in symmetry_points(point.0, point.1, cel.width(), cel.height(), symmetry) {
            let (x, y) = (x as u32, y as u32);
            if sel.is_some_and(|s| !s.contains(x, y)) { continue; }
            if let Some(p) = cel.get_pixel_mut_checked(x, y) {
                last_stamp.push((x, y, *p));
                p.0 = color;
            }
        }
    }

    /// Interpolate every freehand tool, even when the OS coalesces pointer events.
    pub fn continue_stroke(&mut self, x: i32, y: i32, right: bool) {
        let (Some(doc), Some(base)) = (self.doc.as_mut(), self.stroke_snapshot.as_ref()) else { return };
        let prev = self.active_stroke.last().copied();
        if prev == Some((x, y)) { return; }
        let color = if right { self.bg_color } else { self.fg_color };
        let sel = base.selection.as_ref();
        let size = self.brush_size;
        let sym = self.symmetry;
        match self.tool {
            Tool::Pencil | Tool::Eraser | Tool::DitherBrush | Tool::ShadeBrush => {
                let Some(cel) = doc.active_cel_mut() else { return };
                let (x0, y0) = prev.unwrap_or((x, y));
                let perfect = self.pixel_perfect && size == 1 && self.tool == Tool::Pencil && !right;
                for (x, y) in bresenham_line(x0, y0, x, y).into_iter().skip(usize::from(prev.is_some())) {
                    if perfect {
                        Self::perfect_point(&mut self.active_stroke, &mut self.last_stamp, cel, (x, y), color, sym, sel);
                        continue;
                    }
                    match self.tool {
                        Tool::Pencil | Tool::Eraser => {
                            let ink = if right || self.tool == Tool::Eraser { [0; 4] } else { color };
                            draw_brush(cel, x, y, ink, size, sym, sel);
                        }
                        Tool::DitherBrush => draw_dither_brush(cel, x, y, color, if right { self.fg_color } else { self.bg_color }, size, sym, sel),
                        Tool::ShadeBrush => draw_shade_brush(cel, x, y, size, self.shade_darken ^ right, 18, sym, sel),
                        _ => unreachable!(),
                    }
                }
                if !perfect { self.active_stroke.push((x,y)); }
            }
            Tool::Fill => {
                if prev.is_none() {
                    self.active_stroke.push((x,y));
                    if let Some(cel) = doc.active_cel_mut() {
                        flood_fill(cel, x as u32, y as u32, color, self.contiguous, sel);
                    }
                }
            }
            Tool::Marquee | Tool::Lasso => self.active_stroke.push((x, y)),
            Tool::Eyedropper => {}
            tool => {
                self.active_stroke.push((x,y));
                let (sx, sy) = self.active_stroke[0];
                let Some(cel) = doc.active_cel_mut() else { return };
                if prev.is_some() {
                    if let Some(original) = base.active_cel() {
                        cel.as_mut().copy_from_slice(original.as_raw());
                    } else {
                        cel.as_mut().fill(0);
                    }
                }
                match tool {
                    Tool::Line => draw_line(cel, sx, sy, x, y, color, size, sym, sel),
                    Tool::Rect | Tool::FilledRect => draw_rect(cel, sx, sy, x, y, color, tool == Tool::FilledRect, size, sym, sel),
                    Tool::Ellipse | Tool::FilledEllipse => draw_ellipse(cel, sx, sy, x, y, color, tool == Tool::FilledEllipse, sym, sel),
                    Tool::Move => {
                        move_pixels(cel, x - sx, y - sy, sel);
                        doc.selection = sel.and_then(|s| shifted(s, x - sx, y - sy, doc.width, doc.height));
                    }
                    _ => unreachable!(),
                }
            }
        }
    }

    pub fn cancel_stroke(&mut self) {
        if let Some(doc) = self.stroke_snapshot.take() {
            self.doc = Some(doc);
        }
        self.active_stroke.clear();
        self.last_stamp.clear();
    }

    pub fn end_stroke(&mut self) {
        if let (Some(doc), Some(snapshot)) = (self.doc.as_mut(), self.stroke_snapshot.take()) {
            match self.tool {
                Tool::Marquee if !self.active_stroke.is_empty() => {
                    let s = self.active_stroke[0];
                    let e = *self.active_stroke.last().unwrap();
                    let x0 = s.0.min(e.0).clamp(0, doc.width as i32 - 1) as u32;
                    let y0 = s.1.min(e.1).clamp(0, doc.height as i32 - 1) as u32;
                    let x1 = s.0.max(e.0).clamp(0, doc.width as i32 - 1) as u32;
                    let y1 = s.1.max(e.1).clamp(0, doc.height as i32 - 1) as u32;
                    doc.selection = Some(Selection::rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1));
                }
                Tool::Lasso => doc.selection = lasso_selection(&self.active_stroke, doc.width, doc.height),
                _ => {
                    if doc.active_cel() != snapshot.active_cel() {
                        self.past.push(snapshot);
                        if self.past.len() > MAX_SPRITE_HISTORY { self.past.remove(0); }
                        self.future.clear();
                    } else if let Some(layer)=doc.layers.get_mut(doc.active_layer) {
                        // Preserve the snapshot identity after a no-op stroke.
                        layer.cels[doc.active_frame]=snapshot.layers[doc.active_layer].cels[doc.active_frame].clone();
                    }
                }
            }
        }
        self.active_stroke.clear();
        self.last_stamp.clear();
    }

    pub fn clear_pixels(&mut self) {
        if !self.can_paint() { return; }
        self.push_undo();
        let doc = self.doc.as_mut().unwrap();
        let sel = doc.selection.take();
        if let Some(cel) = doc.active_cel_mut() {
            if let Some(s) = &sel {
                for y in s.y..(s.y + s.h).min(cel.height()) {
                    for x in s.x..(s.x + s.w).min(cel.width()) {
                        if s.contains(x, y) { cel.put_pixel(x, y, image::Rgba([0;4])); }
                    }
                }
            } else {
                cel.as_mut().fill(0);
            }
        }
        doc.selection = sel;
    }

    pub fn flip_active_cel(&mut self, horizontal: bool) {
        if !self.can_paint() {return;}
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

fn shifted(s: &Selection, dx: i32, dy: i32, width: u32, height: u32) -> Option<Selection> {
    let left = s.x as i32 + dx;
    let top = s.y as i32 + dy;
    let right = (left + s.w as i32).min(width as i32);
    let bottom = (top + s.h as i32).min(height as i32);
    if right <= left.max(0) || bottom <= top.max(0) { return None; }
    let mut out = Selection::rect(left.max(0) as u32, top.max(0) as u32, (right - left.max(0)) as u32, (bottom - top.max(0)) as u32);
    if s.mask.is_some() {
        let mut mask = Vec::with_capacity((out.w*out.h) as usize);
        for y in out.y..out.y+out.h {
            for x in out.x..out.x+out.w {
                mask.push(s.contains((x as i32-dx) as u32,(y as i32-dy) as u32));
            }
        }
        out.mask = Some(mask);
    }
    Some(out)
}
