//! Bounded frame strip. Only the current page needs thumbnails and layout.
use super::controls::{button, glyph, hint, icon, rule, Icon};
use crate::{actions::{NextFrame,PreviousFrame,TogglePlayback},backend::rgba_to_render_image,state::StudioModel,theme};
use cyberpunk_engine::sprite::sample_frame_at;
use gpui::{div,img,prelude::*,px,App,Entity};

pub fn render_timeline(model:&Entity<StudioModel>,width:f32,cx:&App)->impl IntoElement {
    let m=model.read(cx);
    let Some(doc)=&m.sprite.doc else{return div().into_any_element()};
    let active=doc.active_frame;
    let count=doc.frames.len();
    let page_size=(((width-590.)/103.).floor() as usize).max(1);
    let start=(active/page_size)*page_size;
    let playing=m.sprite.playing;
    let onion=model.clone();
    let speed=model.clone();
    let ms=doc.frames[active].duration_ms;
    let tag=model.clone();
    let factor=40./doc.width.max(doc.height) as f32;
    let map=|n:u32| (0..((n as f32*factor).round() as u32).max(1)).map(|i|(((i as f32+0.5)/factor) as u32).min(n-1)).collect::<Vec<_>>();
    let xs=map(doc.width);
    let ys=map(doc.height);

    div().flex().items_center().size_full().gap(px(12.)).px(px(14.)).bg(theme::surface()).border_t_1().border_color(theme::border())
        .child(div().flex().flex_col().items_center().gap(px(3.)).w(px(148.)).flex_shrink_0()
            .child(div().flex().items_center().gap(px(6.))
                .child(glyph("prev-frame",Icon::Prev,"Previous frame  Left",false).on_click(|_,w,cx|w.dispatch_action(Box::new(PreviousFrame),cx)))
                .child(button("play",playing).tooltip(hint("Play or pause  Space")).child(icon(if playing {Icon::Pause}else{Icon::Play},theme::secondary()))
                    .on_click(|_,w,cx|w.dispatch_action(Box::new(TogglePlayback),cx)))
                .child(glyph("next-frame",Icon::Next,"Next frame  Right",false).on_click(|_,w,cx|w.dispatch_action(Box::new(NextFrame),cx))))
            .child(div().text_color(theme::muted_fg()).text_size(px(13.)).child(format!("Frame {} / {count}",active+1))))
        .child(rule())
        .child(div().flex().flex_col().gap(px(3.)).flex_shrink_0()
            .child(div().flex().items_center().justify_between().children([(Icon::Plus,"New frame"),(Icon::Copy,"Duplicate frame"),(Icon::Trash,"Delete frame")].into_iter().enumerate().map(|(i,(kind,label))|{
                let model=model.clone();
                glyph(label,kind,label,false).when(i==2 && count==1,|el|el.opacity(0.3).cursor_default()).on_click(move|_,_,cx|{
                    if i==2 && count==1 {return;}
                    model.update(cx,|m,cx|m.edit_sprite(cx,|d|{
                        if i==2 {d.delete_frame(d.active_frame);}else{d.add_frame(i==1);}
                    }));
                })
            })))
            .child(button("onion",m.sprite.onion_skin).h(px(24.)).text_size(px(13.)).child("Onion skin").on_click(move|_,_,cx|onion.update(cx,|m,cx|{
                m.sprite.onion_skin=!m.sprite.onion_skin;m.refresh_sprite_render(cx);
            }))))
        .child(rule())
        .child(div().flex().flex_1().min_w_0().gap(px(6.)).overflow_hidden()
            .children((start..(start+page_size).min(count)).map(|i|{
                let model=model.clone();
                let preview=rgba_to_render_image(&sample_frame_at(doc,i,&xs,&ys));
                let selected=active==i;
                button(format!("frame-{i}"),selected).border_1().border_color(if selected {theme::primary()}else{theme::border_subtle()})
                    .h(px(54.)).w(px(97.)).px(px(5.)).gap(px(6.))
                    .child(div().flex().size(px(40.)).items_center().justify_center().bg(theme::bg())
                        .child(img(preview).w(px(xs.len() as f32)).h(px(ys.len() as f32))))
                    .child(div().flex().flex_col().min_w_0().child(format!("{}",i+1))
                        .child(div().text_color(theme::muted_fg()).text_size(px(11.)).truncate().child(format!("{}ms",doc.frames[i].duration_ms))))
                    .on_click(move|_,_,cx|model.update(cx,|m,cx|{
                        m.stop_playback();
                        if let Some(d)=&mut m.sprite.doc { d.active_frame=i; }
                        m.refresh_sprite_render(cx);
                    }))
            })))
        .child(div().flex().flex_col().gap(px(5.)).items_center().child(div().text_size(px(12.)).text_color(theme::muted_fg()).child("Duration"))
            .child(button("speed",false).child(format!("{ms} ms")).tooltip(hint("Cycle frame duration")).on_click(move |_,_,cx|speed.update(cx,|m,cx|m.edit_sprite(cx,|d|{
                d.frames[active].duration_ms=match ms {50=>80,80=>100,100=>150,150=>200,200=>300,_=>50};
            })))))
        .child(div().w(px(152.)).flex_shrink_0().flex().flex_col().gap(px(5.))
            .child(button("tag",false).h(px(26.)).text_size(px(13.)).child("+ Tag to end")
                .on_click(move|_,_,cx|tag.update(cx,|m,cx|{
                    m.sprite.push_undo();
                    let n=m.sprite.doc.as_ref().map_or(1,|d|d.tags.len()+1);
                    m.sprite.add_tag_for_active(format!("clip_{n}"));cx.notify();
                })))
            .child(div().id("tags").flex().items_center().overflow_x_scroll().gap(px(4.)).h(px(24.))
                .when(doc.tags.is_empty(),|el|el.child(div().w_full().text_center().text_size(px(12.)).text_color(theme::muted_fg()).child("No tags")))
                .children(doc.tags.iter().enumerate().map(|(i,t)|{
                    let model=model.clone();
                    button(format!("tag-{i}"),false).h(px(22.)).text_size(px(12.)).tooltip(hint("Remove tag"))
                        .child(format!("{}  {}-{} ×",t.name,t.from_frame+1,t.to_frame+1))
                        .on_click(move|_,_,cx|model.update(cx,|m,cx|m.edit_sprite(cx,|d|{d.tags.remove(i);})))
                }))))
        .into_any_element()
}
