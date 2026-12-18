//! Bottom Animation Timeline bar: frames, durations, play/pause, onion skinning, and tags.

use crate::state::StudioModel;
use crate::theme;
use gpui::{div, prelude::*, px, App, Entity, SharedString, Window};

fn tl_btn(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(24.0))
        .px(px(7.0))
        .border_2()
        .border_color(if active {
            theme::primary()
        } else {
            theme::border_subtle()
        })
        .bg(if active {
            theme::primary()
        } else {
            theme::card_muted()
        })
        .text_size(px(10.0))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(if active {
            theme::primary_fg()
        } else {
            theme::fg()
        })
        .cursor_pointer()
        .hover(|s| {
            if active {
                s.bg(theme::primary_hover())
            } else {
                s.bg(theme::accent()).border_color(theme::primary())
            }
        })
        .on_click(move |_ev, w, cx| on_click(w, cx))
        .child(label.into())
}

pub fn render_timeline(model: &Entity<StudioModel>, cx: &App) -> impl IntoElement {
    let m = model.read(cx);
    let Some(doc) = &m.sprite.doc else {
        return div().into_any_element();
    };
    let playing = m.sprite.playing;
    let onion = m.sprite.onion_skin;
    let active = doc.active_frame;
    let frames: Vec<(usize, u32)> = doc
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| (i, f.duration_ms))
        .collect();
    let tags: Vec<(usize, String, usize, usize)> = doc
        .tags
        .iter()
        .enumerate()
        .map(|(i, t)| (i, t.name.clone(), t.from_frame, t.to_frame))
        .collect();

    div()
        .id("animation-timeline")
        .flex()
        .flex_col()
        .w_full()
        .flex_shrink_0()
        .bg(theme::surface())
        .border_t_2()
        .border_color(theme::border())
        .px(px(10.0))
        .py(px(6.0))
        .gap(px(5.0))
        // Row 1: controls + frame strip
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(theme::secondary())
                        .child("TIMELINE"),
                )
                .child({
                    let mdl = model.clone();
                    tl_btn("tl-play", if playing { "Pause" } else { "Play" }, playing, move |_, cx| {
                        mdl.update(cx, |m, cx| m.toggle_sprite_playback(cx));
                    })
                })
                .child({
                    let mdl = model.clone();
                    tl_btn("tl-onion", "Onion", onion, move |_, cx| {
                        mdl.update(cx, |m, cx| {
                            m.sprite.onion_skin = !m.sprite.onion_skin;
                            m.refresh_sprite_render(cx);
                        });
                    })
                })
                .child({
                    let mdl = model.clone();
                    tl_btn("tl-add", "+Frame", false, move |_, cx| {
                        mdl.update(cx, |m, cx| {
                            m.sprite.push_undo();
                            if let Some(d) = m.sprite.doc.as_mut() {
                                d.add_frame(false);
                            }
                            m.refresh_sprite_render(cx);
                        });
                    })
                })
                .child({
                    let mdl = model.clone();
                    tl_btn("tl-dup", "Dup", false, move |_, cx| {
                        mdl.update(cx, |m, cx| {
                            m.sprite.push_undo();
                            if let Some(d) = m.sprite.doc.as_mut() {
                                d.add_frame(true);
                            }
                            m.refresh_sprite_render(cx);
                        });
                    })
                })
                .child({
                    let mdl = model.clone();
                    tl_btn("tl-del", "Del", false, move |_, cx| {
                        mdl.update(cx, |m, cx| {
                            m.sprite.push_undo();
                            if let Some(d) = m.sprite.doc.as_mut() {
                                d.delete_frame(d.active_frame);
                            }
                            m.refresh_sprite_render(cx);
                        });
                    })
                })
                .child({
                    let mdl = model.clone();
                    tl_btn("tl-tag", "+Tag", false, move |_, cx| {
                        mdl.update(cx, |m, cx| {
                            let n = m
                                .sprite
                                .doc
                                .as_ref()
                                .map(|d| d.tags.len() + 1)
                                .unwrap_or(1);
                            m.sprite.add_tag_for_active(format!("clip_{n}"));
                            cx.notify();
                        });
                    })
                })
                // Frame pills
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.0))
                        .children(frames.into_iter().map(|(i, ms)| {
                            let is_act = i == active;
                            let mdl_sel = model.clone();
                            let mdl_ms = model.clone();
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.0))
                                .child(tl_btn(
                                    format!("frame-{i}"),
                                    format!("F{} ({ms}ms)", i + 1),
                                    is_act,
                                    move |_, cx| {
                                        mdl_sel.update(cx, |m, cx| {
                                            if let Some(d) = m.sprite.doc.as_mut() {
                                                d.active_frame = i;
                                            }
                                            m.refresh_sprite_render(cx);
                                        });
                                    },
                                ))
                                .when(is_act, |el| {
                                    el.child(tl_btn(
                                        format!("fms-{i}"),
                                        "ms",
                                        false,
                                        move |_, cx| {
                                            mdl_ms.update(cx, |m, cx| {
                                                if let Some(d) = m.sprite.doc.as_mut() {
                                                    if let Some(fd) = d.frames.get_mut(i) {
                                                        fd.duration_ms = match fd.duration_ms {
                                                            50 => 80,
                                                            80 => 100,
                                                            100 => 150,
                                                            150 => 200,
                                                            200 => 300,
                                                            _ => 50,
                                                        };
                                                    }
                                                }
                                                cx.notify();
                                            });
                                        },
                                    ))
                                })
                        })),
                ),
        )
        // Row 2: animation tags (when any exist)
        .when(!tags.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(9.0))
                            .text_color(theme::muted_fg())
                            .child("TAGS:"),
                    )
                    .children(tags.into_iter().map(|(ti, name, from, to)| {
                        let mdl = model.clone();
                        tl_btn(
                            format!("tag-rm-{ti}"),
                            format!("{name} [{}-{}] x", from + 1, to + 1),
                            false,
                            move |_, cx| {
                                mdl.update(cx, |m, cx| {
                                    if let Some(d) = m.sprite.doc.as_mut() {
                                        if ti < d.tags.len() {
                                            d.tags.remove(ti);
                                        }
                                    }
                                    cx.notify();
                                });
                            },
                        )
                    })),
            )
        })
        .into_any_element()
}
