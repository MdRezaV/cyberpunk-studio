//! Status and zoom controls stay available in focus mode.
use super::controls::{button, glyph, hint, rule, Icon};
use crate::{actions::*,state::StudioModel, theme};
use gpui::{div,prelude::*,px,App,Entity};

pub fn render_status_bar(model:&Entity<StudioModel>,scale:f64,cx:&App)->impl IntoElement {
    let m = model.read(cx);
    let doc = if m.sprite.active {
        m.sprite.doc.as_ref().map(|d|(if m.sprite.is_dirty(){format!("{} *",d.name)}else{d.name.clone()},d.width,d.height))
    } else {m.image.as_ref().map(|i|(i.name.clone(),i.width,i.height))};
    let busy = m.rendering && !m.sprite.active;
    div().flex().items_center().w_full().h(px(36.)).flex_shrink_0().gap(px(12.)).px(px(14.))
        .border_t_1().border_color(theme::border()).bg(theme::card_muted())
        .text_size(px(13.)).text_color(theme::muted_fg())
        .child(div().size(px(8.)).flex_shrink_0().bg(if busy {theme::warning()}else{theme::secondary()}))
        .child(div().flex_1().min_w_0().truncate().child(if busy {"Rendering preview...".into()} else {m.status.clone()}))
        .when_some(doc, |el,(name,w,h)|el
            .child(div().max_w(px(210.)).truncate().child(name))
            .child(div().text_color(theme::fg()).child(format!("{w} × {h} px")))
            .when(!m.sprite.active && m.preview_duration_ms>0,|el|el.child(div().text_color(theme::info()).child(format!("{} ms",m.preview_duration_ms))))
            .child(rule())
            .child(glyph("zoom-out",Icon::Minus,"Zoom out",false).on_click(|_,w,cx|w.dispatch_action(Box::new(ZoomOut),cx)))
            .child(div().text_color(theme::fg()).child(format!("{:.0}%",scale*100.)))
            .child(glyph("zoom-in",Icon::Plus,"Zoom in",false).on_click(|_,w,cx|w.dispatch_action(Box::new(ZoomIn),cx)))
            .child(button("zoom-fit",m.view.fit).h(px(24.)).tooltip(hint("Fit and center  Ctrl+0")).child("Fit").on_click(|_,w,cx|w.dispatch_action(Box::new(ZoomFit),cx)))
            .child(button("zoom-100",!m.view.fit && scale==1.).h(px(24.)).tooltip(hint("Actual size  Ctrl+1")).child("1:1").on_click(|_,w,cx|w.dispatch_action(Box::new(ZoomActual),cx))))
}
