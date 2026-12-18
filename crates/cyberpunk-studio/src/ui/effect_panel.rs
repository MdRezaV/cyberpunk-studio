//! The effect stack: every effect group generated from the engine's schema.

use crate::actions::{ClearAll, ResetAll};
use crate::state::StudioModel;
use crate::theme;
use crate::ui::param_control::{render_switch, ParamRow};
use cyberpunk_engine::params::EffectGroup;
use gpui::{div, prelude::*, px, Context, Entity, Render, SharedString, Window};

struct GroupCardState {
    group: EffectGroup,
    open: bool,
    show_advanced: bool,
    regular: Vec<ParamRow>,
    advanced: Vec<ParamRow>,
}

pub struct EffectPanel {
    model: Entity<StudioModel>,
    cards: Vec<GroupCardState>,
}

impl EffectPanel {
    pub fn new(model: Entity<StudioModel>, cx: &mut Context<Self>) -> Self {
        let groups = model.read(cx).schema.groups.clone();
        let cards = groups
            .into_iter()
            .map(|group| {
                let open = group.default_enabled;
                let mut regular = Vec::new();
                let mut advanced = Vec::new();
                for param in &group.params {
                    let row = ParamRow::new(param.clone(), model.clone(), cx);
                    if param.advanced {
                        advanced.push(row);
                    } else {
                        regular.push(row);
                    }
                }
                GroupCardState {
                    group,
                    open,
                    show_advanced: false,
                    regular,
                    advanced,
                }
            })
            .collect();

        Self { model, cards }
    }
}

impl Render for EffectPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (enabled_map, total_groups, effective_order, mix_map, blend_map) = {
            let m = self.model.read(cx);
            (
                m.state.enabled.clone(),
                m.schema.groups.len(),
                m.state.effective_order(),
                m.state.mix.clone(),
                m.state.blend.clone(),
            )
        };

        let ordered_indices: Vec<usize> = effective_order
            .iter()
            .filter_map(|id| self.cards.iter().position(|c| &c.group.id == id))
            .collect();

        let active_count = self
            .cards
            .iter()
            .filter(|c| {
                enabled_map
                    .get(&c.group.id)
                    .copied()
                    .unwrap_or(c.group.default_enabled)
            })
            .count();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::bg())
            // Header (48px to match library search header)
            .child(
                div()
                    .flex()
                    .h(px(48.0))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .bg(theme::surface())
                    .border_b_2()
                    .border_color(theme::border())
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.0))
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::fg())
                                    .whitespace_nowrap()
                                    .child("EFFECT STACK"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::secondary())
                                    .whitespace_nowrap()
                                    .child(format!("{active_count}/{total_groups}")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id("clear-all-btn")
                                    .px(px(6.0))
                                    .py(px(4.0))
                                    .bg(theme::bg())
                                    .border_2()
                                    .border_color(theme::border())
                                    .shadow(theme::pixel_shadow_sm())
                                    .text_size(px(10.0))
                                    .text_color(theme::muted_fg())
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(theme::accent())
                                            .border_color(theme::destructive())
                                            .text_color(theme::fg())
                                    })
                                    .on_click(|_ev, window, cx| {
                                        window.dispatch_action(Box::new(ClearAll), cx);
                                    })
                                    .child("CLEAR ALL"),
                            )
                            .child(
                                div()
                                    .id("reset-all-btn")
                                    .px(px(6.0))
                                    .py(px(4.0))
                                    .bg(theme::bg())
                                    .border_2()
                                    .border_color(theme::border())
                                    .shadow(theme::pixel_shadow_sm())
                                    .text_size(px(10.0))
                                    .text_color(theme::muted_fg())
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(theme::accent())
                                            .border_color(theme::primary())
                                            .text_color(theme::fg())
                                    })
                                    .on_click(|_ev, window, cx| {
                                        window.dispatch_action(Box::new(ResetAll), cx);
                                    })
                                    .child("RESET ALL"),
                            ),
                    ),
            )
            // Scrollable stack
            .child(
                div()
                    .id("effect-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.0))
                    .pr(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .children(ordered_indices.into_iter().map(|idx| {
                        let card = &self.cards[idx];
                        let enabled = enabled_map
                            .get(&card.group.id)
                            .copied()
                            .unwrap_or(card.group.default_enabled);
                        let mix_pct = (mix_map.get(&card.group.id).copied().unwrap_or(1.0) * 100.0)
                            .round() as i32;
                        let blend_label = blend_map
                            .get(&card.group.id)
                            .map(|s| s.to_ascii_uppercase())
                            .unwrap_or_else(|| "NORMAL".into());
                        let group_id_toggle = card.group.id.clone();
                        let group_id_reset = card.group.id.clone();
                        let group_id_up = card.group.id.clone();
                        let group_id_down = card.group.id.clone();
                        let group_id_blend = card.group.id.clone();
                        let group_id_mix = card.group.id.clone();
                        let model_toggle = self.model.clone();
                        let model_reset = self.model.clone();
                        let model_up = self.model.clone();
                        let model_down = self.model.clone();
                        let model_blend = self.model.clone();
                        let model_mix = self.model.clone();

                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .overflow_hidden()
                            .border_2()
                            .border_color(if enabled {
                                theme::border()
                            } else {
                                theme::border_subtle()
                            })
                            .bg(if enabled {
                                theme::surface()
                            } else {
                                theme::card_muted()
                            })
                            .when(enabled, |el| el.shadow(theme::pixel_shadow()))
                            // Card header
                            .child(
                                div()
                                    .flex()
                                    .h(px(36.0))
                                    .items_center()
                                    .gap(px(8.0))
                                    .px(px(10.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("group-fold-{idx}")))
                                            .w(px(20.0))
                                            .h(px(20.0))
                                            .border_1()
                                            .border_color(theme::border())
                                            .bg(theme::bg())
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(10.0))
                                            .text_color(theme::muted_fg())
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.border_color(theme::primary())
                                                    .text_color(theme::fg())
                                            })
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.cards[idx].open = !this.cards[idx].open;
                                                cx.notify();
                                            }))
                                            .child(if card.open { "v" } else { ">" }),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("group-title-{idx}")))
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(if enabled {
                                                theme::fg()
                                            } else {
                                                theme::muted_fg()
                                            })
                                            .truncate()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.cards[idx].open = !this.cards[idx].open;
                                                cx.notify();
                                            }))
                                            .child(card.group.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("group-up-{idx}")))
                                                    .px(px(3.0))
                                                    .py(px(1.0))
                                                    .border_1()
                                                    .border_color(theme::border())
                                                    .text_size(px(9.0))
                                                    .text_color(theme::muted_fg())
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.border_color(theme::primary())
                                                            .text_color(theme::fg())
                                                    })
                                                    .on_click(move |_ev, _window, cx| {
                                                        model_up.update(cx, |m, cx| {
                                                            m.move_group(&group_id_up, -1, cx);
                                                        });
                                                    })
                                                    .child("^"),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("group-dn-{idx}")))
                                                    .px(px(3.0))
                                                    .py(px(1.0))
                                                    .border_1()
                                                    .border_color(theme::border())
                                                    .text_size(px(9.0))
                                                    .text_color(theme::muted_fg())
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.border_color(theme::primary())
                                                            .text_color(theme::fg())
                                                    })
                                                    .on_click(move |_ev, _window, cx| {
                                                        model_down.update(cx, |m, cx| {
                                                            m.move_group(&group_id_down, 1, cx);
                                                        });
                                                    })
                                                    .child("v"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("group-reset-{idx}")))
                                            .px(px(5.0))
                                            .py(px(2.0))
                                            .border_1()
                                            .border_color(theme::border())
                                            .text_size(px(10.0))
                                            .text_color(theme::muted_fg())
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(theme::accent())
                                                    .border_color(theme::primary())
                                                    .text_color(theme::fg())
                                            })
                                            .on_click(move |_ev, _window, cx| {
                                                model_reset.update(cx, |m, cx| {
                                                    m.reset_group(&group_id_reset, cx);
                                                });
                                            })
                                            .child("RST"),
                                    )
                                    .child(render_switch(
                                        SharedString::from(format!("group-switch-{idx}")),
                                        enabled,
                                        move |_window, cx| {
                                            model_toggle.update(cx, |m, cx| {
                                                m.set_group_enabled(&group_id_toggle, !enabled, cx);
                                            });
                                        },
                                    )),
                            )
                            // Card body
                            .when(card.open, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .px(px(12.0))
                                        .pb(px(10.0))
                                        .pt(px(4.0))
                                        .border_t_2()
                                        .border_color(theme::border_subtle())
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(6.0))
                                                .py(px(4.0))
                                                .mb(px(2.0))
                                                .border_b_1()
                                                .border_color(theme::border_subtle())
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "group-blend-{idx}"
                                                        )))
                                                        .px(px(5.0))
                                                        .py(px(2.0))
                                                        .border_1()
                                                        .border_color(theme::border())
                                                        .bg(theme::bg())
                                                        .text_size(px(9.0))
                                                        .text_color(theme::secondary())
                                                        .cursor_pointer()
                                                        .hover(|s| {
                                                            s.border_color(theme::primary())
                                                                .text_color(theme::fg())
                                                        })
                                                        .on_click(move |_ev, _window, cx| {
                                                            model_blend.update(cx, |m, cx| {
                                                                m.cycle_group_blend(
                                                                    &group_id_blend,
                                                                    cx,
                                                                );
                                                            });
                                                        })
                                                        .child(format!("BLEND: {blend_label}")),
                                                )
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "group-mix-{idx}"
                                                        )))
                                                        .px(px(5.0))
                                                        .py(px(2.0))
                                                        .border_1()
                                                        .border_color(theme::border())
                                                        .bg(theme::bg())
                                                        .text_size(px(9.0))
                                                        .text_color(theme::info())
                                                        .cursor_pointer()
                                                        .hover(|s| {
                                                            s.border_color(theme::primary())
                                                                .text_color(theme::fg())
                                                        })
                                                        .on_click(move |_ev, _window, cx| {
                                                            let next = match mix_pct {
                                                                100 => 0.75,
                                                                75 => 0.5,
                                                                50 => 0.25,
                                                                _ => 1.0,
                                                            };
                                                            model_mix.update(cx, |m, cx| {
                                                                m.set_group_mix(
                                                                    &group_id_mix,
                                                                    next,
                                                                    cx,
                                                                );
                                                            });
                                                        })
                                                        .child(format!("MIX: {mix_pct}%")),
                                                ),
                                        )
                                        .children(
                                            card.regular
                                                .iter()
                                                .map(|row| row.render(&self.model, window, cx)),
                                        )
                                        .when(!card.advanced.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .my(px(6.0))
                                                    .h(px(2.0))
                                                    .w_full()
                                                    .bg(theme::border_subtle()),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "adv-toggle-{idx}"
                                                    )))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .py(px(4.0))
                                                    .text_size(px(11.0))
                                                    .text_color(theme::secondary())
                                                    .cursor_pointer()
                                                    .hover(|s| s.text_color(theme::primary()))
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.cards[idx].show_advanced =
                                                                !this.cards[idx].show_advanced;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(if card.show_advanced {
                                                        "v Advanced"
                                                    } else {
                                                        "> Advanced"
                                                    }),
                                            )
                                            .when(card.show_advanced, |el| {
                                                el.children(
                                                    card.advanced
                                                        .iter()
                                                        .map(|row| row.render(&self.model, window, cx)),
                                                )
                                            })
                                        }),
                                )
                            })
                    })),
            )
    }
}
