//! Pixel-art editor UI panels: Tool Strip, Layers Stack, and Palette Manager.

use crate::state::StudioModel;
use crate::theme;
use cyberpunk_engine::palette::Palette;
use cyberpunk_engine::tools::Tool;
use gpui::{div, prelude::*, px, rgb, App, Entity, MouseButton, SharedString, Window};

fn chip_btn(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .px(px(6.0))
        .py(px(3.0))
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
        .font_weight(if active {
            gpui::FontWeight::BOLD
        } else {
            gpui::FontWeight::MEDIUM
        })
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

fn rgba_to_hex_u32(c: [u8; 4]) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32)
}

/// Left vertical tool strip shown in Sprite Editor mode.
pub fn render_tool_strip(model: &Entity<StudioModel>, cx: &App) -> impl IntoElement {
    let m = model.read(cx);
    let active_tool = m.sprite.tool;
    let brush = m.sprite.brush_size;
    let pp = m.sprite.pixel_perfect;
    let contig = m.sprite.contiguous;
    let sym = m.sprite.symmetry;
    let shade_dark = m.sprite.shade_darken;
    let apply_fx = m.sprite.apply_fx_to_sprite;
    let fg = m.sprite.fg_color;
    let bg = m.sprite.bg_color;

    let tools = [
        Tool::Pencil,
        Tool::Eraser,
        Tool::Fill,
        Tool::Line,
        Tool::Rect,
        Tool::FilledRect,
        Tool::Ellipse,
        Tool::FilledEllipse,
        Tool::DitherBrush,
        Tool::ShadeBrush,
        Tool::Marquee,
        Tool::Lasso,
        Tool::Move,
        Tool::Eyedropper,
    ];

    div()
        .id("tool-strip")
        .flex()
        .flex_col()
        .w(px(74.0))
        .h_full()
        .flex_shrink_0()
        .p(px(6.0))
        .gap(px(4.0))
        .bg(theme::surface())
        .border_r_2()
        .border_color(theme::border())
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(9.0))
                .text_color(theme::secondary())
                .child("TOOLS"),
        )
        .children(tools.into_iter().map(|t| {
            let mdl = model.clone();
            chip_btn(format!("tool-{}", t.label()), t.label(), active_tool == t, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.tool = t;
                    cx.notify();
                });
            })
        }))
        // FG / BG color swatches
        .child(
            div()
                .mt(px(4.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(4.0))
                .child(
                    div()
                        .w(px(22.0))
                        .h(px(22.0))
                        .bg(rgb(rgba_to_hex_u32(fg)))
                        .border_2()
                        .border_color(theme::fg()),
                )
                .child(
                    div()
                        .w(px(18.0))
                        .h(px(18.0))
                        .bg(rgb(rgba_to_hex_u32(bg)))
                        .border_2()
                        .border_color(theme::border()),
                ),
        )
        // Swap FG/BG
        .child({
            let mdl = model.clone();
            chip_btn("tool-swap-fgbg", "Swap", false, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    std::mem::swap(&mut m.sprite.fg_color, &mut m.sprite.bg_color);
                    cx.notify();
                });
            })
        })
        // Brush size
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(9.0))
                .text_color(theme::secondary())
                .child(format!("SIZE {brush}")),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(2.0))
                .children([1u32, 2, 4, 8].into_iter().map(|sz| {
                    let mdl = model.clone();
                    chip_btn(format!("bsz-{sz}"), format!("{sz}"), brush == sz, move |_, cx| {
                        mdl.update(cx, |m, cx| {
                            m.sprite.brush_size = sz;
                            cx.notify();
                        });
                    })
                })),
        )
        // Options
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(9.0))
                .text_color(theme::secondary())
                .child("OPTS"),
        )
        .child({
            let mdl = model.clone();
            chip_btn("opt-pp", "PxPerf", pp, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.pixel_perfect = !m.sprite.pixel_perfect;
                    cx.notify();
                });
            })
        })
        .child({
            let mdl = model.clone();
            chip_btn("opt-contig", "Contig", contig, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.contiguous = !m.sprite.contiguous;
                    cx.notify();
                });
            })
        })
        .child({
            let mdl = model.clone();
            chip_btn(
                "opt-shade",
                if shade_dark { "Darken" } else { "Light" },
                shade_dark,
                move |_, cx| {
                    mdl.update(cx, |m, cx| {
                        m.sprite.shade_darken = !m.sprite.shade_darken;
                        cx.notify();
                    });
                },
            )
        })
        // Symmetry
        .child(
            div()
                .mt(px(4.0))
                .text_size(px(9.0))
                .text_color(theme::secondary())
                .child("SYM"),
        )
        .child({
            let mdl = model.clone();
            chip_btn("sym-h", "Mirror H", sym.horizontal, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.symmetry.horizontal = !m.sprite.symmetry.horizontal;
                    cx.notify();
                });
            })
        })
        .child({
            let mdl = model.clone();
            chip_btn("sym-v", "Mirror V", sym.vertical, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.symmetry.vertical = !m.sprite.symmetry.vertical;
                    cx.notify();
                });
            })
        })
        .child({
            let mdl = model.clone();
            chip_btn("sym-r4", "Radial 4", sym.radial_4, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.symmetry.radial_4 = !m.sprite.symmetry.radial_4;
                    cx.notify();
                });
            })
        })
        // Quick transforms
        .child({
            let mdl = model.clone();
            chip_btn("cel-fliph", "Flip H", false, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.flip_active_cel(true);
                    m.refresh_sprite_render(cx);
                });
            })
        })
        .child({
            let mdl = model.clone();
            chip_btn("cel-flipv", "Flip V", false, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.flip_active_cel(false);
                    m.refresh_sprite_render(cx);
                });
            })
        })
        .child({
            let mdl = model.clone();
            chip_btn("opt-fx", "Live FX", apply_fx, move |_, cx| {
                mdl.update(cx, |m, cx| {
                    m.sprite.apply_fx_to_sprite = !m.sprite.apply_fx_to_sprite;
                    m.refresh_sprite_render(cx);
                });
            })
        })
}

/// Right-hand Layers & Palette panel used in Sprite Editor mode.
pub fn render_sprite_inspector(model: &Entity<StudioModel>, cx: &App) -> impl IntoElement {
    let m = model.read(cx);
    let Some(doc) = &m.sprite.doc else {
        return div().into_any_element();
    };
    let layers: Vec<_> = doc
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| (i, l.name.clone(), l.visible, l.locked, l.opacity, l.blend_mode.label()))
        .collect();
    let active_layer = doc.active_layer;
    let palette_name = doc.palette.name.clone();
    let colors = doc.palette.colors.clone();
    let indexed = doc.indexed_mode;
    let comp = doc.composite_frame(doc.active_frame);
    let unique_colors = cyberpunk_engine::quantize::color_count_rgba(&comp);
    let fg = m.sprite.fg_color;

    div()
        .id("sprite-inspector")
        .flex()
        .flex_col()
        .w(px(280.0))
        .h_full()
        .flex_shrink_0()
        .bg(theme::surface())
        .border_l_2()
        .border_color(theme::border())
        .overflow_y_scroll()
        .p(px(10.0))
        .gap(px(10.0))
        // --- LAYERS SECTION ---
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::secondary())
                                .child("LAYERS"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(3.0))
                                .child({
                                    let mdl = model.clone();
                                    chip_btn("lay-add", "+", false, move |_, cx| {
                                        mdl.update(cx, |m, cx| {
                                            m.sprite.push_undo();
                                            if let Some(d) = m.sprite.doc.as_mut() {
                                                d.add_layer(None);
                                            }
                                            m.refresh_sprite_render(cx);
                                        });
                                    })
                                })
                                .child({
                                    let mdl = model.clone();
                                    chip_btn("lay-dup", "Dup", false, move |_, cx| {
                                        mdl.update(cx, |m, cx| {
                                            m.sprite.push_undo();
                                            if let Some(d) = m.sprite.doc.as_mut() {
                                                d.duplicate_layer(d.active_layer);
                                            }
                                            m.refresh_sprite_render(cx);
                                        });
                                    })
                                })
                                .child({
                                    let mdl = model.clone();
                                    chip_btn("lay-flat", "Flat", false, move |_, cx| {
                                        mdl.update(cx, |m, cx| {
                                            m.sprite.push_undo();
                                            if let Some(d) = m.sprite.doc.as_mut() {
                                                d.flatten_all();
                                            }
                                            m.refresh_sprite_render(cx);
                                        });
                                    })
                                }),
                        ),
                )
                .children(layers.into_iter().rev().map(|(i, name, vis, lock, op, blend)| {
                    let is_act = i == active_layer;
                    let mdl_sel = model.clone();
                    let mdl_vis = model.clone();
                    let mdl_lock = model.clone();
                    let mdl_bl = model.clone();
                    let mdl_up = model.clone();
                    let mdl_dn = model.clone();
                    let mdl_del = model.clone();
                    let mdl_op = model.clone();

                    div()
                        .id(SharedString::from(format!("layer-row-{i}")))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .p(px(5.0))
                        .bg(if is_act { theme::accent() } else { theme::card_muted() })
                        .border_2()
                        .border_color(if is_act { theme::primary() } else { theme::border_subtle() })
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            mdl_sel.update(cx, |m, cx| {
                                if let Some(d) = m.sprite.doc.as_mut() {
                                    d.active_layer = i;
                                }
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(if is_act {
                                            gpui::FontWeight::BOLD
                                        } else {
                                            gpui::FontWeight::MEDIUM
                                        })
                                        .text_color(theme::fg())
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(2.0))
                                        .child(chip_btn(
                                            format!("lvis-{i}"),
                                            if vis { "V" } else { "-" },
                                            vis,
                                            move |_, cx| {
                                                mdl_vis.update(cx, |m, cx| {
                                                    if let Some(d) = m.sprite.doc.as_mut() {
                                                        if let Some(l) = d.layers.get_mut(i) {
                                                            l.visible = !l.visible;
                                                        }
                                                    }
                                                    m.refresh_sprite_render(cx);
                                                });
                                            },
                                        ))
                                        .child(chip_btn(
                                            format!("llock-{i}"),
                                            if lock { "L" } else { "U" },
                                            lock,
                                            move |_, cx| {
                                                mdl_lock.update(cx, |m, cx| {
                                                    if let Some(d) = m.sprite.doc.as_mut() {
                                                        if let Some(l) = d.layers.get_mut(i) {
                                                            l.locked = !l.locked;
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            },
                                        ))
                                        .child(chip_btn(format!("lup-{i}"), "^", false, move |_, cx| {
                                            mdl_up.update(cx, |m, cx| {
                                                if let Some(d) = m.sprite.doc.as_mut() {
                                                    if i + 1 < d.layers.len() {
                                                        d.move_layer(i, i + 1);
                                                    }
                                                }
                                                m.refresh_sprite_render(cx);
                                            });
                                        }))
                                        .child(chip_btn(format!("ldn-{i}"), "v", false, move |_, cx| {
                                            mdl_dn.update(cx, |m, cx| {
                                                if let Some(d) = m.sprite.doc.as_mut() {
                                                    if i > 0 {
                                                        d.move_layer(i, i - 1);
                                                    }
                                                }
                                                m.refresh_sprite_render(cx);
                                            });
                                        }))
                                        .child(chip_btn(format!("ldel-{i}"), "x", false, move |_, cx| {
                                            mdl_del.update(cx, |m, cx| {
                                                m.sprite.push_undo();
                                                if let Some(d) = m.sprite.doc.as_mut() {
                                                    d.delete_layer(i);
                                                }
                                                m.refresh_sprite_render(cx);
                                            });
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(chip_btn(format!("lblend-{i}"), blend, false, move |_, cx| {
                                    mdl_bl.update(cx, |m, cx| {
                                        m.sprite.cycle_layer_blend(i);
                                        m.refresh_sprite_render(cx);
                                    });
                                }))
                                .child(chip_btn(
                                    format!("lop-{i}"),
                                    format!("{}%", (op * 100.0).round() as i32),
                                    false,
                                    move |_, cx| {
                                        mdl_op.update(cx, |m, cx| {
                                            if let Some(d) = m.sprite.doc.as_mut() {
                                                if let Some(l) = d.layers.get_mut(i) {
                                                    l.opacity = match (l.opacity * 100.0).round() as i32 {
                                                        100 => 0.75,
                                                        75 => 0.50,
                                                        50 => 0.25,
                                                        _ => 1.0,
                                                    };
                                                }
                                            }
                                            m.refresh_sprite_render(cx);
                                        });
                                    },
                                )),
                        )
                })),
        )
        // Divider
        .child(div().h(px(2.0)).w_full().bg(theme::border()))
        // --- PALETTE MANAGER SECTION ---
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::secondary())
                                .child(format!("PALETTE ({})", colors.len())),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(theme::muted_fg())
                                .child(format!("{unique_colors} used")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(theme::muted_fg())
                        .child(palette_name),
                )
                // Swatch grid
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(3.0))
                        .children(colors.into_iter().enumerate().map(|(idx, c)| {
                            let is_fg = c == fg;
                            let mdl_l = model.clone();
                            let mdl_r = model.clone();
                            div()
                                .id(SharedString::from(format!("swatch-{idx}")))
                                .w(px(22.0))
                                .h(px(22.0))
                                .bg(rgb(rgba_to_hex_u32(c)))
                                .border_2()
                                .border_color(if is_fg {
                                    theme::fg()
                                } else {
                                    theme::shadow()
                                })
                                .cursor_pointer()
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    mdl_l.update(cx, |m, cx| {
                                        m.sprite.fg_color = c;
                                        cx.notify();
                                    });
                                })
                                .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                                    mdl_r.update(cx, |m, cx| {
                                        m.sprite.bg_color = c;
                                        cx.notify();
                                    });
                                })
                        })),
                )
                // Palette actions
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(3.0))
                        .child({
                            let mdl = model.clone();
                            chip_btn("pal-add", "+FG", false, move |_, cx| {
                                mdl.update(cx, |m, cx| {
                                    let c = m.sprite.fg_color;
                                    if let Some(d) = m.sprite.doc.as_mut() {
                                        d.palette.add_color(c);
                                    }
                                    cx.notify();
                                });
                            })
                        })
                        .child({
                            let mdl = model.clone();
                            chip_btn("pal-ramp", "+Ramp", false, move |_, cx| {
                                mdl.update(cx, |m, cx| {
                                    let c = m.sprite.fg_color;
                                    if let Some(d) = m.sprite.doc.as_mut() {
                                        d.palette.append_ramp([c[0], c[1], c[2]], 5, 28.0, 0.85);
                                    }
                                    cx.notify();
                                });
                            })
                        })
                        .child({
                            let mdl = model.clone();
                            chip_btn("pal-prune", "Prune", false, move |_, cx| {
                                mdl.update(cx, |m, cx| {
                                    if let Some(d) = m.sprite.doc.as_mut() {
                                        let img = d.composite_frame(d.active_frame);
                                        let removed = d.palette.prune_unused(&img);
                                        m.status = format!("Removed {removed} unused swatches");
                                    }
                                    cx.notify();
                                });
                            })
                        })
                        .child({
                            let mdl = model.clone();
                            chip_btn("pal-idx", "Indexed", indexed, move |_, cx| {
                                mdl.update(cx, |m, cx| {
                                    if let Some(d) = m.sprite.doc.as_mut() {
                                        d.indexed_mode = !d.indexed_mode;
                                        m.status = if d.indexed_mode {
                                            "Indexed mode ON (swatch edits remap live)".into()
                                        } else {
                                            "Indexed mode OFF".into()
                                        };
                                    }
                                    cx.notify();
                                });
                            })
                        })
                        .child({
                            let mdl = model.clone();
                            chip_btn("pal-import", "Import", false, move |_, cx| {
                                let mdl_in = mdl.clone();
                                cx.spawn(async move |cx| {
                                    let file = rfd::AsyncFileDialog::new()
                                        .add_filter("Palettes", &["gpl", "hex", "pal", "ase"])
                                        .pick_file()
                                        .await;
                                    if let Some(h) = file {
                                        let p = h.path().to_path_buf();
                                        let _ = mdl_in.update(cx, |m, cx| {
                                            m.import_palette_path(p, cx);
                                        });
                                    }
                                })
                                .detach();
                            })
                        })
                        .child({
                            let mdl = model.clone();
                            chip_btn("pal-export", "Export", false, move |_, cx| {
                                let mdl_in = mdl.clone();
                                cx.spawn(async move |cx| {
                                    let file = rfd::AsyncFileDialog::new()
                                        .set_file_name("palette.gpl")
                                        .add_filter("GPL / HEX / PAL / ASE", &["gpl", "hex", "pal", "ase"])
                                        .save_file()
                                        .await;
                                    if let Some(h) = file {
                                        let p = h.path().to_path_buf();
                                        let _ = mdl_in.update(cx, |m, cx| {
                                            m.export_palette_path(p, cx);
                                        });
                                    }
                                })
                                .detach();
                            })
                        }),
                )
                // Built-in palette presets
                .child(
                    div()
                        .text_size(px(9.0))
                        .text_color(theme::secondary())
                        .child("PRESETS"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(3.0))
                        .children(Palette::builtin_ids().iter().map(|&id| {
                            let mdl = model.clone();
                            let short = match id {
                                "sweetie16" => "Sweet16",
                                "pico8" => "PICO-8",
                                "endesga32" => "EDG32",
                                "db16" => "DB16",
                                "gameboy_dmg" => "GameBoy",
                                "cga" => "CGA",
                                "mocha" => "Mocha",
                                "nord" => "Nord",
                                "dracula" => "Dracula",
                                _ => id,
                            };
                            chip_btn(format!("ppal-{id}"), short, false, move |_, cx| {
                                mdl.update(cx, |m, cx| {
                                    m.sprite.apply_palette_preset(id);
                                    if let Some(d) = &m.sprite.doc {
                                        m.state.set("palette", d.palette.to_hex_csv());
                                    }
                                    m.status = format!("Applied palette {short}");
                                    cx.notify();
                                });
                            })
                        })),
                ),
        )
        .into_any_element()
}
