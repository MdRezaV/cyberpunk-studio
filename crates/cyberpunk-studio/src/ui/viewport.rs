//! Pixel viewport. GPUI normally filters textures, which blurs enlarged sprites.
//! Sample only the visible area at device resolution and reuse it on hover.
use crate::{backend::rgba_to_render_image, state::StudioModel, theme};
use cyberpunk_engine::{sprite::sample_frame_bgra, Tool};
use gpui::{canvas, fill, outline, point, prelude::*, px, size, Bounds, Entity, Pixels, RenderImage, Window};
use std::{cell::RefCell, rc::Rc, sync::Arc};

type Rect = Bounds<Pixels>;

#[derive(PartialEq)]
struct Key {
    revision: u64,
    stage: Rect,
    visible: Rect,
    dpi: f32,
}

pub struct Viewport {
    checks: Arc<RenderImage>,
    dots: Arc<RenderImage>,
    tiles: [RefCell<Option<(Key, Arc<RenderImage>)>>; 9],
}

impl Viewport {
    pub fn new() -> Rc<Self> {
        let pattern = |checker| {
            let img = image::RgbaImage::from_fn(240, 240, |x,y| {
                image::Rgba(if checker {
                    if (x/12 + y/12)%2 == 0 { [60,65,85,255] } else { [49,54,73,255] }
                } else if x%20 == 0 && y%20 == 0 { [50,55,79,255] } else { [16,18,30,255] })
            });
            rgba_to_render_image(&img)
        };
        Rc::new(Self { checks: pattern(true), dots: pattern(false), tiles: Default::default() })
    }

    pub fn pattern(&self, checker: bool) -> impl IntoElement {
        let tile = if checker { self.checks.clone() } else { self.dots.clone() };
        canvas(|_,_,_| (), move |bounds, _, window, _| {
            let clip = bounds.intersect(&window.content_mask().bounds);
            if clip.size.width <= px(0.) || clip.size.height <= px(0.) { return; }
            let mut y = clip.top();
            while y < clip.bottom() {
                let mut x = clip.left();
                while x < clip.right() {
                    let full = Bounds::new(point(x, y), size(px(240.), px(240.)));
                    let _ = window.paint_image(clip.intersect(&full), full, Default::default(), tile.clone(), 0, false);
                    x += px(240.);
                }
                y += px(240.);
            }
        }).absolute().inset_0()
    }

    pub fn pixels(self: &Rc<Self>, model: &Entity<StudioModel>, tile: usize) -> impl IntoElement {
        let viewport = self.clone();
        let model = model.clone();
        canvas(|_,_,_| (), move |stage, _, window, cx| {
            let m = model.read(cx);
            let Some(doc) = m.sprite.doc.as_ref() else { return };
            let visible = stage.intersect(&window.content_mask().bounds);
            if visible.size.width <= px(0.) || visible.size.height <= px(0.) { return; }
            let dpi = window.scale_factor();
            let key = Key { revision: m.sprite_revision, visible, stage, dpi };
            let mut cached = viewport.tiles[tile].borrow_mut();
            if cached.as_ref().is_none_or(|(k,_)| *k != key) {
                let onion=m.sprite.onion_skin && !m.sprite.playing;
                let source=m.sprite_fx.as_ref();
                let (w,h) = source.map(|img| img.dimensions()).unwrap_or((doc.width,doc.height));
                let xs = samples(visible.left()-stage.left(),visible.size.width,stage.size.width,w,dpi);
                let ys = samples(visible.top()-stage.top(),visible.size.height,stage.size.height,h,dpi);
                let image = sample_frame_bgra(doc, source, onion, &xs, &ys);
                *cached = Some((key, Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(image)]))));
            }
            if let Some((_, image)) = &*cached {
                let _ = window.paint_image(visible, visible, Default::default(), image.clone(), 0, false);
            }
        }).absolute().inset_0()
    }
}

fn samples(offset: Pixels, visible: Pixels, stage: Pixels, count: u32, dpi: f32) -> Vec<u32> {
    let length = (f32::from(visible)*dpi).round().max(1.) as usize;
    let scale = count as f32 / f32::from(stage);
    (0..length).map(|i| (((f32::from(offset)+(i as f32+0.5)/dpi)*scale) as u32).min(count-1)).collect()
}

pub fn guides(model: &Entity<StudioModel>, w:u32, h:u32, hover: Option<(i32,i32)>) -> impl IntoElement {
    let model = model.clone();
    canvas(|_,_,_| (), move |b, _, win, cx| {
        let clip = b.intersect(&win.content_mask().bounds);
        if clip.size.width <= px(0.) || clip.size.height <= px(0.) {return;}
        let s = &model.read(cx).sprite;
        let dx = b.size.width / w as f32;
        let dy = b.size.height / h as f32;
        let at = |x:i32,y:i32| point(b.left()+dx*x as f32,b.top()+dy*y as f32);
        let x0 = ((clip.left()-b.left())/dx) as u32;
        let y0 = ((clip.top()-b.top())/dy) as u32;
        let x1 = (((clip.right()-b.left())/dx).ceil() as u32).min(w);
        let y1 = (((clip.bottom()-b.top())/dy).ceil() as u32).min(h);
        let step = s.grid_size;
        if step != 0 && dx*step as f32 >= px(4.) {
            let line = |i| if i%8==0 { gpui::rgba(0xd5d7ff52) } else { gpui::rgba(0xd5d7ff20) };
            for x in ((x0/step+1)*step..x1).step_by(step as usize) {
                win.paint_quad(fill(Bounds::new(at(x as i32,0),size(px(1.),b.size.height)),line(x)));
            }
            for y in ((y0/step+1)*step..y1).step_by(step as usize) {
                win.paint_quad(fill(Bounds::new(at(0,y as i32),size(b.size.width,px(1.))),line(y)));
            }
        }
        if !s.active { return; }
        let Some(doc) = &s.doc else { return };
        let sym = s.symmetry;
        if sym.horizontal || sym.radial_4 {
            win.paint_quad(fill(Bounds::new(point(b.center().x,b.top()),size(px(1.),b.size.height)),theme::secondary()));
        }
        if sym.vertical || sym.radial_4 {
            win.paint_quad(fill(Bounds::new(point(b.left(),b.center().y),size(b.size.width,px(1.))),theme::secondary()));
        }
        let path = &s.active_stroke;
        if !path.is_empty() && s.tool == Tool::Marquee {
            let (x,y) = path[0];
            let (u,v) = path[path.len()-1];
            selection_border(win, Bounds::from_corners(at(x.min(u),y.min(v)),at(x.max(u)+1,y.max(v)+1)));
        } else if !path.is_empty() && s.tool == Tool::Lasso {
            for pair in path.windows(2) {
                for (x,y) in cyberpunk_engine::tools::bresenham_line(pair[0].0,pair[0].1,pair[1].0,pair[1].1) {
                    win.paint_quad(fill(Bounds::new(at(x,y),size(dx,dy)),gpui::rgba(0x67ffe5a0)));
                }
            }
        } else if let Some(sel) = &doc.selection {
            if sel.mask.is_some() && dx >= px(1.) {
                for y in y0.max(sel.y)..y1.min(sel.y+sel.h) {
                    for x in x0.max(sel.x)..x1.min(sel.x+sel.w) {
                        if !sel.contains(x,y) { continue; }
                        let p = at(x as i32,y as i32);
                        let q = at(x as i32 + 1,y as i32 + 1);
                        for (edge, origin, length) in [
                            (!sel.contains(x.wrapping_sub(1),y),p,size(px(1.),dy)),
                            (!sel.contains(x+1,y),point(q.x,p.y),size(px(1.),dy)),
                            (!sel.contains(x,y.wrapping_sub(1)),p,size(dx,px(1.))),
                            (!sel.contains(x,y+1),point(p.x,q.y),size(dx,px(1.))),
                        ] {
                            if edge { win.paint_quad(fill(Bounds::new(origin,length),theme::secondary())); }
                        }
                    }
                }
            } else {
                selection_border(win, Bounds::new(at(sel.x as i32,sel.y as i32),size(dx*sel.w as f32,dy*sel.h as f32)));
            }
        }
        if let Some((x,y)) = hover {
            let brush = match s.tool {
                Tool::Pencil | Tool::Eraser | Tool::DitherBrush | Tool::ShadeBrush | Tool::Line => s.brush_size as i32,
                _ => 1,
            };
            let rect = Bounds::new(at(x-brush/2,y-brush/2),size((dx*brush as f32).max(px(3.)),(dy*brush as f32).max(px(3.))));
            win.paint_quad(outline(rect.dilate(px(1.)),theme::shadow(),Default::default()));
            win.paint_quad(outline(rect,theme::fg(),Default::default()));
        }
    }).absolute().inset_0()
}

fn selection_border(win:&mut Window, rect:Rect) {
    win.paint_quad(outline(rect.dilate(px(1.)),theme::shadow(),Default::default()));
    win.paint_quad(outline(rect,theme::secondary(),gpui::BorderStyle::Dashed));
}
