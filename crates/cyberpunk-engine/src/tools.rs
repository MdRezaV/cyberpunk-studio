//! Pure-Rust pixel drawing tools: pencil, eraser, bucket fill, shapes,
//! dither brush, shade brush, pixel-perfect freehand cleaner, symmetry, and
//! marquee/lasso selection transforms.

use crate::sprite::Selection;
use image::{Rgba, RgbaImage};
use std::collections::VecDeque;

/// Available interactive pixel-art drawing tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    Move,
    #[default]
    Pencil,
    Eraser,
    Fill,
    Line,
    Rect,
    FilledRect,
    Ellipse,
    FilledEllipse,
    Marquee,
    Lasso,
    DitherBrush,
    ShadeBrush,
    Eyedropper,
}

impl Tool {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::Pencil => "Pen",
            Self::Eraser => "Erase",
            Self::Fill => "Fill",
            Self::Line => "Line",
            Self::Rect => "Rect",
            Self::FilledRect => "Box",
            Self::Ellipse => "Oval",
            Self::FilledEllipse => "Disc",
            Self::Marquee => "Sel",
            Self::Lasso => "Lasso",
            Self::DitherBrush => "Dith",
            Self::ShadeBrush => "Shade",
            Self::Eyedropper => "Pick",
        }
    }

    pub fn shortcut(&self) -> &'static str {
        match self {
            Self::Pencil => "B",
            Self::Eraser => "E",
            Self::Fill => "G",
            Self::Line => "L",
            Self::Rect => "U",
            Self::Marquee => "M",
            Self::Eyedropper => "I",
            _ => "",
        }
    }
}

/// Mirroring axes applied while drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Symmetry {
    pub horizontal: bool,
    pub vertical: bool,
    pub radial_4: bool,
}

/// Settings for a drawing stroke.
#[derive(Clone, Copy, Debug)]
pub struct StrokeOptions {
    pub color: [u8; 4],
    pub bg_color: [u8; 4],
    pub brush_size: u32,
    pub pixel_perfect: bool,
    pub contiguous: bool,
    pub symmetry: Symmetry,
    pub shade_darken: bool,
}

impl Default for StrokeOptions {
    fn default() -> Self {
        Self {
            color: [0xE5, 0xA5, 0x80, 255],
            bg_color: [0, 0, 0, 255],
            brush_size: 1,
            pixel_perfect: true,
            contiguous: true,
            symmetry: Symmetry::default(),
            shade_darken: false,
        }
    }
}

const BAYER_4X4: [[u8; 4]; 4] = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
];

/// Return all symmetry-mirrored coordinates for `(x, y)` inside `(w, h)`.
pub fn symmetry_points(x: i32, y: i32, w: u32, h: u32, sym: Symmetry) -> Vec<(i32, i32)> {
    mirrored(x, y, w, h, sym).collect()
}

// A point can have at most 4 reflections × 4 rotations. Avoid allocating
// for every individual pixel of every stamp and filled shape.
fn mirrored(x: i32, y: i32, w: u32, h: u32, sym: Symmetry) -> impl Iterator<Item = (i32, i32)> {
    let mut pts = [(x, y); 16];
    let mut count = 1;
    let wi = w as i32;
    let hi = h as i32;
    if sym.horizontal {
        let len = count;
        for i in 0..len {
            let (px, py) = pts[i];
            pts[count] = (wi - 1 - px, py); count += 1;
        }
    }
    if sym.vertical {
        let len = count;
        for i in 0..len {
            let (px, py) = pts[i];
            pts[count] = (px, hi - 1 - py); count += 1;
        }
    }
    if sym.radial_4 && w == h {
        let len = count;
        for i in 0..len {
            let (px, py) = pts[i];
            pts[count] = (wi - 1 - py, px); count += 1;
            pts[count] = (wi - 1 - px, hi - 1 - py); count += 1;
            pts[count] = (py, hi - 1 - px); count += 1;
        }
    }
    if count > 1 {
        pts[..count].sort_unstable();
        let mut unique = 1;
        for i in 1..count {
            if pts[i] != pts[unique - 1] {
                pts[unique] = pts[i];
                unique += 1;
            }
        }
        count = unique;
    }
    pts.into_iter().take(count)
}

fn put_if_allowed(img: &mut RgbaImage, x: i32, y: i32, color: [u8; 4], sel: Option<&Selection>) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let ux = x as u32;
    let uy = y as u32;
    if let Some(s) = sel {
        if !s.contains(ux, uy) {
            return;
        }
    }
    img.put_pixel(ux, uy, Rgba(color));
}

/// Stamp a square/pixel brush centered at `(cx, cy)` with symmetry.
pub fn draw_brush(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    color: [u8; 4],
    size: u32,
    sym: Symmetry,
    sel: Option<&Selection>,
) {
    let s = size.clamp(1, 32) as i32;
    let half = s / 2;
    let (w, h) = img.dimensions();
    for dy in 0..s {
        for dx in 0..s {
            let px = cx + dx - half;
            let py = cy + dy - half;
            for (sx, sy) in mirrored(px, py, w, h, sym) {
                put_if_allowed(img, sx, sy, color, sel);
            }
        }
    }
}

/// Apply a Bayer 4x4 dither brush pixel (alternating FG and BG).
pub fn draw_dither_brush(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    fg: [u8; 4],
    bg: [u8; 4],
    size: u32,
    sym: Symmetry,
    sel: Option<&Selection>,
) {
    let s = size.clamp(1, 32) as i32;
    let half = s / 2;
    let (w, h) = img.dimensions();
    for dy in 0..s {
        for dx in 0..s {
            let px = cx + dx - half;
            let py = cy + dy - half;
            for (sx, sy) in mirrored(px, py, w, h, sym) {
                if sx >= 0 && sy >= 0 {
                    let threshold = BAYER_4X4[(sy as usize) % 4][(sx as usize) % 4];
                    let c = if threshold < 8 { fg } else { bg };
                    put_if_allowed(img, sx, sy, c, sel);
                }
            }
        }
    }
}

/// Lighten or darken pixels under the brush (shading brush).
pub fn draw_shade_brush(
    img: &mut RgbaImage,
    cx: i32,
    cy: i32,
    size: u32,
    darken: bool,
    step: u8,
    sym: Symmetry,
    sel: Option<&Selection>,
) {
    let s = size.clamp(1, 32) as i32;
    let half = s / 2;
    let (w, h) = img.dimensions();
    for dy in 0..s {
        for dx in 0..s {
            let px = cx + dx - half;
            let py = cy + dy - half;
            for (sx, sy) in mirrored(px, py, w, h, sym) {
                if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
                    continue;
                }
                let ux = sx as u32;
                let uy = sy as u32;
                if let Some(sel) = sel {
                    if !sel.contains(ux, uy) {
                        continue;
                    }
                }
                let p = img.get_pixel(ux, uy).0;
                if p[3] == 0 {
                    continue;
                }
                let adj = |v: u8| -> u8 {
                    if darken {
                        v.saturating_sub(step)
                    } else {
                        v.saturating_add(step)
                    }
                };
                img.put_pixel(ux, uy, Rgba([adj(p[0]), adj(p[1]), adj(p[2]), p[3]]));
            }
        }
    }
}

/// Remove L-shaped double corners from a 1px freehand stroke path (pixel-perfect mode).
pub fn clean_pixel_perfect(points: &[(i32, i32)]) -> Vec<(i32, i32)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len());
    out.push(points[0]);
    let mut i = 1;
    while i + 1 < points.len() {
        let prev = *out.last().unwrap();
        let curr = points[i];
        let next = points[i + 1];
        let is_l = (prev.0 == curr.0 || prev.1 == curr.1)
            && (next.0 == curr.0 || next.1 == curr.1)
            && prev.0 != next.0
            && prev.1 != next.1;
        if is_l {
            // Skip the redundant elbow pixel
            i += 1;
            continue;
        }
        out.push(curr);
        i += 1;
    }
    out.push(*points.last().unwrap());
    out
}

/// Bresenham integer line algorithm.
pub fn bresenham_line(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<(i32, i32)> {
    let mut pts = Vec::new();
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        pts.push((x, y));
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
    pts
}

pub fn draw_line(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 4],
    size: u32,
    sym: Symmetry,
    sel: Option<&Selection>,
) {
    for (x, y) in bresenham_line(x0, y0, x1, y1) {
        draw_brush(img, x, y, color, size, sym, sel);
    }
}

pub fn draw_rect(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 4],
    filled: bool,
    size: u32,
    sym: Symmetry,
    sel: Option<&Selection>,
) {
    let min_x = x0.min(x1);
    let max_x = x0.max(x1);
    let min_y = y0.min(y1);
    let max_y = y0.max(y1);
    let (w, h) = img.dimensions();
    if filled {
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                for (sx, sy) in mirrored(x, y, w, h, sym) {
                    put_if_allowed(img, sx, sy, color, sel);
                }
            }
        }
    } else {
        draw_line(img, min_x, min_y, max_x, min_y, color, size, sym, sel);
        draw_line(img, min_x, max_y, max_x, max_y, color, size, sym, sel);
        draw_line(img, min_x, min_y, min_x, max_y, color, size, sym, sel);
        draw_line(img, max_x, min_y, max_x, max_y, color, size, sym, sel);
    }
}

pub fn draw_ellipse(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 4],
    filled: bool,
    sym: Symmetry,
    sel: Option<&Selection>,
) {
    let min_x = x0.min(x1);
    let max_x = x0.max(x1);
    let min_y = y0.min(y1);
    let max_y = y0.max(y1);
    let (w, h) = img.dimensions();
    let rx = (max_x - min_x) as f32 / 2.0;
    let ry = (max_y - min_y) as f32 / 2.0;
    let cx = min_x as f32 + rx;
    let cy = min_y as f32 + ry;
    if rx <= 0.0 || ry <= 0.0 {
        draw_line(img, min_x, min_y, max_x, max_y, color, 1, sym, sel);
        return;
    }
    let rx2 = (rx + 0.35) * (rx + 0.35);
    let ry2 = (ry + 0.35) * (ry + 0.35);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d = (dx * dx) / rx2 + (dy * dy) / ry2;
            let inside = d <= 1.0;
            if !inside {
                continue;
            }
            let draw = if filled {
                true
            } else {
                let n = |ox: i32, oy: i32| -> bool {
                    let ndx = (x + ox) as f32 - cx;
                    let ndy = (y + oy) as f32 - cy;
                    (ndx * ndx) / rx2 + (ndy * ndy) / ry2 <= 1.0
                };
                !n(-1, 0) || !n(1, 0) || !n(0, -1) || !n(0, 1)
            };
            if draw {
                for (sx, sy) in mirrored(x, y, w, h, sym) {
                    put_if_allowed(img, sx, sy, color, sel);
                }
            }
        }
    }
}

/// Contiguous (4-way BFS) or global paint-bucket flood fill.
pub fn flood_fill(
    img: &mut RgbaImage,
    start_x: u32,
    start_y: u32,
    new_color: [u8; 4],
    contiguous: bool,
    sel: Option<&Selection>,
) {
    let (w, h) = img.dimensions();
    if start_x >= w || start_y >= h {
        return;
    }
    let target = img.get_pixel(start_x, start_y).0;
    if target == new_color {
        return;
    }
    if !contiguous {
        for y in 0..h {
            for x in 0..w {
                if let Some(s) = sel {
                    if !s.contains(x, y) {
                        continue;
                    }
                }
                if img.get_pixel(x, y).0 == target {
                    img.put_pixel(x, y, Rgba(new_color));
                }
            }
        }
        return;
    }

    let mut visited = vec![false; (w * h) as usize];
    let mut queue = VecDeque::new();
    queue.push_back((start_x, start_y));
    visited[(start_y * w + start_x) as usize] = true;
    while let Some((x, y)) = queue.pop_front() {
        if let Some(s) = sel {
            if !s.contains(x, y) {
                continue;
            }
        }
        if img.get_pixel(x, y).0 != target {
            continue;
        }
        img.put_pixel(x, y, Rgba(new_color));
        if x > 0 {
            let idx = (y * w + x - 1) as usize;
            if !visited[idx] {
                visited[idx] = true;
                queue.push_back((x - 1, y));
            }
        }
        if x + 1 < w {
            let idx = (y * w + x + 1) as usize;
            if !visited[idx] {
                visited[idx] = true;
                queue.push_back((x + 1, y));
            }
        }
        if y > 0 {
            let idx = ((y - 1) * w + x) as usize;
            if !visited[idx] {
                visited[idx] = true;
                queue.push_back((x, y - 1));
            }
        }
        if y + 1 < h {
            let idx = ((y + 1) * w + x) as usize;
            if !visited[idx] {
                visited[idx] = true;
                queue.push_back((x, y + 1));
            }
        }
    }
}

/// Build a polygon lasso selection using even-odd ray casting.
pub fn lasso_selection(points: &[(i32, i32)], canvas_w: u32, canvas_h: u32) -> Option<Selection> {
    if points.len() < 3 {
        return None;
    }
    let min_x = points.iter().map(|p| p.0).min()?.clamp(0, canvas_w as i32 - 1) as u32;
    let max_x = points.iter().map(|p| p.0).max()?.clamp(0, canvas_w as i32 - 1) as u32;
    let min_y = points.iter().map(|p| p.1).min()?.clamp(0, canvas_h as i32 - 1) as u32;
    let max_y = points.iter().map(|p| p.1).max()?.clamp(0, canvas_h as i32 - 1) as u32;
    let w = max_x - min_x + 1;
    let h = max_y - min_y + 1;
    let mut mask = vec![false; (w * h) as usize];

    for ly in 0..h {
        let py = (min_y + ly) as f32 + 0.5;
        for lx in 0..w {
            let px = (min_x + lx) as f32 + 0.5;
            let mut inside = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let (xi, yi) = (points[i].0 as f32 + 0.5, points[i].1 as f32 + 0.5);
                let (xj, yj) = (points[j].0 as f32 + 0.5, points[j].1 as f32 + 0.5);
                if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi + 1e-6) + xi) {
                    inside = !inside;
                }
                j = i;
            }
            mask[(ly * w + lx) as usize] = inside;
        }
    }

    Some(Selection {
        x: min_x,
        y: min_y,
        w,
        h,
        mask: Some(mask),
    })
}

/// Move all pixels in `img` (or within `sel`) by `(dx, dy)`.
pub fn move_pixels(img: &mut RgbaImage, dx: i32, dy: i32, sel: Option<&Selection>) {
    let (w, h) = img.dimensions();
    let src = img.clone();
    match sel {
        None => {
            *img = RgbaImage::new(w, h);
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                        img.put_pixel(nx as u32, ny as u32, *src.get_pixel(x as u32, y as u32));
                    }
                }
            }
        }
        Some(s) => {
            for y in s.y..s.y + s.h {
                for x in s.x..s.x + s.w {
                    if s.contains(x, y) && x < w && y < h {
                        img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    }
                }
            }
            for y in s.y..s.y + s.h {
                for x in s.x..s.x + s.w {
                    if s.contains(x, y) && x < w && y < h {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            img.put_pixel(nx as u32, ny as u32, *src.get_pixel(x, y));
                        }
                    }
                }
            }
        }
    }
}

/// Flip the entire image horizontally or vertically.
pub fn flip_cel(img: &mut RgbaImage, horizontal: bool) {
    if horizontal {
        image::imageops::flip_horizontal_in_place(img);
    } else {
        image::imageops::flip_vertical_in_place(img);
    }
}
