//! The status bar: workspace status, image dimensions, zoom, and render time.

use crate::state::StudioModel;
use crate::theme;
use gpui::{div, prelude::*, px, App, Entity};

pub fn render_status_bar(model: &Entity<StudioModel>, cx: &App) -> impl IntoElement {
    let m = model.read(cx);
    let zoom_pct = ((if m.view.fit { 1.0 } else { m.view.zoom }) * 100.0).round() as i32;

    div()
        .flex()
        .h(px(30.0))
        .w_full()
        .flex_shrink_0()
        .items_center()
        .gap(px(16.0))
        .px(px(12.0))
        .bg(theme::surface())
        .border_t_2()
        .border_color(theme::border())
        .text_size(px(11.0))
        .text_color(theme::muted_fg())
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(8.0))
                .when(m.rendering, |el| {
                    el.child(div().w(px(8.0)).h(px(8.0)).bg(theme::primary()))
                })
                .child(div().truncate().child(m.status.clone())),
        )
        .when_some(m.image.as_ref(), |el, img| {
            el.child(
                div()
                    .text_color(theme::secondary())
                    .child(format!("{} × {}", img.width, img.height)),
            )
            .child(div().text_color(theme::fg()).child(format!("{zoom_pct}%")))
            .when(m.preview_duration_ms > 0, |el| {
                el.child(
                    div()
                        .text_color(theme::info())
                        .child(format!("{} ms", m.preview_duration_ms)),
                )
            })
        })
}
