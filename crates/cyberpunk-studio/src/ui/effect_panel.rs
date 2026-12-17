//! The effect stack: every effect group generated from the engine's schema.

use crate::actions::ResetAll;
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
        let (enabled_map, total_groups) = {
            let m = self.model.read(cx);
            (m.state.enabled.clone(), m.schema.groups.len())
        };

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
            // Header
            .child(
                div()
                    .flex()
                    .h(px(44.0))
                    .flex_shrink_0()
                    .items_center()
                    .justify_between()
                    .px(px(14.0))
                    .border_b_1()
                    .border_color(theme::border())
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme::fg())
                                    .child("Effect stack"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::muted_fg())
                                    .child(format!("{active_count} of {total_groups} enabled")),
                            ),
                    )
                    .child(
                        div()
                            .id("reset-all-btn")
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(5.0))
                            .text_size(px(11.0))
                            .text_color(theme::muted_fg())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::accent()).text_color(theme::fg()))
                            .on_click(|_ev, window, cx| {
                                window.dispatch_action(Box::new(ResetAll), cx);
                            })
                            .child("Reset all"),
                    ),
            )
            // Scrollable stack
            .child(
                div()
                    .id("effect-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(self.cards.iter().enumerate().map(|(idx, card)| {
                        let enabled = enabled_map
                            .get(&card.group.id)
                            .copied()
                            .unwrap_or(card.group.default_enabled);
                        let group_id_toggle = card.group.id.clone();
                        let group_id_reset = card.group.id.clone();
                        let model_toggle = self.model.clone();
                        let model_reset = self.model.clone();

                        div()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(if enabled {
                                theme::border()
                            } else {
                                theme::border_subtle()
                            })
                            .bg(if enabled {
                                theme::card()
                            } else {
                                theme::card_muted()
                            })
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
                                            .rounded(px(4.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(10.0))
                                            .text_color(theme::muted_fg())
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(theme::accent()).text_color(theme::fg())
                                            })
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.cards[idx].open = !this.cards[idx].open;
                                                cx.notify();
                                            }))
                                            .child(if card.open { "▼" } else { "▶" }),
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
                                            .id(SharedString::from(format!("group-reset-{idx}")))
                                            .px(px(5.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .text_size(px(10.0))
                                            .text_color(theme::muted_fg_dim())
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(theme::accent()).text_color(theme::fg())
                                            })
                                            .on_click(move |_ev, _window, cx| {
                                                model_reset.update(cx, |m, cx| {
                                                    m.reset_group(&group_id_reset, cx);
                                                });
                                            })
                                            .child("Reset"),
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
                                        .border_t_1()
                                        .border_color(theme::border_subtle())
                                        .children(
                                            card.regular
                                                .iter()
                                                .map(|row| row.render(&self.model, window, cx)),
                                        )
                                        .when(!card.advanced.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .my(px(6.0))
                                                    .h(px(1.0))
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
                                                    .text_color(theme::muted_fg())
                                                    .cursor_pointer()
                                                    .hover(|s| s.text_color(theme::fg()))
                                                    .on_click(cx.listener(
                                                        move |this, _ev, _window, cx| {
                                                            this.cards[idx].show_advanced =
                                                                !this.cards[idx].show_advanced;
                                                            cx.notify();
                                                        },
                                                    ))
                                                    .child(if card.show_advanced {
                                                        "▼ Advanced"
                                                    } else {
                                                        "▶ Advanced"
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
