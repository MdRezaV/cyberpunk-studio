//! Sprite toolbox, color mixer, palettes, and layer stack.
use super::controls::{button,glyph,hint,icon,section,Icon};
use super::text_input::{TextInput,TextInputEvent};
use crate::{actions::SwapColors, state::StudioModel, theme};
use cyberpunk_engine::{Palette,Tool,LayerBlendMode};
use gpui::{canvas,div,prelude::*,px,relative,rgb,App,Bounds,Context,Entity,Focusable,MouseButton,MouseMoveEvent,Pixels,SharedString,Subscription,Window};
use std::{cell::Cell,rc::Rc};

pub fn render_tool_strip(model:&Entity<StudioModel>,cx:&App)->impl IntoElement {
    let s = &model.read(cx).sprite;
    let sym = s.symmetry;
    let square = s.doc.as_ref().is_some_and(|d|d.width==d.height);
    let tools = [
        (Tool::Pencil,Icon::Pencil,"Pencil","B"),(Tool::Eraser,Icon::Eraser,"Eraser","E"),
        (Tool::Fill,Icon::Bucket,"Bucket","G"),(Tool::Eyedropper,Icon::Pick,"Eyedropper","I"),
        (Tool::DitherBrush,Icon::Dither,"Dither",""),(Tool::ShadeBrush,Icon::Shade,"Shade",""),
        (Tool::Line,Icon::Line,"Line","L"),(Tool::Rect,Icon::Rect,"Rectangle","U"),
        (Tool::FilledRect,Icon::Box,"Filled rect",""),(Tool::Ellipse,Icon::Ellipse,"Ellipse",""),
        (Tool::FilledEllipse,Icon::Disc,"Filled oval",""),
        (Tool::Marquee,Icon::Select,"Marquee","M"),(Tool::Lasso,Icon::Lasso,"Lasso",""),
        (Tool::Move,Icon::Move,"Move","V"),
    ];
    div().id("tool-strip").flex().flex_col().h_full().w_full().p(px(10.)).gap(px(2.))
        .overflow_y_scroll().bg(theme::surface()).border_r_1().border_color(theme::border())
        .children(tools.into_iter().enumerate().map(|(index,(tool,kind,name,key))|{
            let mdl=model.clone();
            let active = s.tool==tool;
            div().flex_shrink_0()
                .when(index==6 || index==11,|el|el.child(div().my(px(7.)).h(px(1.)).bg(theme::border_subtle())))
                .child(button(format!("tool-{index}"),active).w_full().h(px(29.)).justify_start().gap(px(10.))
                    .when(!active,|el|el.bg(theme::surface()))
                    .child(icon(kind,if active {theme::primary_hover()} else {theme::muted_fg()}))
                    .child(name).child(div().flex_1()).child(div().text_color(theme::muted_fg_dim()).text_size(px(12.)).child(key))
                    .on_click(move|_,_,cx|mdl.update(cx,|m,cx|m.select_tool(tool,cx))))
        }))
        .child(div().my(px(8.)).h(px(1.)).flex_shrink_0().bg(theme::border_subtle()))
        .child(div().px(px(6.)).mb(px(6.)).text_color(theme::muted_fg()).text_size(px(13.)).child("Symmetry"))
        .children([("Mirror X",sym.horizontal),("Mirror Y",sym.vertical),("Radial 4",sym.radial_4)].into_iter().enumerate().map(|(idx,(label,active))|{
            let mdl=model.clone();
            let disabled=idx==2&&!square;
            button(label,active).justify_start().when(!active,|el|el.bg(theme::surface()))
                .when(disabled,|el|el.opacity(0.45).tooltip(hint("Radial symmetry needs a square sprite")))
                .child(div().size(px(14.)).border_1().border_color(if active{theme::primary()}else{theme::border()}).p(px(2.))
                    .when(active,|el|el.child(div().size_full().bg(theme::primary()))))
                .child(label)
                .when(!disabled,|el|el.on_click(move|_,_,cx|mdl.update(cx,|m,cx|{
                    let sym = &mut m.sprite.symmetry;
                    match idx {0=>sym.horizontal=!active,1=>sym.vertical=!active,_=>sym.radial_4=!active}
                    cx.notify();
                })))
        }))
}

fn color(c:[u8;4])->gpui::Rgba {rgb(u32::from_be_bytes([0,c[0],c[1],c[2]]))}
fn hex(c:[u8;4])->String {format!("#{:02X}{:02X}{:02X}",c[0],c[1],c[2])}

pub struct Inspector {
    model: Entity<StudioModel>,
    input: Entity<TextInput>,
    presets: bool,
    drag: Option<usize>,
    used: (u64,usize),
    _sub: Subscription,
}

impl Inspector {
    pub fn new(model:Entity<StudioModel>,cx:&mut Context<Self>)->Self{
        let input=cx.new(|cx|TextInput::new("#RRGGBB",cx).with_max_len(7));
        let sub=cx.subscribe(&input,|this,_,ev,cx|{
            let (text,submit) = match ev { TextInputEvent::Changed(t)=>(t,false),TextInputEvent::Submitted(t)=>(t,true) };
            if submit || text.trim_start_matches('#').len()==6 {
                if let Some([r,g,b])=cyberpunk_engine::parse_hex(text) {
                    this.model.update(cx,|m,cx|{m.sprite.fg_color=[r,g,b,255];cx.notify();});
                }
            }
        });
        Self{model,input,presets:false,drag:None,used:(u64::MAX,0),_sub:sub}
    }

    fn change_channel(&mut self, index:usize, x:Pixels, b:Bounds<Pixels>,cx:&mut Context<Self>) {
        let value=(((x-b.left())/b.size.width).clamp(0.,1.)*255.).round() as u8;
        self.model.update(cx,|m,cx|{
            if m.sprite.fg_color[index]!=value {m.sprite.fg_color[index]=value;cx.notify();}
        });
    }

    fn channel(&self, index:usize, c:[u8;4],cx:&Context<Self>)->impl IntoElement {
        let value=c[index];
        let tint=rgb([0xff829a,0x63e7c2,0x7fbfff][index]);
        let bounds=Rc::new(Cell::new(Bounds::default()));
        let measure=bounds.clone();
        let down=bounds.clone();
        div().flex().h(px(21.)).items_center().gap(px(10.))
            .child(div().w(px(12.)).text_color(tint).child(["R","G","B"][index]))
            .child(div().id(("channel",index)).h_full().flex_1().relative().flex().items_center().cursor_ew_resize()
                .child(canvas(move |b,_,_|measure.set(b),|_,_,_,_|{}).absolute().inset_0())
                .child(div().w_full().h(px(6.)).bg(theme::border_subtle()).child(div().h_full().w(relative(value as f32/255.)).bg(tint)))
                .child(div().absolute().left(relative(value as f32/255.)).ml(px(-3.)).w(px(7.)).h(px(14.)).bg(theme::fg()).border_1().border_color(theme::shadow()))
                .on_mouse_down(MouseButton::Left,cx.listener(move|this,ev:&gpui::MouseDownEvent,_,cx|{
                    this.drag=Some(index);this.change_channel(index,ev.position.x,down.get(),cx);
                }))
                .on_mouse_move(cx.listener(move|this,ev:&MouseMoveEvent,_,cx|{
                    if this.drag==Some(index) && ev.pressed_button==Some(MouseButton::Left) {
                        this.change_channel(index,ev.position.x,bounds.get(),cx);
                    }
                }))
                .on_mouse_up(MouseButton::Left,cx.listener(|this,_,_,_|this.drag=None))
                .on_mouse_up_out(MouseButton::Left,cx.listener(|this,_,_,_|this.drag=None)))
            .child(div().w(px(26.)).text_right().text_color(theme::muted_fg()).text_size(px(13.)).child(value.to_string()))
    }
}

impl Render for Inspector {
    fn render(&mut self,window:&mut Window,cx:&mut Context<Self>)->impl IntoElement {
        let model = self.model.clone();
        let fg = model.read(cx).sprite.fg_color;
        if !self.input.read(cx).focus_handle(cx).is_focused(window) {
            self.input.update(cx,|t,cx|t.set_text(hex(fg),cx));
        }
        let m = model.read(cx);
        let bg = m.sprite.bg_color;
        let Some(d)=&m.sprite.doc else{return div().into_any_element()};
        let palette = &d.palette;
        let indexed = d.indexed_mode;
        if !m.sprite.playing && m.sprite.stroke_snapshot.is_none() && self.used.0!=m.sprite_revision && d.width as u64*d.height as u64 <= 262144 {
            self.used=(m.sprite_revision,cyberpunk_engine::quantize::color_count_rgba(&d.composite_frame(d.active_frame)));
        }
        div().id("inspector").size_full().overflow_y_scroll()
            .bg(theme::surface()).border_l_1().border_color(theme::border())
            .child(div().p(px(14.)).flex().flex_col().gap(px(10.))
                .child(div().flex().items_center().justify_between().child(section(Icon::Palette,"Color"))
                    .when(self.used.0==m.sprite_revision,|el|el.child(div().text_size(px(12.)).text_color(theme::muted_fg()).child(format!("{} used",self.used.1)))))
                .child(div().flex().items_center().gap(px(10.))
                    .child(div().relative().w(px(54.)).h(px(40.))
                        .child(div().absolute().right_0().bottom_0().size(px(30.)).bg(color(bg)).border_2().border_color(theme::border()))
                        .child(div().absolute().top_0().left_0().size(px(32.)).bg(color(fg)).border_2().border_color(theme::fg())))
                    .child(glyph("swap",Icon::Swap,"Swap colors  X",false).on_click(|_,w,cx|w.dispatch_action(Box::new(SwapColors),cx)))
                    .child(div().flex_1().min_w_0().child(self.input.clone()))
                    .child(glyph("add-color",Icon::Plus,"Add foreground to palette",false).on_click(cx.listener(|this,_,_,cx|this.model.update(cx,|m,cx|{
                        let c=m.sprite.fg_color;
                        if m.sprite.doc.as_ref().is_some_and(|d|!d.palette.colors.contains(&c)) {m.edit_sprite(cx,|d|{d.palette.add_color(c);});}
                    })))))
                .child(div().children((0..3).map(|i|self.channel(i,fg,cx))))
                .child(button("palettes",self.presets).justify_between().tooltip(hint("Choose a built-in palette"))
                    .child(div().min_w_0().truncate().child(palette.name.clone()))
                    .child(div().flex_1()).child(div().text_color(theme::muted_fg()).child(format!("{}",palette.len())))
                    .child(icon(Icon::Down,theme::muted_fg()))
                    .on_click(cx.listener(|this,_,_,cx|{this.presets=!this.presets;cx.notify();})))
                .when(self.presets,|el|el.child(div().flex().flex_col().gap(px(2.)).children(Palette::builtin_ids().iter().filter_map(|id|{
                    let preset=Palette::builtin(id)?;
                    Some(button(*id,preset.name==palette.name).justify_between().child(preset.name)
                        .child(div().flex().children(preset.colors.iter().take(8).map(|c|div().w(px(10.)).h(px(14.)).bg(color(*c)))))
                        .on_click(cx.listener(move|this,_,_,cx|{
                            this.presets=false;
                            this.model.update(cx,|m,cx|{
                                m.edit_sprite(cx,|d|d.palette=Palette::builtin(id).unwrap());
                                if let Some(d)=&m.sprite.doc {m.state.set("palette",d.palette.to_hex_csv());}
                            });
                            cx.notify();
                        })))
                }))))
                .child(div().id("swatches").max_h(px(145.)).overflow_y_scroll().flex().flex_wrap().gap(px(4.))
                    .children(palette.colors.iter().copied().enumerate().map(|(i,c)|{
                        let model=model.clone();
                        let right=model.clone();
                        div().id(("swatch",i)).size(px(28.)).bg(color(c)).cursor_pointer()
                            .border_2().border_color(if c==fg {theme::fg()}else{theme::border_subtle()})
                            .hover(|s|s.border_color(theme::fg())).tooltip(hint(format!("{}   Right-click for background   Shift-click to replace",hex(c))))
                            .on_mouse_down(MouseButton::Left,move|ev,_,cx|model.update(cx,|m,cx|{
                                if ev.modifiers.shift {
                                    let new=m.sprite.fg_color;
                                    m.edit_sprite(cx,|d|d.edit_palette_swatch(i,new));
                                } else {m.sprite.fg_color=c;cx.notify();}
                            }))
                            .on_mouse_down(MouseButton::Right,move|_,_,cx|right.update(cx,|m,cx|{m.sprite.bg_color=c;cx.notify();}))
                    })))
                .child(div().flex().items_center().gap(px(5.))
                    .child(button("ramp",false).child("+ Ramp").tooltip(hint("Add five shades of the foreground color")).on_click(cx.listener(move|this,_,_,cx|this.model.update(cx,|m,cx|m.edit_sprite(cx,|d|d.palette.append_ramp([fg[0],fg[1],fg[2]],5,28.,0.85))))))
                    .child(button("prune",false).child("Prune").tooltip(hint("Remove colors unused by the current frame")).on_click(cx.listener(|this,_,_,cx|this.model.update(cx,|m,cx|m.edit_sprite(cx,|d|{
                        let frame=d.composite_frame(d.active_frame);
                        d.palette.prune_unused(&frame);
                    })))))
                    .child(button("indexed",indexed).child("Indexed").tooltip(hint("Shift-click a swatch to replace matching pixels across frames")).on_click(cx.listener(|this,_,_,cx|this.model.update(cx,|m,cx|m.edit_sprite(cx,|d|d.indexed_mode=!d.indexed_mode))))))
                .child(div().flex().gap(px(6.)).children([true,false].into_iter().map(|import|{
                    let model=model.clone();
                    let label=if import {"Import palette"}else{"Export palette"};
                    button(label,false).flex_1().text_size(px(13.)).child(label).on_click(move|_,_,cx|{
                        let model=model.clone();
                        cx.spawn(async move|cx|{
                            let picker=rfd::AsyncFileDialog::new().add_filter("Palette",&["gpl","hex","pal","ase"]);
                            let file=if import {picker.pick_file().await}else{picker.set_file_name("palette.gpl").save_file().await};
                            if let Some(f)=file {
                                let p=f.path().to_path_buf();
                                let _=model.update(cx,|m,cx|if import {m.import_palette_path(p,cx)}else{m.export_palette_path(p,cx)});
                            }
                        }).detach();
                    })
                }))))
            .child(layers(&model,cx))
            .into_any_element()
    }
}

fn layers(model:&Entity<StudioModel>,cx:&App)->impl IntoElement {
    let m=model.read(cx);
    let d=m.sprite.doc.as_ref().unwrap();
    let index=d.active_layer;
    let current=&d.layers[index];
    let opacity=(current.opacity*100.).round() as u32;
    let blend=model.clone();
    let alpha=model.clone();
    let flat=model.clone();
    div().border_t_1().border_color(theme::border()).p(px(14.)).flex().flex_col().gap(px(8.))
        .child(div().flex().items_center().child(section(Icon::Layers,"Layers")).child(div().flex_1())
            .children([(Icon::Plus,"Add layer",true),(Icon::Copy,"Duplicate layer",true),(Icon::Up,"Move layer up",index+1<d.layers.len()),(Icon::Down,"Move layer down",index>0),(Icon::Trash,"Delete layer",d.layers.len()>1)]
                .into_iter().enumerate().map(|(i,(kind,title,enabled))|{
                    let model=model.clone();
                    glyph(format!("layer-{i}"),kind,title,false).when(!enabled,|el|el.opacity(0.35).cursor_default()).when(enabled,|el|el.on_click(move |_,_,cx|model.update(cx,|m,cx|m.edit_sprite(cx,|d|match i {
                        0=>{d.add_layer(None);},1=>{d.duplicate_layer(index);},2=>d.move_layer(index,index+1),3=>d.move_layer(index,index-1),_=>{d.delete_layer(index);}
                    }))))
                })))
        .child(div().flex().gap(px(6.))
            .child(button("blend",false).flex_1().justify_between().child(current.blend_mode.label()).child(icon(Icon::Down,theme::muted_fg()))
                .on_click(move|_,_,cx|blend.update(cx,|m,cx|m.edit_sprite(cx,|d|{
                    let modes=LayerBlendMode::all();
                    let pos=modes.iter().position(|x|*x==d.layers[index].blend_mode).unwrap_or(0);
                    d.layers[index].blend_mode=modes[(pos+1)%modes.len()];
                }))))
            .child(button("opacity",false).flex_1().child(format!("Opacity {opacity}%")).tooltip(hint("Click to cycle opacity"))
                .on_click(move|_,_,cx|alpha.update(cx,|m,cx|m.edit_sprite(cx,|d|d.layers[index].opacity=match opacity {100=>0.75,75=>0.5,50=>0.25,_=>1.})))))
        .children(d.layers.iter().enumerate().rev().map(|(i,l)|{
            let select=model.clone();
            let vis=model.clone();
            let lock=model.clone();
            let active=i==index;
            div().flex().items_center().gap(px(4.)).p(px(3.)).border_l_2()
                .border_color(if active{theme::primary()}else{theme::card_muted()})
                .bg(if active{theme::selected()}else{theme::card_muted()})
                .child(glyph(format!("vis-{i}"),if l.visible {Icon::Eye}else{Icon::Hidden},"Toggle visibility",false).on_click(move|_,_,cx|vis.update(cx,|m,cx|m.edit_sprite(cx,|d|d.layers[i].visible=!d.layers[i].visible))))
                .child(div().id(SharedString::from(format!("select-{i}"))).flex_1().min_w_0().h(px(32.)).flex().items_center().cursor_pointer()
                    .on_click(move|_,_,cx|select.update(cx,|m,cx|{if let Some(doc)=m.sprite.doc.as_mut(){doc.active_layer=i;}cx.notify();}))
                    .child(div().truncate().child(l.name.clone())))
                .child(glyph(format!("lock-{i}"),if l.locked {Icon::Lock}else{Icon::Unlock},"Toggle lock",l.locked).on_click(move|_,_,cx|lock.update(cx,|m,cx|m.edit_sprite(cx,|d|d.layers[i].locked=!d.layers[i].locked))))
        }))
        .child(div().flex().gap(px(6.))
            .children([true,false].into_iter().map(|horizontal|{
                let model=model.clone();
                let title=if horizontal {"Flip X"}else{"Flip Y"};
                button(title,false).flex_1().child(title).on_click(move|_,_,cx|model.update(cx,|m,cx|{m.sprite.flip_active_cel(horizontal);m.refresh_sprite_render(cx);}))
            }))
            .child(button("flatten",false).flex_1().child("Flatten").tooltip(hint("Merge layers on every frame")).on_click(move|_,_,cx|flat.update(cx,|m,cx|m.edit_sprite(cx,|d|d.flatten_all())))))
}
