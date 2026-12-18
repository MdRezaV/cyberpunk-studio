//! The canvas: FX comparison modes (wipe, split, processed, original),
//! zoom-around-cursor up to 64x, pan, transparency checkerboard, configurable
//! pixel/tile grid, 3x3 seamless tiled preview, symmetry guides, and direct
//! interactive pixel drawing in Sprite Editor mode.

use crate::state::StudioModel;
use crate::theme;
use gpui::{
    canvas, div, fill, img, point, prelude::*, px, size, Bounds, Context, Entity, Hsla,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, RenderImage,
    ScrollEvent, Window,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

const MAX_ZOOM: f64 = 64.0;

pub struct CanvasView {
    model: Entity<StudioModel>,
    pan: Point<Pixels>,
    last_image_path: Option<String>,
    last_fit: bool,
    dragging_pan: Option<(Point<Pixels>, Point<Pixels>)>,
    drawing_button: Option<bool>, // Some(is_right)
    wiping: bool,
    container_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl CanvasView {
    pub fn new(model: Entity<StudioModel>, _cx: &mut Context<Self>) -> Self {
        Self {
            model,
            pan: point(px(0.0), px(0.0)),
            last_image_path: None,
            last_fit: true,
            dragging_pan: None,
            drawing_button: None,
            wiping: false,
            container_bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }

    fn current_dims(&self, cx: &gpui::App) -> (u32, u32) {
        let m = self.model.read(cx);
        if m.sprite.active {
            if let Some(doc) = &m.sprite.doc {
                return (doc.width, doc.height);
            }
        }
        m.image
            .as_ref()
            .map(|i| (i.width, i.height))
            .unwrap_or((0, 0))
    }

    fn current_scale(&self, cx: &gpui::App) -> (f64, u32, u32) {
        let m = self.model.read(cx);
        let (w, h) = self.current_dims(cx);
        let bounds = self.container_bounds.get();
        let cw = f32::from(bounds.size.width) as f64;
        let ch = f32::from(bounds.size.height) as f64;
        let fit_scale = if w > 0 && h > 0 && cw > 0.0 && ch > 0.0 {
            let factor = if m.sprite.tiled_preview { 0.30 } else { 0.90 };
            ((cw / w as f64).min(ch / h as f64) * factor).clamp(0.1, MAX_ZOOM)
        } else {
            1.0
        };
        let scale = if m.view.fit { fit_scale } else { m.view.zoom };
        (scale, w, h)
    }

    fn screen_to_pixel(&self, pos: Point<Pixels>, cx: &gpui::App) -> Option<(i32, i32)> {
        let (scale, w, h) = self.current_scale(cx);
        if w == 0 || h == 0 || scale <= 0.0 {
            return None;
        }
        let stage_w = (w as f64 * scale) as f32;
        let stage_h = (h as f64 * scale) as f32;
        let bounds = self.container_bounds.get();
        let left = bounds.origin.x + bounds.size.width / 2.0 + self.pan.x - px(stage_w / 2.0);
        let top = bounds.origin.y + bounds.size.height / 2.0 + self.pan.y - px(stage_h / 2.0);
        let x = ((f32::from(pos.x - left) as f64) / scale).floor() as i32;
        let y = ((f32::from(pos.y - top) as f64) / scale).floor() as i32;
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return None;
        }
        Some((x, y))
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Middle {
            self.dragging_pan = Some((event.position, self.pan));
            return;
        }

        let sprite_active = self.model.read(cx).sprite.active;
        if sprite_active && (event.button == MouseButton::Left || event.button == MouseButton::Right)
        {
            if let Some((px_x, px_y)) = self.screen_to_pixel(event.position, cx) {
                let is_right = event.button == MouseButton::Right;
                self.drawing_button = Some(is_right);
                self.model.update(cx, |m, cx| {
                    m.sprite.begin_stroke(px_x, px_y, is_right);
                    m.refresh_sprite_render(cx);
                });
                return;
            }
        }

        if event.button != MouseButton::Left {
            return;
        }
        if self.model.read(cx).eyedropper {
            let (scale, w, h) = self.current_scale(cx);
            if w > 0 && h > 0 {
                let stage_w = (w as f64 * scale) as f32;
                let stage_h = (h as f64 * scale) as f32;
                let bounds = self.container_bounds.get();
                let left =
                    bounds.origin.x + bounds.size.width / 2.0 + self.pan.x - px(stage_w / 2.0);
                let top =
                    bounds.origin.y + bounds.size.height / 2.0 + self.pan.y - px(stage_h / 2.0);
                let u = (f32::from(event.position.x - left) / stage_w).clamp(0.0, 1.0);
                let v = (f32::from(event.position.y - top) / stage_h).clamp(0.0, 1.0);
                self.model.update(cx, |m, cx| m.pick_color_at(u, v, cx));
            }
            return;
        }
        if !self.wiping {
            self.dragging_pan = Some((event.position, self.pan));
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.read(cx).sprite.active {
            let hover = self.screen_to_pixel(event.position, cx);
            if let Some(is_right) = self.drawing_button {
                if let Some((px_x, px_y)) = hover {
                    self.model.update(cx, |m, cx| {
                        m.sprite.hover_pixel = Some((px_x, px_y));
                        m.sprite.continue_stroke(px_x, px_y, is_right);
                        m.refresh_sprite_render(cx);
                    });
                }
                return;
            }
            if hover != self.model.read(cx).sprite.hover_pixel {
                self.model.update(cx, |m, cx| {
                    m.sprite.hover_pixel = hover;
                    cx.notify();
                });
            }
        }

        if self.wiping {
            let (scale, w, _h) = self.current_scale(cx);
            let stage_w = (w as f64 * scale) as f32;
            if stage_w > 0.0 {
                let bounds = self.container_bounds.get();
                let center_x = bounds.origin.x + bounds.size.width / 2.0 + self.pan.x;
                let stage_left = center_x - px(stage_w / 2.0);
                let ratio = (f32::from(event.position.x - stage_left) / stage_w).clamp(0.0, 1.0);
                self.model.update(cx, |m, cx| m.set_wipe(ratio as f64, cx));
            }
            return;
        }

        if let Some((start_pos, start_pan)) = self.dragging_pan {
            self.pan = point(
                start_pan.x + (event.position.x - start_pos.x),
                start_pan.y + (event.position.y - start_pos.y),
            );
            cx.notify();
        }
    }

    fn on_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drawing_button.take().is_some() {
            self.model.update(cx, |m, cx| {
                m.sprite.end_stroke();
                m.refresh_sprite_render(cx);
            });
        }
        self.dragging_pan = None;
        self.wiping = false;
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(24.0));
        let dy = f32::from(delta.y);
        if dy.abs() < f32::EPSILON {
            return;
        }
        let (scale, w, _h) = self.current_scale(cx);
        if w == 0 {
            return;
        }
        let factor = if dy > 0.0 { 1.2 } else { 1.0 / 1.2 };
        let next = (scale * factor).clamp(0.1, MAX_ZOOM);
        if (next - scale).abs() < 1e-6 {
            return;
        }

        let bounds = self.container_bounds.get();
        let center_x = f32::from(bounds.origin.x + bounds.size.width / 2.0) as f64;
        let center_y = f32::from(bounds.origin.y + bounds.size.height / 2.0) as f64;
        let ratio = next / scale;

        let px_x = f32::from(event.position.x) as f64;
        let px_y = f32::from(event.position.y) as f64;
        let pan_x = f32::from(self.pan.x) as f64;
        let pan_y = f32::from(self.pan.y) as f64;

        let offset_x = px_x - (center_x + pan_x);
        let offset_y = px_y - (center_y + pan_y);

        self.pan = point(
            px((px_x - center_x - offset_x * ratio) as f32),
            px((px_y - center_y - offset_y * ratio) as f32),
        );
        self.model.update(cx, |m, cx| m.set_zoom(false, next, cx));
    }
}

/// Draw a transparency checkerboard via GPUI quads.
fn render_checkerboard(w: f32, h: f32, cell: f32) -> impl IntoElement {
    canvas(
        move |_bounds, _, _| {},
        move |bounds, _, window, _cx| {
            let cell = cell.max(4.0);
            let light: Hsla = gpui::rgb(0x3a3033).into();
            let dark: Hsla = gpui::rgb(0x282022).into();
            let cols = (w / cell).ceil() as usize;
            let rows = (h / cell).ceil() as usize;
            // Cap quad count on huge canvases by enlarging cell size
            let step = if cols * rows > 4096 { 2usize } else { 1usize };
            let eff_cell = cell * step as f32;
            let cols = (w / eff_cell).ceil() as usize;
            let rows = (h / eff_cell).ceil() as usize;
            for r in 0..rows {
                for c in 0..cols {
                    let color = if (r + c) % 2 == 0 { light } else { dark };
                    let x0 = bounds.origin.x + px(c as f32 * eff_cell);
                    let y0 = bounds.origin.y + px(r as f32 * eff_cell);
                    let cw = eff_cell.min(w - c as f32 * eff_cell).max(0.0);
                    let ch = eff_cell.min(h - r as f32 * eff_cell).max(0.0);
                    window.paint_quad(fill(Bounds::new(point(x0, y0), size(px(cw), px(ch))), color));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

/// Draw pixel grid & symmetry guide lines on top of the canvas.
fn render_grid_and_guides(
    img_w: u32,
    img_h: u32,
    stage_w: f32,
    stage_h: f32,
    grid_size: u32,
    sym_h: bool,
    sym_v: bool,
    hover: Option<(i32, i32)>,
) -> impl IntoElement {
    canvas(
        move |_bounds, _, _| {},
        move |bounds, _, window, _cx| {
            if img_w == 0 || img_h == 0 {
                return;
            }
            let px_w = stage_w / img_w as f32;
            let px_h = stage_h / img_h as f32;

            // Grid overlay (only draw 1px grid when zoomed enough to see pixels cleanly)
            let eff_grid = if grid_size == 1 && px_w < 4.0 {
                0
            } else {
                grid_size
            };
            if eff_grid > 0 {
                let minor: Hsla = gpui::rgba(0xf5e6d824).into();
                let major: Hsla = gpui::rgba(0xe5a58055).into();
                let mut x = eff_grid;
                while x < img_w {
                    let is_major = eff_grid == 1 && x % 8 == 0;
                    let lx = bounds.origin.x + px(x as f32 * px_w);
                    window.paint_quad(fill(
                        Bounds::new(point(lx, bounds.origin.y), size(px(1.0), px(stage_h))),
                        if is_major { major } else { minor },
                    ));
                    x += eff_grid;
                }
                let mut y = eff_grid;
                while y < img_h {
                    let is_major = eff_grid == 1 && y % 8 == 0;
                    let ly = bounds.origin.y + px(y as f32 * px_h);
                    window.paint_quad(fill(
                        Bounds::new(point(bounds.origin.x, ly), size(px(stage_w), px(1.0))),
                        if is_major { major } else { minor },
                    ));
                    y += eff_grid;
                }
            }

            // Symmetry center guides
            let guide: Hsla = gpui::rgba(0x91b4c7aa).into();
            if sym_h {
                let cx = bounds.origin.x + px(stage_w / 2.0);
                window.paint_quad(fill(
                    Bounds::new(point(cx, bounds.origin.y), size(px(1.5), px(stage_h))),
                    guide,
                ));
            }
            if sym_v {
                let cy = bounds.origin.y + px(stage_h / 2.0);
                window.paint_quad(fill(
                    Bounds::new(point(bounds.origin.x, cy), size(px(stage_w), px(1.5))),
                    guide,
                ));
            }

            // Hover pixel reticle
            if let Some((hx, hy)) = hover {
                if hx >= 0 && hy >= 0 && hx < img_w as i32 && hy < img_h as i32 && px_w >= 2.0 {
                    let rx = bounds.origin.x + px(hx as f32 * px_w);
                    let ry = bounds.origin.y + px(hy as f32 * px_h);
                    let c: Hsla = gpui::rgba(0xe5a580dd).into();
                    window.paint_quad(fill(Bounds::new(point(rx, ry), size(px(px_w), px(1.0))), c));
                    window.paint_quad(fill(
                        Bounds::new(point(rx, ry + px(px_h - 1.0)), size(px(px_w), px(1.0))),
                        c,
                    ));
                    window.paint_quad(fill(Bounds::new(point(rx, ry), size(px(1.0), px(px_h))), c));
                    window.paint_quad(fill(
                        Bounds::new(point(rx + px(px_w - 1.0), ry), size(px(1.0), px(px_h))),
                        c,
                    ));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn render_tiled_3x3(image: Arc<RenderImage>, stage_w: f32, stage_h: f32) -> impl IntoElement {
    div()
        .relative()
        .w(px(stage_w * 3.0))
        .h(px(stage_h * 3.0))
        .flex()
        .flex_col()
        .children((0..3).map(move |row| {
            let im = image.clone();
            div()
                .flex()
                .flex_row()
                .children((0..3).map(move |col| {
                    let is_center = row == 1 && col == 1;
                    div()
                        .relative()
                        .w(px(stage_w))
                        .h(px(stage_h))
                        .when(!is_center, |el| el.opacity(0.68))
                        .when(is_center, |el| {
                            el.border_1().border_color(theme::primary())
                        })
                        .child(img(im.clone()).w(px(stage_w)).h(px(stage_h)))
                }))
        }))
}

impl Render for CanvasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (
            has_image,
            image_path,
            mode,
            wipe,
            fit,
            original,
            preview,
            sprite_active,
            sprite_render,
            grid_size,
            tiled_preview,
            sym_h,
            sym_v,
            hover_px,
            checkerboard,
        ) = {
            let m = self.model.read(cx);
            (
                m.image.is_some(),
                m.image.as_ref().map(|i| i.path.clone()),
                m.view.mode.clone(),
                m.view.wipe,
                m.view.fit,
                m.original_image.clone(),
                m.preview_image.clone(),
                m.sprite.active && m.sprite.doc.is_some(),
                m.sprite_render.clone(),
                m.sprite.grid_size,
                m.sprite.tiled_preview,
                m.sprite.symmetry.horizontal,
                m.sprite.symmetry.vertical,
                m.sprite.hover_pixel,
                m.sprite.checkerboard,
            )
        };

        if image_path != self.last_image_path {
            self.last_image_path = image_path;
            self.pan = point(px(0.0), px(0.0));
        }
        if fit && !self.last_fit {
            self.pan = point(px(0.0), px(0.0));
        }
        self.last_fit = fit;

        if !has_image && !sprite_active {
            return div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .bg(theme::bg())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(28.0))
                        .py(px(22.0))
                        .bg(theme::surface())
                        .border_2()
                        .border_color(theme::border())
                        .shadow(theme::pixel_shadow())
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::fg())
                                .child("NO IMAGE OPEN"),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme::muted_fg())
                                .child("Open a photo/Aseprite file, drop one here, or click New Sprite."),
                        ),
                )
                .into_any_element();
        }

        let (scale, w, h) = self.current_scale(cx);
        let stage_w = (w as f64 * scale) as f32;
        let stage_h = (h as f64 * scale) as f32;
        let bounds_now = self.container_bounds.get();
        let (split_w, split_h) = if fit && w > 0 && h > 0 {
            let cw = f32::from(bounds_now.size.width) as f64;
            let ch = f32::from(bounds_now.size.height) as f64;
            let s = ((cw - 48.0) / 2.0 / w as f64)
                .min((ch - 56.0) / h as f64)
                .max(0.05);
            ((w as f64 * s) as f32, (h as f64 * s) as f32)
        } else {
            (stage_w, stage_h)
        };
        let processed = if sprite_active {
            sprite_render.clone()
        } else {
            preview.or_else(|| original.clone())
        };

        let bounds_cell = self.container_bounds.clone();
        let pan = self.pan;
        let show_hist = self.model.read(cx).show_histogram && !sprite_active;
        let hist = if show_hist {
            self.model.read(cx).histogram.clone()
        } else {
            None
        };

        div()
            .id("canvas-root")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(theme::bg())
            .when(!sprite_active, |el| el.cursor_grab())
            .when(sprite_active, |el| el.cursor_crosshair())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up(MouseButton::Right, cx.listener(Self::on_mouse_up))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_mouse_up))
            .on_scroll(cx.listener(Self::on_scroll))
            // Measure container bounds on every frame
            .child(
                canvas(
                    move |bounds, _window, _cx| {
                        bounds_cell.set(bounds);
                    },
                    |_bounds, _, _window, _cx| {},
                )
                .absolute()
                .inset_0(),
            )
            // Centered & panned stage
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .left(pan.x)
                            .top(pan.y)
                            .child(if sprite_active {
                                if tiled_preview {
                                    if let Some(im) = sprite_render.clone() {
                                        div()
                                            .relative()
                                            .when(checkerboard, |el| {
                                                el.child(render_checkerboard(
                                                    stage_w * 3.0,
                                                    stage_h * 3.0,
                                                    10.0,
                                                ))
                                            })
                                            .child(render_tiled_3x3(im, stage_w, stage_h))
                                            .into_any_element()
                                    } else {
                                        div().into_any_element()
                                    }
                                } else {
                                    div()
                                        .relative()
                                        .w(px(stage_w))
                                        .h(px(stage_h))
                                        .border_2()
                                        .border_color(theme::border())
                                        .shadow(theme::pixel_shadow())
                                        .when(checkerboard, |el| {
                                            el.child(render_checkerboard(stage_w, stage_h, 8.0))
                                        })
                                        .when_some(sprite_render, |el, im| {
                                            el.child(
                                                img(im)
                                                    .absolute()
                                                    .inset_0()
                                                    .w(px(stage_w))
                                                    .h(px(stage_h)),
                                            )
                                        })
                                        .child(render_grid_and_guides(
                                            w, h, stage_w, stage_h, grid_size, sym_h, sym_v,
                                            hover_px,
                                        ))
                                        .into_any_element()
                                }
                            } else if tiled_preview {
                                if let Some(im) = processed.clone() {
                                    div()
                                        .relative()
                                        .when(checkerboard, |el| {
                                            el.child(render_checkerboard(
                                                stage_w * 3.0,
                                                stage_h * 3.0,
                                                12.0,
                                            ))
                                        })
                                        .child(render_tiled_3x3(im, stage_w, stage_h))
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                }
                            } else if mode == "side_by_side" {
                                render_side_by_side(original, processed, split_w, split_h)
                                    .into_any_element()
                            } else {
                                self.render_single_stage(
                                    &mode,
                                    wipe,
                                    original,
                                    processed,
                                    stage_w,
                                    stage_h,
                                    checkerboard,
                                    grid_size,
                                    w,
                                    h,
                                    cx,
                                )
                                .into_any_element()
                            }),
                    ),
            )
            // Pixel coordinate readout badge in Sprite Editor mode
            .when(sprite_active, |el| {
                el.when_some(hover_px, |el, (hx, hy)| {
                    el.child(
                        div()
                            .absolute()
                            .left(px(12.0))
                            .bottom(px(10.0))
                            .px(px(8.0))
                            .py(px(3.0))
                            .bg(theme::surface())
                            .border_2()
                            .border_color(theme::border())
                            .text_size(px(10.0))
                            .text_color(theme::secondary())
                            .child(format!("X:{hx} Y:{hy}  {}%", (scale * 100.0).round() as i32)),
                    )
                })
            })
            // Optional live RGB/Luma histogram overlay
            .when_some(hist, |el, h| {
                el.child(
                    div()
                        .absolute()
                        .right(px(12.0))
                        .bottom(px(12.0))
                        .w(px(208.0))
                        .h(px(86.0))
                        .p(px(6.0))
                        .bg(theme::surface())
                        .border_2()
                        .border_color(theme::border())
                        .shadow(theme::pixel_shadow_sm())
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(theme::secondary())
                                .child("HISTOGRAM (RGB / LUMA)"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .items_end()
                                .gap(px(1.0))
                                .children((0..64).map(|i| {
                                    let lh = (h.l[i] * 52.0).round().max(1.0);
                                    let rh = (h.r[i] * 52.0).round();
                                    let gh = (h.g[i] * 52.0).round();
                                    let bh = (h.b[i] * 52.0).round();
                                    let bar_color = if rh >= gh && rh >= bh {
                                        gpui::rgba(0xff5577cc)
                                    } else if gh >= rh && gh >= bh {
                                        gpui::rgba(0x66ff99cc)
                                    } else {
                                        gpui::rgba(0x55ccffcc)
                                    };
                                    div().w(px(2.0)).h(px(lh)).bg(bar_color)
                                })),
                        ),
                )
            })
            .into_any_element()
    }
}

impl CanvasView {
    #[allow(clippy::too_many_arguments)]
    fn render_single_stage(
        &self,
        mode: &str,
        wipe: f64,
        original: Option<Arc<RenderImage>>,
        processed: Option<Arc<RenderImage>>,
        stage_w: f32,
        stage_h: f32,
        checkerboard: bool,
        grid_size: u32,
        img_w: u32,
        img_h: u32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let wipe_x = stage_w * wipe as f32;

        div()
            .relative()
            .w(px(stage_w))
            .h(px(stage_h))
            .when(checkerboard, |el| {
                el.child(render_checkerboard(stage_w, stage_h, 8.0))
            })
            .when(mode != "processed", |el| {
                el.when_some(original, |el, orig| {
                    el.child(img(orig).absolute().inset_0().w(px(stage_w)).h(px(stage_h)))
                })
            })
            .when(mode == "processed", |el| {
                el.when_some(processed.clone(), |el, proc_img| {
                    el.child(
                        img(proc_img)
                            .absolute()
                            .inset_0()
                            .w(px(stage_w))
                            .h(px(stage_h)),
                    )
                })
            })
            .when(mode == "wipe", |el| {
                el.when_some(processed, |el, proc_img| {
                    el.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .left(px(wipe_x))
                            .overflow_hidden()
                            .child(
                                img(proc_img)
                                    .absolute()
                                    .top_0()
                                    .right_0()
                                    .w(px(stage_w))
                                    .h(px(stage_h)),
                            ),
                    )
                })
                // Wipe divider line & handle
                .child(
                    div()
                        .id("wipe-handle")
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(wipe_x - 8.0))
                        .w(px(16.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_ew_resize()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _ev, _window, cx| {
                                cx.stop_propagation();
                                this.wiping = true;
                            }),
                        )
                        .child(div().w(px(2.0)).h_full().bg(theme::primary()))
                        .child(
                            div()
                                .absolute()
                                .w(px(12.0))
                                .h(px(28.0))
                                .bg(theme::primary())
                                .border_2()
                                .border_color(theme::shadow())
                                .shadow(theme::pixel_shadow_sm()),
                        ),
                )
            })
            .when(grid_size > 0, |el| {
                el.child(render_grid_and_guides(
                    img_w, img_h, stage_w, stage_h, grid_size, false, false, None,
                ))
            })
    }
}

fn render_side_by_side(
    original: Option<Arc<RenderImage>>,
    processed: Option<Arc<RenderImage>>,
    frame_w: f32,
    frame_h: f32,
) -> impl IntoElement {
    let half_w = frame_w.max(32.0);
    let half_h = frame_h.max(32.0);

    div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(16.0))
        .child(frame_box("Original", original, half_w, half_h))
        .child(frame_box("Processed", processed, half_w, half_h))
}

fn frame_box(
    label: &'static str,
    image: Option<Arc<RenderImage>>,
    w: f32,
    h: f32,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .w(px(w))
                .h(px(h))
                .bg(theme::surface())
                .border_2()
                .border_color(theme::border())
                .shadow(theme::pixel_shadow())
                .when_some(image, |el, im| el.child(img(im).w(px(w)).h(px(h)))),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(theme::secondary())
                .child(label),
        )
}
