//! The canvas: image display with comparison modes (wipe, split, processed, original),
//! zoom-around-cursor, and pan.

use crate::state::StudioModel;
use crate::theme;
use gpui::{
    canvas, div, img, point, prelude::*, px, Bounds, Context, Entity, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, RenderImage, ScrollEvent, Window,
};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

pub struct CanvasView {
    model: Entity<StudioModel>,
    pan: Point<Pixels>,
    last_image_path: Option<String>,
    last_fit: bool,
    dragging_pan: Option<(Point<Pixels>, Point<Pixels>)>,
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
            wiping: false,
            container_bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }

    fn current_scale(&self, cx: &gpui::App) -> (f64, u32, u32) {
        let m = self.model.read(cx);
        let (w, h) = m.image.as_ref().map(|i| (i.width, i.height)).unwrap_or((0, 0));
        let bounds = self.container_bounds.get();
        let cw = f32::from(bounds.size.width) as f64;
        let ch = f32::from(bounds.size.height) as f64;
        let fit_scale = if w > 0 && h > 0 && cw > 0.0 && ch > 0.0 {
            (cw / w as f64).min(ch / h as f64) * 0.94
        } else {
            1.0
        };
        let scale = if m.view.fit { fit_scale } else { m.view.zoom };
        (scale, w, h)
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left && event.button != MouseButton::Middle {
            return;
        }
        if event.button == MouseButton::Left && self.model.read(cx).eyedropper {
            let (scale, w, h) = self.current_scale(cx);
            if w > 0 && h > 0 {
                let stage_w = (w as f64 * scale) as f32;
                let stage_h = (h as f64 * scale) as f32;
                let bounds = self.container_bounds.get();
                let left = bounds.origin.x + bounds.size.width / 2.0 + self.pan.x - px(stage_w / 2.0);
                let top = bounds.origin.y + bounds.size.height / 2.0 + self.pan.y - px(stage_h / 2.0);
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

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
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

    fn on_mouse_up(&mut self, _event: &MouseUpEvent, _window: &mut Window, _cx: &mut Context<Self>) {
        self.dragging_pan = None;
        self.wiping = false;
    }

    fn on_scroll(
        &mut self,
        event: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let delta = event.delta.pixel_delta(px(24.0));
        let dy = f32::from(delta.y);
        if dy.abs() < f32::EPSILON {
            return;
        }
        let (scale, w, _h) = self.current_scale(cx);
        if w == 0 {
            return;
        }
        let factor = if dy > 0.0 { 1.1 } else { 1.0 / 1.1 };
        let next = (scale * factor).clamp(0.1, 8.0);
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
        let (has_image, image_path, mode, wipe, fit, original, preview) = {
            let m = self.model.read(cx);
            (
                m.image.is_some(),
                m.image.as_ref().map(|i| i.path.clone()),
                m.view.mode.clone(),
                m.view.wipe,
                m.view.fit,
                m.original_image.clone(),
                m.preview_image.clone(),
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

        if !has_image {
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
                                .child("Open a photo or drop one here to start grading."),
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
            let s = ((cw - 48.0) / 2.0 / w as f64).min((ch - 56.0) / h as f64).max(0.05);
            ((w as f64 * s) as f32, (h as f64 * s) as f32)
        } else {
            (stage_w, stage_h)
        };
        let processed = preview.or_else(|| original.clone());

        let bounds_cell = self.container_bounds.clone();
        let pan = self.pan;
        let show_hist = self.model.read(cx).show_histogram;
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
            .cursor_grab()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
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
                            .child(if mode == "side_by_side" {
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
                                    cx,
                                )
                                .into_any_element()
                            }),
                    ),
            )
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
                                    div()
                                        .w(px(2.0))
                                        .h(px(lh))
                                        .bg(bar_color)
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
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let wipe_x = stage_w * wipe as f32;

        div()
            .relative()
            .w(px(stage_w))
            .h(px(stage_h))
            .when(mode != "processed", |el| {
                el.when_some(original, |el, orig| {
                    el.child(img(orig).absolute().inset_0().w(px(stage_w)).h(px(stage_h)))
                })
            })
            .when(mode == "processed", |el| {
                el.when_some(processed.clone(), |el, proc_img| {
                    el.child(img(proc_img).absolute().inset_0().w(px(stage_w)).h(px(stage_h)))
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
                        .child(
                            div()
                                .w(px(2.0))
                                .h_full()
                                .bg(theme::primary()),
                        )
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
