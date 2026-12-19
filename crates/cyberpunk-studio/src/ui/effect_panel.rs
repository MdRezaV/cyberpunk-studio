//! The effect stack: every effect group generated from the engine's schema.

use crate::actions::{ClearAll, ResetAll};
use crate::state::StudioModel;
use crate::theme;
use super::controls::{button,glyph,icon,section,hint,Icon};
use super::text_input::{TextInput,TextInputEvent};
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
    search: Entity<TextInput>,
    filter: String,
    enabled_only: bool,
    _sub: gpui::Subscription,
}

impl EffectPanel {
    pub fn new(model: Entity<StudioModel>, cx: &mut Context<Self>) -> Self {
        let groups = model.read(cx).schema.groups.clone();
        let cards = groups
            .into_iter()
            .map(|group| {
                let open = group.id=="pixelate" && model.read(cx).state.enabled.get(&group.id).copied().unwrap_or(false);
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

        let search=cx.new(|cx|TextInput::new("Search effects",cx));
        let sub=cx.subscribe(&search, |this,_,event,cx|{
            if let TextInputEvent::Changed(s)=event { this.filter=s.trim().to_lowercase();cx.notify(); }
        });
        Self { model, cards, search,filter:String::new(), enabled_only:false, _sub:sub }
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

        let visible: Vec<_>=ordered_indices.into_iter().filter(|&i|{
            let g=&self.cards[i].group;
            (!self.enabled_only || enabled_map.get(&g.id).copied().unwrap_or(g.default_enabled))
                && (g.title.to_lowercase().contains(&self.filter) || g.id.contains(&self.filter))
        }).collect();
        div().flex().flex_col().size_full().bg(theme::surface())
            .child(div().flex().flex_col().flex_shrink_0().gap(px(8.)).p(px(12.))
                .child(div().flex().items_center().gap(px(5.)).child(section(Icon::Layers,"Effect stack"))
                    .child(div().flex_1())
                    .child(button("clear",false).text_size(px(13.)).tooltip(hint("Disable all effects")).child("Clear")
                        .on_click(|_,w,cx|w.dispatch_action(Box::new(ClearAll),cx)))
                    .child(glyph("reset",Icon::Reset,"Restore defaults  Ctrl+Shift+R",false)
                        .on_click(|_,w,cx|w.dispatch_action(Box::new(ResetAll),cx))))
                .child(div().flex().gap(px(6.)).child(div().flex_1().min_w_0().child(self.search.clone()))
                    .child(button("enabled-only",self.enabled_only).text_size(px(13.))
                        .tooltip(hint(format!("Show enabled effects only ({active_count} of {total_groups})")))
                        .child(format!("Active {active_count}"))
                        .on_click(cx.listener(|this,_,_,cx|{this.enabled_only=!this.enabled_only;cx.notify();})))))
            .when(visible.is_empty(),|el|el.child(div().p(px(14.)).text_color(theme::muted_fg()).child("No matching effects")))
            // Scrollable stack
            .child(
                div()
                    .id("effect-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(10.0)).pb(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .children(visible.into_iter().map(|idx| {
                        let card = &self.cards[idx];
                        let enabled = enabled_map
                            .get(&card.group.id)
                            .copied()
                            .unwrap_or(card.group.default_enabled);
                        let mix_pct = (mix_map.get(&card.group.id).copied().unwrap_or(1.0) * 100.0)
                            .round() as i32;
                        let blend_label = blend_map
                            .get(&card.group.id)
                            .cloned()
                            .unwrap_or_else(|| "normal".into());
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
                            .bg(if card.open {theme::card()} else {theme::card_muted()})
                            .child(div().flex().items_center().h(px(40.)).px(px(9.)).gap(px(4.))
                                .child(div().id(("fold",idx)).flex_1().min_w_0().flex().items_center().gap(px(8.)).h_full()
                                    .cursor_pointer().text_color(if enabled {theme::fg()} else {theme::muted_fg()})
                                    .hover(|s|s.text_color(theme::primary_hover()))
                                    .on_click(cx.listener(move|this,_,_,cx|{this.cards[idx].open=!this.cards[idx].open;cx.notify();}))
                                    .child(icon(if card.open {Icon::Down}else{Icon::Right},if enabled{theme::primary()}else{theme::muted_fg_dim()}))
                                    .child(div().truncate().child(card.group.title.clone())))
                                .child(render_switch(SharedString::from(format!("group-{idx}")),enabled,move |_,cx|
                                    model_toggle.update(cx,|m,cx|m.set_group_enabled(&group_id_toggle,!enabled,cx)))))
                            // Card body
                            .when(card.open, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .px(px(12.0))
                                        .pb(px(10.0))
                                        .pt(px(4.0))
                                        .border_t_1().border_color(theme::border())
                                        .child(div().flex().items_center().py(px(3.)).gap(px(3.))
                                            .child(button(format!("blend-{idx}"),false).h(px(25.)).bg(theme::bg()).px(px(6.)).text_size(px(12.)).tooltip(hint("Cycle blend mode"))
                                                .child(blend_label).on_click(move|_,_,cx|model_blend.update(cx,|m,cx|m.cycle_group_blend(&group_id_blend,cx))))
                                            .child(button(format!("mix-{idx}"),false).h(px(25.)).px(px(6.)).bg(theme::bg()).text_size(px(12.)).tooltip(hint("Cycle effect strength"))
                                                .child(format!("Mix {mix_pct}%")).on_click(move|_,_,cx|model_mix.update(cx,|m,cx|{
                                                    let next=match mix_pct {100=>0.75,75=>0.5,50=>0.25,_=>1.};
                                                    m.set_group_mix(&group_id_mix,next,cx);
                                                })))
                                            .child(div().flex_1())
                                            .child(glyph(format!("up-{idx}"),Icon::Up,"Move earlier",false).w(px(24.)).on_click(move|_,_,cx|model_up.update(cx,|m,cx|m.move_group(&group_id_up,-1,cx))))
                                            .child(glyph(format!("down-{idx}"),Icon::Down,"Move later",false).w(px(24.)).on_click(move|_,_,cx|model_down.update(cx,|m,cx|m.move_group(&group_id_down,1,cx))))
                                            .child(glyph(format!("reset-group-{idx}"),Icon::Reset,"Reset effect",false).w(px(24.)).on_click(move|_,_,cx|model_reset.update(cx,|m,cx|m.reset_group(&group_id_reset,cx)))))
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
                                                    .text_size(px(13.0))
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
                                                        "Hide advanced"
                                                    } else {
                                                        "Show advanced"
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
