//! Sprite document model: multi-layer raster stack, blend modes, frame-based
//! animation timeline, onion skinning, animation tags, and sprite sheet / JSON
//! atlas export.

use crate::effects::pixel_art::scale_nearest_rgba;
use crate::palette::Palette;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Per-layer blend mode used during sprite compositing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerBlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Difference,
    Add,
    Darken,
    Lighten,
}

impl LayerBlendMode {
    pub fn all() -> &'static [Self] {
        &[
            Self::Normal,
            Self::Multiply,
            Self::Screen,
            Self::Overlay,
            Self::Difference,
            Self::Add,
            Self::Darken,
            Self::Lighten,
        ]
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Screen => "screen",
            Self::Overlay => "overlay",
            Self::Difference => "difference",
            Self::Add => "add",
            Self::Darken => "darken",
            Self::Lighten => "lighten",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Multiply => "Multiply",
            Self::Screen => "Screen",
            Self::Overlay => "Overlay",
            Self::Difference => "Diff",
            Self::Add => "Add",
            Self::Darken => "Darken",
            Self::Lighten => "Lighten",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "multiply" => Self::Multiply,
            "screen" => Self::Screen,
            "overlay" => Self::Overlay,
            "difference" | "diff" => Self::Difference,
            "add" | "linear_dodge" => Self::Add,
            "darken" => Self::Darken,
            "lighten" => Self::Lighten,
            _ => Self::Normal,
        }
    }
}

/// A single raster layer holding optional cel images per frame.
#[derive(Clone, Debug)]
pub struct Layer {
    pub id: u64,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub opacity: f32,
    pub blend_mode: LayerBlendMode,
    /// Snapshots, duplicated layers and linked frames share pixels until edited.
    pub cels: Vec<Option<Arc<RgbaImage>>>,
}

impl Layer {
    pub fn new(id: u64, name: impl Into<String>, num_frames: usize) -> Self {
        Self {
            id,
            name: name.into(),
            visible: true,
            locked: false,
            opacity: 1.0,
            blend_mode: LayerBlendMode::Normal,
            cels: vec![None; num_frames.max(1)],
        }
    }

    pub fn ensure_cel(&mut self, frame: usize, width: u32, height: u32) -> &mut RgbaImage {
        if frame >= self.cels.len() {
            self.cels.resize(frame + 1, None);
        }
        Arc::make_mut(self.cels[frame].get_or_insert_with(|| Arc::new(RgbaImage::new(width, height))))
    }
}

/// Timeline metadata for a single frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameData {
    pub duration_ms: u32,
}

impl Default for FrameData {
    fn default() -> Self {
        Self { duration_ms: 100 }
    }
}

/// Playback direction for an animation tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TagDirection {
    #[default]
    Forward,
    Reverse,
    PingPong,
}

impl TagDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Reverse => "reverse",
            Self::PingPong => "pingpong",
        }
    }

    pub fn parse(v: &str) -> Self {
        match v.trim().to_ascii_lowercase().as_str() {
            "reverse" => Self::Reverse,
            "pingpong" | "ping_pong" => Self::PingPong,
            _ => Self::Forward,
        }
    }
}

/// Named frame range (e.g. `idle`, `walk`, `attack`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimationTag {
    pub name: String,
    pub from_frame: usize,
    pub to_frame: usize,
    pub direction: TagDirection,
}

/// Active rectangular or freeform pixel selection.
#[derive(Clone, Debug)]
pub struct Selection {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// Optional row-major mask of length `w * h`. `None` means full rectangle.
    pub mask: Option<Vec<bool>>,
}

impl Selection {
    pub fn rect(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            mask: None,
        }
    }

    pub fn contains(&self, px: u32, py: u32) -> bool {
        if px < self.x || py < self.y || px >= self.x + self.w || py >= self.y + self.h {
            return false;
        }
        match &self.mask {
            None => true,
            Some(m) => {
                let lx = (px - self.x) as usize;
                let ly = (py - self.y) as usize;
                m.get(ly * self.w as usize + lx).copied().unwrap_or(false)
            }
        }
    }
}

/// Full sprite document supporting layers, animation frames, tags, palettes, and selection.
#[derive(Clone, Debug)]
pub struct SpriteDocument {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub layers: Vec<Layer>,
    pub frames: Vec<FrameData>,
    pub tags: Vec<AnimationTag>,
    pub palette: Palette,
    pub indexed_mode: bool,
    pub active_layer: usize,
    pub active_frame: usize,
    pub selection: Option<Selection>,
    next_layer_id: u64,
}

impl SpriteDocument {
    pub fn new_blank(width: u32, height: u32, name: impl Into<String>) -> Self {
        let w = width.clamp(1, 2048);
        let h = height.clamp(1, 2048);
        let mut layer = Layer::new(1, "Layer 1", 1);
        layer.cels[0] = Some(Arc::new(RgbaImage::new(w, h)));
        Self {
            name: name.into(),
            width: w,
            height: h,
            layers: vec![layer],
            frames: vec![FrameData::default()],
            tags: Vec::new(),
            palette: Palette::default(),
            indexed_mode: false,
            active_layer: 0,
            active_frame: 0,
            selection: None,
            next_layer_id: 2,
        }
    }

    pub fn from_rgba(image: RgbaImage, name: impl Into<String>) -> Self {
        let (w, h) = image.dimensions();
        let mut layer = Layer::new(1, "Background", 1);
        layer.cels[0] = Some(Arc::new(image));
        Self {
            name: name.into(),
            width: w.max(1),
            height: h.max(1),
            layers: vec![layer],
            frames: vec![FrameData::default()],
            tags: Vec::new(),
            palette: Palette::default(),
            indexed_mode: false,
            active_layer: 0,
            active_frame: 0,
            selection: None,
            next_layer_id: 2,
        }
    }

    pub fn alloc_layer_id(&mut self) -> u64 {
        let id = self.next_layer_id;
        self.next_layer_id += 1;
        id
    }

    pub fn active_cel_mut(&mut self) -> Option<&mut RgbaImage> {
        let frame = self.active_frame;
        let w = self.width;
        let h = self.height;
        let layer = self.layers.get_mut(self.active_layer)?;
        if layer.locked {
            return None;
        }
        Some(layer.ensure_cel(frame, w, h))
    }

    pub fn active_cel(&self) -> Option<&RgbaImage> {
        self.layers
            .get(self.active_layer)?
            .cels
            .get(self.active_frame)?
            .as_deref()
    }

    pub fn add_layer(&mut self, name: Option<String>) -> usize {
        let id = self.alloc_layer_id();
        let label = name.unwrap_or_else(|| format!("Layer {}", self.layers.len() + 1));
        let layer = Layer::new(id, label, self.frames.len());
        let insert_at = (self.active_layer + 1).min(self.layers.len());
        self.layers.insert(insert_at, layer);
        self.active_layer = insert_at;
        insert_at
    }

    pub fn duplicate_layer(&mut self, idx: usize) -> Option<usize> {
        let src = self.layers.get(idx)?.clone();
        let id = self.alloc_layer_id();
        let mut copy = src;
        copy.id = id;
        copy.name = format!("{} Copy", copy.name);
        let at = idx + 1;
        self.layers.insert(at, copy);
        self.active_layer = at;
        Some(at)
    }

    pub fn delete_layer(&mut self, idx: usize) -> bool {
        if self.layers.len() <= 1 || idx >= self.layers.len() {
            return false;
        }
        self.layers.remove(idx);
        self.active_layer = if idx < self.active_layer { self.active_layer - 1 } else { self.active_layer.min(self.layers.len() - 1) };
        true
    }

    pub fn move_layer(&mut self, from: usize, to: usize) {
        if from >= self.layers.len() || to >= self.layers.len() || from == to {
            return;
        }
        let layer = self.layers.remove(from);
        self.layers.insert(to, layer);
        if self.active_layer == from {
            self.active_layer = to;
        } else if from < self.active_layer && self.active_layer <= to {
            self.active_layer -= 1;
        } else if to <= self.active_layer && self.active_layer < from {
            self.active_layer += 1;
        }
    }

    pub fn flatten_all(&mut self) {
        let mut layer = Layer::new(self.alloc_layer_id(), "Flattened", self.frames.len());
        for (frame, cel) in layer.cels.iter_mut().enumerate() {
            *cel = Some(Arc::new(self.composite_frame(frame)));
        }
        self.layers = vec![layer];
        self.active_layer = 0;
    }

    pub fn add_frame(&mut self, duplicate_current: bool) -> usize {
        let src_idx = self.active_frame;
        let duration_ms = self.frames.get(src_idx).map(|f| f.duration_ms).unwrap_or(100);
        let insert_at = (src_idx + 1).min(self.frames.len());
        self.frames.insert(insert_at, FrameData { duration_ms });
        for layer in &mut self.layers {
            let new_cel = if duplicate_current {
                layer.cels.get(src_idx).cloned().flatten()
            } else {
                None
            };
            if insert_at <= layer.cels.len() {
                layer.cels.insert(insert_at, new_cel);
            } else {
                layer.cels.resize(insert_at, None);
                layer.cels.push(new_cel);
            }
        }
        for tag in &mut self.tags {
            if tag.from_frame >= insert_at { tag.from_frame += 1; }
            if tag.to_frame >= insert_at { tag.to_frame += 1; }
        }
        self.active_frame = insert_at;
        insert_at
    }

    pub fn delete_frame(&mut self, idx: usize) -> bool {
        if self.frames.len() <= 1 || idx >= self.frames.len() {
            return false;
        }
        self.frames.remove(idx);
        for layer in &mut self.layers {
            if idx < layer.cels.len() {
                layer.cels.remove(idx);
            }
        }
        self.active_frame = self.active_frame.min(self.frames.len() - 1);
        for tag in &mut self.tags {
            if tag.from_frame > idx { tag.from_frame -= 1; }
            if tag.to_frame > idx { tag.to_frame -= 1; }
            let max_f = self.frames.len() - 1;
            tag.from_frame = tag.from_frame.min(max_f);
            tag.to_frame = tag.to_frame.min(max_f).max(tag.from_frame);
        }
        true
    }

    pub fn move_frame(&mut self, from: usize, to: usize) {
        if from >= self.frames.len() || to >= self.frames.len() || from == to {
            return;
        }
        let f = self.frames.remove(from);
        self.frames.insert(to, f);
        for layer in &mut self.layers {
            let cel = if from < layer.cels.len() {
                layer.cels.remove(from)
            } else {
                None
            };
            let at = to.min(layer.cels.len());
            layer.cels.insert(at, cel);
        }
        self.active_frame = to;
    }

    /// Replace a swatch in `self.palette` and, if `indexed_mode` is enabled,
    /// live-update every matching pixel across all layers and frames.
    pub fn edit_palette_swatch(&mut self, index: usize, new_color: [u8; 4]) {
        let Some(&old_color) = self.palette.colors.get(index) else {
            return;
        };
        self.palette.colors[index] = new_color;
        if self.indexed_mode && old_color != new_color {
            for layer in &mut self.layers {
                for cel in layer.cels.iter_mut().flatten() {
                    if !cel.pixels().any(|p|p.0==old_color) { continue; }
                    for p in Arc::make_mut(cel).pixels_mut() {
                        if p.0 == old_color {
                            p.0 = new_color;
                        }
                    }
                }
            }
        }
    }

    /// Composite all visible layers for `frame_idx`.
    pub fn composite_frame(&self, frame_idx: usize) -> RgbaImage {
        let mut out = RgbaImage::new(self.width, self.height);
        for layer in &self.layers {
            if !layer.visible || layer.opacity <= 0.0 {
                continue;
            }
            if let Some(Some(cel)) = layer.cels.get(frame_idx) {
                composite_layer_into(&mut out, cel, layer.blend_mode, layer.opacity);
            }
        }
        out
    }

    /// Composite `frame_idx` with tinted onion-skinning from adjacent frames underneath.
    pub fn composite_with_onion_skin(
        &self,
        frame_idx: usize,
        prev_count: usize,
        next_count: usize,
        opacity: f32,
    ) -> RgbaImage {
        let mut out = RgbaImage::new(self.width, self.height);
        let base_op = opacity.clamp(0.05, 0.8);

        for k in (1..=prev_count).rev() {
            if let Some(p_idx) = frame_idx.checked_sub(k) {
                let frame = self.composite_frame(p_idx);
                let falloff = base_op * (1.0 - (k - 1) as f32 / prev_count.max(1) as f32 * 0.5);
                tint_blend_into(&mut out, &frame, [230, 90, 90], falloff);
            }
        }
        for k in (1..=next_count).rev() {
            let n_idx = frame_idx + k;
            if n_idx < self.frames.len() {
                let frame = self.composite_frame(n_idx);
                let falloff = base_op * (1.0 - (k - 1) as f32 / next_count.max(1) as f32 * 0.5);
                tint_blend_into(&mut out, &frame, [80, 180, 235], falloff);
            }
        }
        let current = self.composite_frame(frame_idx);
        composite_layer_into(&mut out, &current, LayerBlendMode::Normal, 1.0);
        out
    }
}

fn tint_blend_into(dst: &mut RgbaImage, src: &RgbaImage, tint: [u8; 3], opacity: f32) {
    let w = dst.width().min(src.width());
    let h = dst.height().min(src.height());
    for y in 0..h {
        for x in 0..w {
            let s = src.get_pixel(x, y).0;
            let dst=dst.get_pixel_mut(x,y);
            dst.0=tint_pixel(dst.0,s,tint,opacity);
        }
    }
}

fn tint_pixel(d:[u8;4],s:[u8;4],tint:[u8;3],opacity:f32)->[u8;4] {
            if s[3] == 0 {
                return d;
            }
            let sa = (s[3] as f32 / 255.0) * opacity;
            let tr = s[0] as f32 * 0.35 + tint[0] as f32 * 0.65;
            let tg = s[1] as f32 * 0.35 + tint[1] as f32 * 0.65;
            let tb = s[2] as f32 * 0.35 + tint[2] as f32 * 0.65;

            let da = d[3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 1e-6 {
                return d;
            }
            let r = (tr * sa + d[0] as f32 * da * (1.0 - sa)) / out_a;
            let g = (tg * sa + d[1] as f32 * da * (1.0 - sa)) / out_a;
            let b = (tb * sa + d[2] as f32 * da * (1.0 - sa)) / out_a;

    [r.round() as u8,g.round() as u8,b.round() as u8,(out_a*255.).round() as u8]
}

/// Porter-Duff source-over composite with blend modes and layer opacity.
pub fn composite_layer_into(
    dst: &mut RgbaImage,
    src: &RgbaImage,
    mode: LayerBlendMode,
    opacity: f32,
) {
    let opacity = opacity.clamp(0.0, 1.0);
    let w = dst.width().min(src.width());
    let h = dst.height().min(src.height());
    for y in 0..h {
        for x in 0..w {
            let s = src.get_pixel(x, y).0;
            if s[3] != 0 {
                let d = dst.get_pixel_mut(x, y);
                d.0 = blend_pixel(d.0, s, mode, opacity);
            }
        }
    }
}

#[inline]
fn blend_pixel(d: [u8; 4], s: [u8; 4], mode: LayerBlendMode, opacity: f32) -> [u8; 4] {
    if s[3] == 0 { return d; }
    if opacity == 1.0 && (d[3] == 0 || (mode == LayerBlendMode::Normal && s[3] == 255)) {
        return s;
    }
                let sa = (s[3] as f32 / 255.0) * opacity;
            if sa <= 0.0 {
                return d;
            }

            let da = d[3] as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            if out_a <= 1e-6 {
                return d;
            }
            let mut rgb = [0u8; 3];
            for c in 0..3 {
                let sf = s[c] as f32 / 255.0;
                let df = d[c] as f32 / 255.0;
                let blended = if da <= 1e-6 {
                    sf
                } else {
                    match mode {
                        LayerBlendMode::Normal => sf,
                        LayerBlendMode::Multiply => df * sf,
                        LayerBlendMode::Screen => 1.0 - (1.0 - df) * (1.0 - sf),
                        LayerBlendMode::Overlay => {
                            if df < 0.5 {
                                2.0 * df * sf
                            } else {
                                1.0 - 2.0 * (1.0 - df) * (1.0 - sf)
                            }
                        }
                        LayerBlendMode::Difference => (df - sf).abs(),
                        LayerBlendMode::Add => (df + sf).min(1.0),
                        LayerBlendMode::Darken => df.min(sf),
                        LayerBlendMode::Lighten => df.max(sf),
                    }
                };
                let v = (blended * sa + df * da * (1.0 - sa)) / out_a;
                rgb[c] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
            }
            [rgb[0], rgb[1], rgb[2], (out_a * 255.0).round().clamp(0.0, 255.0) as u8]
}

/// Nearest-neighbor composite for a clipped viewport. The coordinate maps
/// contain only visible samples, with repeated coordinates at high zoom.
pub fn sample_frame_at(doc: &SpriteDocument, frame: usize, xs: &[u32], ys: &[u32]) -> RgbaImage {
    sample_pixels::<false>(doc, frame, None, false, xs, ys)
}

/// Sample the active frame in BGRA order for display. A processed FX image
/// overrides the raw layers. Onion skinning only touches visible samples.
pub fn sample_frame_bgra(doc: &SpriteDocument, source: Option<&RgbaImage>, onion:bool, xs: &[u32], ys: &[u32]) -> RgbaImage {
    sample_pixels::<true>(doc, doc.active_frame, source, onion, xs, ys)
}

type Stack<'a> = Vec<(&'a RgbaImage,LayerBlendMode,f32)>;

fn visible_stack(doc:&SpriteDocument,frame:usize)->Stack<'_> {
    doc.layers.iter().filter(|l| l.visible && l.opacity > 0.0)
        .filter_map(|l| Some((l.cels.get(frame)?.as_deref()?, l.blend_mode, l.opacity.min(1.0))))
        .collect()
}

fn sample_stack(layers:&Stack<'_>,x:u32,y:u32)->[u8;4] {
    let mut pixel=[0;4];
    for &(cel,mode,opacity) in layers {
        if let Some(p)=cel.get_pixel_checked(x,y){
            pixel=blend_pixel(pixel,p.0,mode,opacity);
        }
    }
    pixel
}

fn sample_pixels<const BGRA: bool>(doc: &SpriteDocument, frame: usize, source: Option<&RgbaImage>, onion:bool, xs: &[u32], ys: &[u32]) -> RgbaImage {
    let layers=visible_stack(doc,frame);
    let neighbors=(onion && source.is_none() && doc.frames.len()>1).then(||{
        (visible_stack(doc,frame.wrapping_sub(1)),visible_stack(doc,frame+1))
    });
    let mut out = RgbaImage::new(xs.len() as u32, ys.len() as u32);
    let stride = xs.len() * 4;
    let data = out.as_mut();
    for (row, &y) in ys.iter().enumerate() {
        let offset = row * stride;
        if row > 0 && ys[row - 1] == y {
            data.copy_within(offset - stride..offset, offset);
            continue;
        }
        let mut last = None;
        let mut color = [0; 4];
        for (&x, dst) in xs.iter().zip(data[offset..].chunks_exact_mut(4)) {
            if last != Some(x) {
                last = Some(x);
                color = if let Some(img) = source {
                    img.get_pixel_checked(x, y).map_or([0; 4], |p| p.0)
                } else {
                    let pixel=sample_stack(&layers,x,y);
                    if let Some((prev,next))=&neighbors {
                        let under=tint_pixel([0;4],sample_stack(prev,x,y),[230,90,90],0.35);
                        let under=tint_pixel(under,sample_stack(next,x,y),[80,180,235],0.35);
                        blend_pixel(under,pixel,LayerBlendMode::Normal,1.)
                    } else {pixel}
                };
            }
            if BGRA { dst.copy_from_slice(&[color[2],color[1],color[0],color[3]]); } else { dst.copy_from_slice(&color); }
        }
    }
    out
}

/// Layout options for sprite sheet packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetLayout {
    Horizontal,
    Vertical,
    Grid(u32),
    Packed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SheetRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SheetFrameMeta {
    pub frame: SheetRect,
    pub duration: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SheetTagMeta {
    pub name: String,
    pub from: usize,
    pub to: usize,
    pub direction: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SheetSize {
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SheetMetaHeader {
    pub app: String,
    pub image: String,
    pub size: SheetSize,
    pub scale: String,
    #[serde(rename = "frameTags")]
    pub frame_tags: Vec<SheetTagMeta>,
}

/// Aseprite-compatible sprite sheet JSON metadata sidecar.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpriteSheetMeta {
    pub frames: BTreeMap<String, SheetFrameMeta>,
    pub meta: SheetMetaHeader,
}

/// Pack all frames of `doc` into a single sprite sheet image + JSON metadata.
pub fn export_sprite_sheet(
    doc: &SpriteDocument,
    image_filename: &str,
    layout: SheetLayout,
    padding: u32,
    scale: u32,
) -> (RgbaImage, SpriteSheetMeta) {
    let n = doc.frames.len().max(1) as u32;
    let scale = scale.max(1);
    let fw = doc.width * scale;
    let fh = doc.height * scale;
    let (cols, rows) = match layout {
        SheetLayout::Horizontal => (n, 1),
        SheetLayout::Vertical => (1, n),
        SheetLayout::Grid(c) => {
            let c = c.clamp(1, n);
            (c, n.div_ceil(c))
        }
        SheetLayout::Packed => {
            let c = (n as f32).sqrt().ceil() as u32;
            (c.max(1), n.div_ceil(c.max(1)))
        }
    };

    let sheet_w = cols * fw + cols.saturating_sub(1) * padding;
    let sheet_h = rows * fh + rows.saturating_sub(1) * padding;
    let mut sheet = RgbaImage::new(sheet_w.max(1), sheet_h.max(1));
    let mut frames_meta = BTreeMap::new();

    for i in 0..doc.frames.len() {
        let raw = doc.composite_frame(i);
        let scaled = if scale > 1 {
            scale_nearest_rgba(&raw, scale)
        } else {
            raw
        };
        let col = i as u32 % cols;
        let row = i as u32 / cols;
        let ox = col * (fw + padding);
        let oy = row * (fh + padding);
        for y in 0..scaled.height() {
            for x in 0..scaled.width() {
                sheet.put_pixel(ox + x, oy + y, *scaled.get_pixel(x, y));
            }
        }
        frames_meta.insert(
            format!("{} {}.png", doc.name, i),
            SheetFrameMeta {
                frame: SheetRect {
                    x: ox,
                    y: oy,
                    w: fw,
                    h: fh,
                },
                duration: doc.frames[i].duration_ms,
            },
        );
    }

    let tags_meta = doc
        .tags
        .iter()
        .map(|t| SheetTagMeta {
            name: t.name.clone(),
            from: t.from_frame,
            to: t.to_frame,
            direction: t.direction.as_str().to_string(),
        })
        .collect();

    let meta = SpriteSheetMeta {
        frames: frames_meta,
        meta: SheetMetaHeader {
            app: "Cyberpunk Studio".into(),
            image: image_filename.into(),
            size: SheetSize {
                w: sheet.width(),
                h: sheet.height(),
            },
            scale: scale.to_string(),
            frame_tags: tags_meta,
        },
    };

    (sheet, meta)
}
