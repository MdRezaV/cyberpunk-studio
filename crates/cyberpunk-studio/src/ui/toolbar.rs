//! File commands and a second row scoped to the current workspace.
use super::controls::{button, glyph, hint, icon, primary, rule, Icon};
use crate::{actions::*, state::StudioModel, theme};
use cyberpunk_engine::Tool;
use gpui::{div, img, prelude::*, px, App, Div, Entity, Stateful};

fn command<A: gpui::Action + Clone>(control: Stateful<Div>, action: A) -> Stateful<Div> {
    control.on_click(move |_,window,cx| window.dispatch_action(Box::new(action.clone()),cx))
}

pub fn render_toolbar(model:&Entity<StudioModel>,width:f32,cx:&App) -> impl IntoElement {
    let m = model.read(cx);
    let pixel = m.sprite.active;
    let compact = width < 1100.;
    let has_doc = if pixel {m.sprite.doc.is_some()} else {m.image.is_some()};
    let (undo,redo) = if pixel {(!m.sprite.past.is_empty(),!m.sprite.future.is_empty())}
        else {(!m.past.is_empty(),!m.future.is_empty())};
    let file_btn = |id,kind,label: &'static str,key| {
        button(id,false).bg(theme::surface()).tooltip(hint(key))
            .child(icon(kind,theme::muted_fg())).when(!compact, |el|el.child(label))
    };
    div().flex().flex_col().w_full().flex_shrink_0()
        .child(div().flex().items_center().h(px(58.)).px(px(16.)).gap(px(6.)).bg(theme::surface())
            .border_b_1().border_color(theme::border_subtle())
            .child(div().flex().items_center().gap(px(10.)).flex_1().min_w_0()
                .child(img(theme::mark()).w(px(34.)).h(px(32.)).flex_shrink_0())
                .when(width >= 900.,|el|el.child(div().text_size(px(18.)).whitespace_nowrap().mr(px(6.)).child("Cyberpunk Studio")).child(rule()))
                .child(command(file_btn("tb-new",Icon::New,"New","New sprite  Ctrl+N"),NewSprite))
                .child(command(file_btn("tb-open",Icon::Open,"Open","Open file  Ctrl+O"),OpenImage)))
            .child(div().flex().p(px(3.)).gap(px(2.)).bg(theme::bg())
                .children([(false,"FX Studio",Icon::Fx),(true,"Pixel editor",Icon::Pencil)].into_iter().map(|(is_pixel,label,kind)| {
                    let active = pixel == is_pixel;
                    let tab = button(label,active).px(px(if compact {10.} else {16.})).h(px(32.)).tooltip(hint("Switch workspace  Tab"))
                        .child(icon(kind,if active {theme::primary_fg()} else {theme::muted_fg()})).child(label);
                    if active { tab.bg(theme::primary()).text_color(theme::primary_fg()) }
                    else { command(tab.bg(theme::bg()).text_color(theme::muted_fg()),ToggleSpriteMode) }
                })))
            .child(div().flex().flex_1().min_w_0().justify_end().items_center().gap(px(6.))
                .when(width >= 890.,|el|el.child(command(glyph("tb-help",Icon::Keys,"Keyboard shortcuts  F1",false),ShowHelp)))
                .child(command(glyph("tb-undo",Icon::Undo,"Undo  Ctrl+Z",false).when(!undo,|el|el.opacity(0.34).cursor_default()),Undo))
                .child(command(glyph("tb-redo",Icon::Redo,"Redo  Ctrl+Shift+Z",false).when(!redo,|el|el.opacity(0.34).cursor_default()),Redo))
                .child(rule())
                .child(command(file_btn("tb-save",Icon::Save,if pixel {"Save as"} else {"Save preset"},if pixel {"Save as Aseprite  Ctrl+S"} else {"Save preset  Ctrl+S"}),SavePreset))
                .child(command(primary("tb-export").h(px(34.)).px(px(14.)).tooltip(hint("Export  Ctrl+E"))
                    .when(!has_doc, |el|el.opacity(0.4).cursor_default())
                    .child(icon(Icon::Export,theme::primary_fg())).child("Export"),ExportImage))))
        .child(div().id("context-bar").flex().flex_shrink_0().items_center().h(px(46.)).gap(px(6.))
            .px(px(14.)).bg(theme::card_muted()).border_b_1().border_color(theme::border()).overflow_x_scroll()
            .child(if pixel { pixel_options(model,cx).into_any_element() } else { fx_options(model,width,cx).into_any_element() })
            .child(div().flex_1())
            .child(rule())
            .child(command(button("grid",m.sprite.grid_size>0).tooltip(hint("Cycle pixel and tile grids  Ctrl+G"))
                .child(icon(Icon::Grid,theme::muted_fg())).child(if m.sprite.grid_size==0 {"Grid".to_string()} else {format!("Grid {}",m.sprite.grid_size)}),ToggleGrid))
            .child(command(glyph("tile",Icon::Tile,"Seamless tile preview  Ctrl+T",m.sprite.tiled_preview),ToggleTiled))
            .child(command(glyph("focus",Icon::Focus,"Focus canvas  F11",m.view.focus),ToggleFocus)))
}

fn fx_options(model:&Entity<StudioModel>,width:f32,cx:&App)->impl IntoElement {
    let m = model.read(cx);
    let q = m.settings.preview_max_size;
    let quality = model.clone();
    let a = model.clone();
    let b = model.clone();
    div().flex().items_center().gap(px(5.)).flex_shrink_0()
        .children([("original","Original"),("wipe","Wipe"),("side_by_side","Split"),("processed","Processed")].into_iter().map(|(mode,name)|{
            let model = model.clone();
            button(mode,!m.sprite.tiled_preview && m.view.mode==mode).child(name).on_click(move |_,_,cx|model.update(cx,|m,cx|{
                m.sprite.tiled_preview=false;
                m.set_view_mode(mode,cx);
                cx.notify();
            }))
        }))
        .child(rule())
        .child(button("snap-a",m.snapshot_a.is_some()).tooltip(hint("Store or recall A. Shift-click to replace")).child("A")
            .on_click(move |ev,_,cx|a.update(cx,|m,cx|if ev.modifiers().shift {m.save_snapshot_a(cx)}else{m.load_snapshot_a(cx)})))
        .child(button("snap-b",m.snapshot_b.is_some()).tooltip(hint("Store or recall B. Shift-click to replace")).child("B")
            .on_click(move |ev,_,cx|b.update(cx,|m,cx|if ev.modifiers().shift {m.save_snapshot_b(cx)}else{m.load_snapshot_b(cx)})))
        .child(rule())
        .child(command(button("mutate",false).tooltip(hint("Randomize effects  R")).child(icon(Icon::Fx,theme::primary())).child("Mutate"),RandomizeEffects))
        .child(command(glyph("pick",Icon::Pick,"Pick color  I",m.eyedropper),ToggleEyedropper))
        .child(command(glyph("histogram",Icon::Histogram,"Histogram  H",m.show_histogram),ToggleHistogram))
        .child(rule())
        .when(width>=1100.,|el|el.child(div().text_size(px(13.)).text_color(theme::muted_fg()).mx(px(6.)).child("Preview")))
        .child(button("quality",false).tooltip(hint("Cycle preview resolution")).child(if q<=768 {"Fast"}else if q<=1152 {"Balanced"}else{"Accurate"})
            .child(icon(Icon::Down,theme::muted_fg())).on_click(move |_,_,cx|quality.update(cx,|m,cx|m.set_preview_max_size(if q<=768 {1024}else if q<=1152 {2048}else{768},cx))))
}

fn pixel_options(model:&Entity<StudioModel>,cx:&App)->impl IntoElement {
    let s = &model.read(cx).sprite;
    let size = s.brush_size;
    let tool = s.tool;
    let uses_size = matches!(tool,Tool::Pencil|Tool::Eraser|Tool::ShadeBrush|Tool::DitherBrush|Tool::Line|Tool::Rect);
    let option = match tool {
        Tool::Pencil if size==1 => Some(("Pixel perfect",s.pixel_perfect)),
        Tool::Fill => Some(("Contiguous",s.contiguous)),
        Tool::ShadeBrush => Some(("Darken",s.shade_darken)),
        _=>None,
    };
    let settings = model.clone();
    let live = model.clone();
    let checks = model.clone();
    div().flex().items_center().flex_shrink_0().gap(px(6.))
        .when(uses_size,|el|el
            .child(div().text_size(px(14.)).text_color(theme::muted_fg()).child("Size"))
            .child(command(glyph("thinner",Icon::Minus,"Smaller brush  [",false),BrushDown))
            .child(div().text_size(px(14.)).text_color(theme::fg()).child(format!("{size} px")))
            .child(command(glyph("thicker",Icon::Plus,"Larger brush  ]",false),BrushUp))
            .child(rule()))
        .when_some(option,|el,(label,on)|el.child(button("option",on).when(on,|el|el.child(icon(Icon::Check,theme::primary()))).child(label)
            .on_click(move |_,_,cx|settings.update(cx,|m,cx|{
                match tool {
                    Tool::Pencil=>m.sprite.pixel_perfect=!on,
                    Tool::ShadeBrush=>m.sprite.shade_darken=!on,
                    Tool::Fill=>m.sprite.contiguous=!on,
                    _=>{}
                }
                cx.notify();
            }))))
        .when(s.doc.as_ref().is_some_and(|d|d.selection.is_some()),|el|el.child(command(button("deselect",false).child("Deselect"),Deselect)))
        .child(button("checks",s.checkerboard).child("Checkerboard").on_click(move |_,_,cx|checks.update(cx,|m,cx|{m.sprite.checkerboard=!m.sprite.checkerboard;cx.notify();})))
        .child(button("live",s.apply_fx_to_sprite).child(icon(Icon::Fx,theme::primary())).child("Live FX").tooltip(hint("Preview FX after each stroke"))
            .on_click(move |_,_,cx|live.update(cx,|m,cx|{
                m.sprite.apply_fx_to_sprite=!m.sprite.apply_fx_to_sprite;
                m.refresh_sprite_render(cx);
            })))
        .child(command(glyph("timeline-toggle",Icon::Timeline,"Show or hide timeline",s.show_timeline),ToggleTimeline))
}
