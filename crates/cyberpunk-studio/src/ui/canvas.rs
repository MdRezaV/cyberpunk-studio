//! The canvas: FX comparison modes (wipe, split, processed, original),
//! zoom-around-cursor up to 64x, pan, transparency checkerboard, configurable
//! pixel/tile grid, 3x3 seamless tiled preview, symmetry guides, and direct
//! interactive pixel drawing in Sprite Editor mode.

use crate::state::StudioModel;
use crate::theme;
use super::viewport::{Viewport,guides};
use gpui::{
    canvas, div, img, point, prelude::*, px, Bounds, Context, Entity,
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
    recenter: u64,
    viewport: Rc<Viewport>,
    hover: Option<(i32,i32)>,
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
            recenter: 0,
            viewport: Viewport::new(),
            hover: None,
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

    pub fn current_scale(&self, cx: &gpui::App) -> (f64, u32, u32) {
        let m = self.model.read(cx);
        let (w, h) = self.current_dims(cx);
        let bounds = self.container_bounds.get();
        let cw = f32::from(bounds.size.width) as f64;
        let ch = f32::from(bounds.size.height) as f64;
        let fit_scale = if w > 0 && h > 0 && cw > 0.0 && ch > 0.0 {
            let factor = if m.sprite.tiled_preview { 0.30 } else { 0.90 };
            let fit = ((cw / w as f64).min(ch / h as f64) * factor).min(MAX_ZOOM);
            if m.sprite.active && fit >= 4. { fit.floor() }
            else if !m.sprite.active && m.view.mode == "side_by_side" && !m.sprite.tiled_preview {
                ((cw-48.).max(1.)/2./w as f64).min((ch-56.).max(1.)/h as f64).min(MAX_ZOOM)
            } else { fit }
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
        let x = ((f32::from(pos.x - left.round()) as f64) / scale).floor() as i32;
        let y = ((f32::from(pos.y - top.round()) as f64) / scale).floor() as i32;
        if self.drawing_button.is_some() {
            return Some((x.clamp(0,w as i32-1), y.clamp(0,h as i32-1)));
        }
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
        if self.drawing_button.is_some() {return;}
        if event.button == MouseButton::Middle {
            self.dragging_pan = Some((event.position, self.pan));
            return;
        }

        let sprite_active = self.model.read(cx).sprite.active;
        if sprite_active && (event.button == MouseButton::Left || event.button == MouseButton::Right)
        {
            if let Some((px_x, px_y)) = self.screen_to_pixel(event.position, cx) {
                let is_right = event.button == MouseButton::Right;
                self.hover = Some((px_x,px_y));
                let started = self.model.update(cx, |m, cx| {
                    use cyberpunk_engine::Tool;
                    if m.sprite.playing { m.stop_playback(); cx.notify(); }
                    if !event.modifiers.alt && !m.sprite.can_paint() && !matches!(m.sprite.tool,Tool::Marquee|Tool::Lasso|Tool::Eyedropper) {
                        m.status = "Unlock or show the layer to draw".into();
                        cx.notify();
                        return false;
                    }
                    if event.modifiers.alt {
                        let tool = m.sprite.tool;
                        m.sprite.tool = Tool::Eyedropper;
                        m.sprite.begin_stroke(px_x, px_y, is_right);
                        m.sprite.tool = tool;
                    } else {
                        m.sprite.begin_stroke(px_x, px_y, is_right);
                    }
                    if m.sprite.stroke_snapshot.is_some() {
                        m.invalidate_sprite();
                        true
                    } else {
                        cx.notify();
                        false
                    }
                });
                self.drawing_button = started.then_some(is_right);
                cx.notify();
                return;
            }
        }

        if event.button != MouseButton::Left {
            return;
        }
        if !sprite_active && self.model.read(cx).eyedropper {
            let (scale, w, h) = self.current_scale(cx);
            if w > 0 && h > 0 {
                let stage_w = (w as f64 * scale) as f32;
                let stage_h = (h as f64 * scale) as f32;
                let bounds = self.container_bounds.get();
                let m=self.model.read(cx);
                let dx=f32::from(event.position.x-bounds.center().x-self.pan.x);
                let dy=f32::from(event.position.y-bounds.center().y-self.pan.y);
                let split=m.view.mode=="side_by_side" && !m.sprite.tiled_preview;
                let mut u=if split {
                    if dx<0. {1.+(dx+8.)/stage_w} else {(dx-8.)/stage_w}
                } else {dx/stage_w+0.5};
                let mut v=(dy+if split {12.}else{0.})/stage_h+0.5;
                if m.sprite.tiled_preview && (-1.0..2.).contains(&u) && (-1.0..2.).contains(&v) {
                    u=u.rem_euclid(1.);
                    v=v.rem_euclid(1.);
                }
                let original=!m.sprite.tiled_preview && (m.view.mode=="original" || (m.view.mode=="wipe" && u<m.view.wipe as f32) || (split && dx<0.));
                if (0.0..1.).contains(&u) && (0.0..1.).contains(&v) {
                    self.model.update(cx, |m, cx| m.pick_color_at(u,v,original,cx));
                }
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
        if self.model.read(cx).sprite.active && self.dragging_pan.is_none() {
            let hover = self.screen_to_pixel(event.position, cx);
            if self.hover == hover { return; }
            self.hover = hover;
            if let (Some(is_right),Some((x,y))) = (self.drawing_button, hover) {
                self.model.update(cx, |m, _| {
                    m.sprite.continue_stroke(x,y,is_right);
                    m.invalidate_sprite();
                });
            }
            cx.notify();
            return;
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
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(right) = self.drawing_button {
            if event.button != if right {MouseButton::Right} else {MouseButton::Left} {return;}
            let endpoint = self.screen_to_pixel(event.position,cx);
            self.drawing_button = None;
            self.hover = self.screen_to_pixel(event.position,cx);
            self.model.update(cx, |m, cx| {
                if let Some((x,y)) = endpoint {
                    m.sprite.continue_stroke(x,y,right);
                }
                m.sprite.end_stroke();
                m.refresh_sprite_render(cx);
            });
        }
        self.dragging_pan = None;
        self.wiping = false;
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.drawing_button.is_some() {return;}
        self.hover = None;
        let delta = event.delta.pixel_delta(px(24.0));
        let dy = f32::from(delta.y);
        if dy.abs() < f32::EPSILON {
            return;
        }
        let (scale, w, _h) = self.current_scale(cx);
        if w == 0 {
            return;
        }
        let factor = 1.2_f64.powf((dy as f64 / 24.).clamp(-2.,2.));
        let next = (scale * factor).clamp(0.001, MAX_ZOOM);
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

impl Render for CanvasView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (
            has_image,
            image_path,
            mode,
            wipe,
            original,
            preview,
            sprite_active,

            grid_size,
            tiled_preview,

            checkerboard,
        ) = {
            let m = self.model.read(cx);
            (
                m.image.is_some(),
                m.image.as_ref().map(|i| i.path.clone()),
                m.view.mode.clone(),
                m.view.wipe,
                m.original_image.clone(),
                m.preview_image.clone(),
                m.sprite.active && m.sprite.doc.is_some(),

                m.sprite.grid_size,
                m.sprite.tiled_preview,

                m.sprite.checkerboard,
            )
        };

        if image_path != self.last_image_path {
            self.last_image_path = image_path;
            self.pan = point(px(0.0), px(0.0));
        }
        let m = self.model.read(cx);
        if self.recenter != m.recenter {
            self.recenter = m.recenter;
            self.pan = Default::default();
            self.hover = None;
        }
        if m.sprite.stroke_snapshot.is_none() { self.drawing_button = None; }
        let bounds_cell = self.container_bounds.clone();
        let entity = cx.entity_id();
        let measure = canvas(move |bounds, window, _| {
            if bounds_cell.replace(bounds) != bounds {
                window.on_next_frame(move|_,cx|cx.notify(entity));
            }
        }, |_,_,_,_| {}).absolute().inset_0();
        if !has_image && !sprite_active {
            return div().relative().size_full().overflow_hidden()
                .child(measure).child(self.viewport.pattern(false))
                .child(welcome(&self.model, m.sprite.doc.is_some()))
                .into_any_element();
        }
        let hover_px = self.hover;
        let (scale, w, h) = self.current_scale(cx);
        let stage_w = (w as f64 * scale) as f32;
        let stage_h = (h as f64 * scale) as f32;
        let processed = preview.or_else(|| original.clone());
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
            .child(self.viewport.pattern(false))
            .when(!sprite_active && !m.eyedropper, |el| el.cursor_grab())
            .when(sprite_active || m.eyedropper, |el| el.cursor_crosshair())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up(MouseButton::Right, cx.listener(Self::on_mouse_up))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Right, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Middle, cx.listener(Self::on_mouse_up))
            .on_hover(cx.listener(|this, inside: &bool, _, cx| {
                if !*inside && this.hover.take().is_some() { cx.notify(); }
            }))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(measure)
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
                            .flex_shrink_0()
                            .left(pan.x)
                            .top(pan.y)
                            .child(if sprite_active || tiled_preview {
                                let n = if tiled_preview { 3 } else { 1 };
                                let mut stage = div().relative().w(px(stage_w*n as f32)).h(px(stage_h*n as f32))
                                    .bg(theme::input_bg()).shadow(theme::pixel_shadow())
                                    .when(checkerboard, |el| el.child(self.viewport.pattern(true)));
                                for i in 0..n*n {
                                    let center = i == n*n/2;
                                    let tile = div().absolute().left(px(stage_w*(i%n) as f32)).top(px(stage_h*(i/n) as f32))
                                        .w(px(stage_w)).h(px(stage_h))
                                        .when(!center, |el| el.opacity(0.52));
                                    let tile = if sprite_active {
                                        tile.child(self.viewport.pixels(&self.model,i))
                                    } else {
                                        tile.when_some(processed.clone(), |el,im| el.child(img(im).size_full()))
                                    };
                                    stage = stage.child(tile.when(center, |el| el.child(guides(&self.model,w,h,hover_px))));
                                }
                                stage.into_any_element()
                            } else if mode == "side_by_side" {
                                render_side_by_side(original, processed, stage_w, stage_h)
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
                            .text_size(px(13.0))
                            .text_color(theme::secondary())
                            .child(format!("X {hx}   Y {hy}")),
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
                                .text_size(px(12.0))
                                .text_color(theme::secondary())
                                .child("Histogram   RGB / Luma"),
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
                el.child(self.viewport.pattern(true))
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
                el.child(guides(&self.model, img_w, img_h, None))
            })
    }
}

fn render_side_by_side(
    original: Option<Arc<RenderImage>>,
    processed: Option<Arc<RenderImage>>,
    frame_w: f32,
    frame_h: f32,
) -> impl IntoElement {
    let half_w = frame_w.max(1.0);
    let half_h = frame_h.max(1.0);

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

fn welcome(model: &Entity<StudioModel>, has_sprite:bool) -> impl IntoElement {
    use super::controls::{button,icon,primary,Icon};
    use crate::actions::{OpenImage,NewSprite,ToggleSpriteMode};
    let model = model.clone();
    div().flex().flex_col().items_center().justify_center().size_full()
        .child(img(theme::welcome_art()).w(px(330.)).h(px(195.)).flex_shrink_0())
        .child(div().mt(px(14.)).text_size(px(26.)).child("Start creating"))
        .child(div().mt(px(4.)).text_color(theme::muted_fg()).text_size(px(15.)).child("Drop an image or Aseprite file here"))
        .child(div().mt(px(24.)).flex().items_center().gap(px(12.))
            .child(primary("welcome-open").h(px(40.)).px(px(17.)).text_size(px(15.))
                .child(icon(Icon::Open,theme::primary_fg())).child("Open file")
                .on_click(|_,w,cx|w.dispatch_action(Box::new(OpenImage),cx)))
            .child(button("welcome-new",false).h(px(40.)).px(px(17.)).text_size(px(15.)).border_1().border_color(theme::border())
                .child(icon(Icon::New,theme::primary())).child("New sprite")
                .on_click(|_,w,cx|w.dispatch_action(Box::new(NewSprite),cx))))
        .child(div().id("example").mt(px(18.)).cursor_pointer().text_color(theme::primary()).hover(|s|s.text_color(theme::fg()))
            .on_click(move|_,w,cx|{
                if has_sprite { w.dispatch_action(Box::new(ToggleSpriteMode),cx); return; }
                model.update(cx,|m,cx|{
                    let art = theme::mascot();
                    let mut palette = cyberpunk_engine::Palette::new("Byte",vec![]);
                    for p in art.pixels() {
                        if p[3]>0 && !palette.colors.contains(&p.0) {palette.add_color(p.0);}
                    }
                    palette.colors.sort_by_key(|[r,g,b,_]|*r as u32 + *g as u32 + *b as u32);
                    m.sprite.from_rgba(art,"Byte");
                    m.sprite.doc.as_mut().unwrap().palette=palette;
                    m.sprite.grid_size=0;
                    m.status="Editing the example sprite".into();
                    m.set_zoom(true,1.,cx);
                    m.refresh_sprite_render(cx);
                });
            })
            .child(if has_sprite {"Return to your sprite"} else {"Edit this example sprite"}))
}
