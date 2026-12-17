//! The top toolbar: file actions, undo/redo, comparison mode, zoom, quality, focus.

use crate::actions::{
    ExportImage, OpenImage, Redo, SavePreset, ToggleFocus, Undo, ViewOriginal, ViewProcessed,
    ViewSplit, ViewWipe, ZoomActual, ZoomFit, ZoomIn, ZoomOut,
};
use crate::state::StudioModel;
use crate::theme;
use gpui::{div, prelude::*, px, App, Entity, SharedString, Window};

fn toolbar_btn(
    id: &'static str,
    label: &'static str,
    disabled: bool,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.0))
        .px(px(9.0))
        .rounded(px(5.0))
        .text_size(px(12.0))
        .font_weight(gpui::FontWeight::MEDIUM)
        .bg(if active {
            theme::accent()
        } else {
            gpui::rgba(0x00000000)
        })
        .text_color(if disabled {
            theme::muted_fg_dim()
        } else if active {
            theme::fg()
        } else {
            theme::muted_fg()
        })
        .when(!disabled, |el| {
            el.cursor_pointer()
                .hover(|s| s.bg(theme::accent()).text_color(theme::fg()))
                .on_click(move |_ev, window, cx| on_click(window, cx))
        })
        .child(label)
}

fn separator() -> impl IntoElement {
    div().w(px(1.0)).h(px(20.0)).bg(theme::border())
}

pub fn render_toolbar(model: &Entity<StudioModel>, cx: &App) -> impl IntoElement {
    let m = model.read(cx);
    let has_image = m.image.is_some();
    let can_undo = !m.past.is_empty();
    let can_redo = !m.future.is_empty();
    let mode = m.view.mode.clone();
    let focus = m.view.focus;
    let zoom_pct = ((if m.view.fit { 1.0 } else { m.view.zoom }) * 100.0).round() as i32;
    let max_size = m.settings.preview_max_size;

    let model_for_quality = model.clone();

    div()
        .flex()
        .h(px(46.0))
        .w_full()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.0))
        .px(px(12.0))
        .bg(theme::card())
        .border_b_1()
        .border_color(theme::border())
        // Brand
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .pr(px(4.0))
                .child(
                    div()
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded(px(2.0))
                        .bg(theme::primary()),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme::fg())
                        .child("Cyberpunk Studio"),
                ),
        )
        .child(separator())
        // File actions
        .child(toolbar_btn("tb-open", "Open", false, false, |window, cx| {
            window.dispatch_action(Box::new(OpenImage), cx);
        }))
        .child(toolbar_btn(
            "tb-export",
            "Export",
            !has_image,
            false,
            |window, cx| {
                window.dispatch_action(Box::new(ExportImage), cx);
            },
        ))
        .child(toolbar_btn(
            "tb-save-preset",
            "Save preset",
            !has_image,
            false,
            |window, cx| {
                window.dispatch_action(Box::new(SavePreset), cx);
            },
        ))
        .child(separator())
        // Undo / Redo
        .child(toolbar_btn(
            "tb-undo",
            "Undo",
            !can_undo,
            false,
            |window, cx| {
                window.dispatch_action(Box::new(Undo), cx);
            },
        ))
        .child(toolbar_btn(
            "tb-redo",
            "Redo",
            !can_redo,
            false,
            |window, cx| {
                window.dispatch_action(Box::new(Redo), cx);
            },
        ))
        .child(separator())
        // View modes
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .p(px(2.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(theme::border())
                .child(toolbar_btn(
                    "mode-wipe",
                    "Wipe",
                    false,
                    mode == "wipe",
                    |window, cx| {
                        window.dispatch_action(Box::new(ViewWipe), cx);
                    },
                ))
                .child(toolbar_btn(
                    "mode-split",
                    "Split",
                    false,
                    mode == "side_by_side",
                    |window, cx| {
                        window.dispatch_action(Box::new(ViewSplit), cx);
                    },
                ))
                .child(toolbar_btn(
                    "mode-processed",
                    "Processed",
                    false,
                    mode == "processed",
                    |window, cx| {
                        window.dispatch_action(Box::new(ViewProcessed), cx);
                    },
                ))
                .child(toolbar_btn(
                    "mode-original",
                    "Original",
                    false,
                    mode == "original",
                    |window, cx| {
                        window.dispatch_action(Box::new(ViewOriginal), cx);
                    },
                )),
        )
        .child(separator())
        // Zoom controls
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(toolbar_btn(
                    "zoom-out",
                    "-",
                    false,
                    false,
                    |window, cx| {
                        window.dispatch_action(Box::new(ZoomOut), cx);
                    },
                ))
                .child(
                    div()
                        .id("zoom-fit")
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(48.0))
                        .h(px(28.0))
                        .rounded(px(5.0))
                        .text_size(px(12.0))
                        .text_color(theme::muted_fg())
                        .cursor_pointer()
                        .hover(|s| s.bg(theme::accent()).text_color(theme::fg()))
                        .on_click(|_ev, window, cx| {
                            window.dispatch_action(Box::new(ZoomFit), cx);
                        })
                        .child(format!("{zoom_pct}%")),
                )
                .child(toolbar_btn(
                    "zoom-in",
                    "+",
                    false,
                    false,
                    |window, cx| {
                        window.dispatch_action(Box::new(ZoomIn), cx);
                    },
                ))
                .child(toolbar_btn(
                    "zoom-100",
                    "1:1",
                    false,
                    false,
                    |window, cx| {
                        window.dispatch_action(Box::new(ZoomActual), cx);
                    },
                )),
        )
        .child(div().flex_1())
        // Preview quality
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .p(px(2.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(theme::border())
                .child(quality_btn(
                    "q-fast",
                    "Fast",
                    max_size <= 768,
                    768,
                    model_for_quality.clone(),
                ))
                .child(quality_btn(
                    "q-bal",
                    "Balanced",
                    max_size > 768 && max_size <= 1152,
                    1024,
                    model_for_quality.clone(),
                ))
                .child(quality_btn(
                    "q-acc",
                    "Accurate",
                    max_size > 1152,
                    2048,
                    model_for_quality,
                )),
        )
        .child(separator())
        // Focus mode
        .child(toolbar_btn(
            "tb-focus",
            "Focus",
            false,
            focus,
            |window, cx| {
                window.dispatch_action(Box::new(ToggleFocus), cx);
            },
        ))
}

fn quality_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    size: u32,
    model: Entity<StudioModel>,
) -> impl IntoElement {
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .justify_center()
        .h(px(24.0))
        .px(px(8.0))
        .rounded(px(4.0))
        .text_size(px(11.0))
        .bg(if active {
            theme::accent()
        } else {
            gpui::rgba(0x00000000)
        })
        .text_color(if active {
            theme::fg()
        } else {
            theme::muted_fg()
        })
        .cursor_pointer()
        .hover(|s| s.bg(theme::accent()).text_color(theme::fg()))
        .on_click(move |_ev, _window, cx| {
            model.update(cx, |m, cx| m.set_preview_max_size(size, cx));
        })
        .child(label)
}
