//! The status bar: workspace status, image dimensions, zoom, and render time.

use crate::state::StudioModel;
use crate::theme;
use gpui::{div, prelude::*, px, App, Entity};

pub fn render_status_bar(model: &Entity<StudioModel>, cx: &App) -> impl IntoElement {
    let m = model.read(cx);
    let zoom_pct = ((if m.view.fit { 1.0 } else { m.view.zoom }) * 100.0).round() as i32;

    div()
        .flex()
        .h(px(28.0))
        .w_full()
        .flex_shrink_0()
        .items_center()
        .gap(px(16.0))
        .px(px(12.0))
        .bg(theme::card_muted())
        .border_t_1()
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
                    el.child(
                        div()
                            .w(px(6.0))
                            .h(px(6.0))
                            .rounded(px(3.0))
                            .bg(theme::primary()),
                    )
                })
                .child(div().truncate().child(m.status.clone())),
        )
        .when_some(m.image.as_ref(), |el, img| {
            el.child(div().child(format!("{} × {}", img.width, img.height)))
                .child(div().child(format!("{zoom_pct}%")))
                .when(m.preview_duration_ms > 0, |el| {
                    el.child(div().child(format!("{} ms", m.preview_duration_ms)))
                })
        })
}
