//! Shared controls and hand-drawn, nine-pixel toolbar glyphs.
use crate::theme;
use gpui::{canvas, div, fill, point, prelude::*, px, size, Bounds, Div, Rgba, SharedString, Stateful};

#[derive(Clone,Copy)]
pub enum Icon {
    New, Open, Save, Export, Undo, Redo, Grid, Focus, Fx, Pencil, Eraser, Bucket,
    Line, Rect, Box, Ellipse, Disc, Dither, Shade, Select, Lasso, Move, Pick,
    Play, Pause, Next, Prev, Copy, Trash, Up, Down, Right, Eye, Hidden, Lock, Unlock,
    Swap, Layers, Palette, Plus, Minus, Reset, Check, Keys, Timeline, Histogram, Tile,
}

pub fn icon(kind: Icon, color: Rgba) -> impl IntoElement {
    use Icon::*;
    // One bit per pixel, top to bottom.
    let rows: [u16;9] = match kind {
        New => [508,262,261,287,273,317,273,257,511],
        Open => [0,480,287,256,511,257,257,511,0],
        Save => [510,331,329,377,257,381,325,325,511],
        Export => [16,56,124,16,16,16,257,257,511],
        Undo => [0,32,64,254,65,33,1,126,0],
        Redo => [0,8,4,254,260,264,256,252,0],
        Grid => [68,68,511,68,68,68,511,68,68],
        Focus => [455,257,257,0,0,0,257,257,455],
        Fx => [64,224,68,4,14,31,206,4,4],
        Pencil => [6,9,21,42,84,168,336,288,448],
        Eraser => [0,28,34,65,161,274,140,127,0],
        Bucket => [64,96,80,136,260,510,229,67,1],
        Line => [1,2,4,8,16,32,64,128,256],
        Rect => [0,511,257,257,257,257,257,511,0],
        Box => [0,511,511,511,511,511,511,511,0],
        Ellipse => [0,124,130,257,257,257,130,124,0],
        Disc => [0,124,254,511,511,511,254,124,0],
        Dither => [341,170,341,170,341,170,341,170,341],
        Shade => [56,244,242,497,497,497,242,244,56],
        Select => [365,257,0,257,257,257,0,257,365],
        Lasso => [124,130,257,257,257,138,124,48,96],
        Move => [16,56,16,146,511,146,16,56,16],
        Pick => [3,23,15,22,41,80,160,192,256],
        Play => [128,192,240,252,254,252,240,192,128],
        Pause => [0,198,198,198,198,198,198,198,0],
        Next => [0,130,194,242,250,242,194,130,0],
        Prev => [0,130,134,158,190,158,134,130,0],
        Copy => [504,264,383,329,329,505,65,65,127],
        Trash => [56,511,130,170,170,170,170,130,254],
        Up => [0,0,16,56,108,198,0,0,0],
        Down => [0,0,0,198,108,56,16,0,0],
        Right => [0,32,48,24,12,24,48,32,0],
        Eye => [0,0,124,146,313,146,124,0,0],
        Hidden => [0,128,64,32,16,8,4,2,0],
        Lock => [56,68,68,254,254,238,238,254,254],
        Unlock => [56,68,64,254,130,146,146,130,254],
        Swap => [0,4,254,4,0,64,254,64,0],
        Layers => [16,108,387,108,273,108,273,108,16],
        Palette => [124,130,297,257,321,263,134,64,56],
        Plus => [0,16,16,16,254,16,16,16,0],
        Minus => [0,0,0,0,254,0,0,0,0],
        Reset => [0,188,194,225,129,1,130,124,0],
        Check => [0,0,1,3,134,204,120,48,0],
        Keys => [0,511,257,341,257,381,257,511,0],
        Timeline => [0,511,341,511,273,511,341,511,0],
        Histogram => [0,0,16,20,84,85,341,341,0],
        Tile => [495,297,297,495,0,495,297,297,495],
    };
    canvas(|_,_,_| (), move |b,_,win,_| {
        for (y,row) in rows.iter().enumerate() {
            let mut x = 0;
            while x < 9 {
                if row & (256 >> x) == 0 { x+=1;continue; }
                let start = x;
                while x < 9 && row & (256 >> x) != 0 { x+=1; }
                let origin = b.origin + point(px((start*2) as f32),px((y*2) as f32));
                win.paint_quad(fill(Bounds::new(origin,size(px(((x-start)*2) as f32),px(2.))),color));
            }
        }
    }).size(px(18.)).flex_shrink_0()
}

struct Hint(SharedString);
impl Render for Hint {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div().px(px(10.)).py(px(5.)).bg(theme::bg()).border_1().border_color(theme::border())
            .font_family(theme::FONT_FAMILY).text_size(px(13.)).text_color(theme::fg()).child(self.0.clone())
    }
}

pub fn hint(text: impl Into<SharedString>) -> impl Fn(&mut gpui::Window,&mut gpui::App)->gpui::AnyView {
    let text = text.into();
    move |_,cx| cx.new(|_|Hint(text.clone())).into()
}

pub fn button(id: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    div().id(id.into()).flex().items_center().justify_center().flex_shrink_0().gap(px(7.))
        .h(px(30.)).px(px(9.)).whitespace_nowrap().text_size(px(14.))
        .text_color(if active {theme::primary_hover()} else {theme::fg()})
        .bg(if active {theme::selected()} else {theme::card()})
        .cursor_pointer()
        .hover(move |s| s.bg(if active {theme::border()} else {theme::accent()}).text_color(theme::fg()))
        .active(|s|s.bg(theme::bg()))
}

pub fn primary(id: &'static str) -> Stateful<Div> {
    div().id(id).flex().items_center().justify_center().flex_shrink_0().gap(px(8.)).text_size(px(14.)).cursor_pointer().whitespace_nowrap()
    .bg(theme::secondary()).text_color(theme::primary_fg()).hover(|s|s.bg(gpui::rgb(0x90ffda)))
    .active(|s|s.bg(theme::success())).shadow(theme::pixel_shadow_sm())
}

pub fn glyph(id: impl Into<SharedString>, kind:Icon, title:impl Into<SharedString>+'static, active:bool) -> Stateful<Div> {
    button(id,active).px_0().w(px(30.)).when(!active,|el|el.bg(gpui::transparent_black()))
        .tooltip(hint(title)).child(icon(kind,if active {theme::primary()}else{theme::muted_fg()}))
}

pub fn rule() -> Div { div().w(px(1.)).h(px(22.)).flex_shrink_0().bg(theme::border()) }

pub fn section(kind: Icon, title: &'static str) -> Div {
    div().flex().items_center().gap(px(9.)).text_size(px(16.)).text_color(theme::fg())
        .child(icon(kind,theme::primary())).child(title)
}
