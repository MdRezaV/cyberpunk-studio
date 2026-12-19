use cyberpunk_engine::{sprite::{sample_frame_at, sample_frame_bgra}, LayerBlendMode, Selection, SpriteDocument, Tool};
use cyberpunk_studio::sprite_state::SpriteEditorState;
use image::Rgba;
use std::sync::Arc;

fn editor() -> SpriteEditorState {
    let mut state = SpriteEditorState::default();
    state.new_blank(32,32);
    state
}

fn pixel(s:&SpriteEditorState,x:u32,y:u32)->[u8;4] {
    s.doc.as_ref().unwrap().active_cel().unwrap().get_pixel(x,y).0
}

#[test]
fn coalesced_moves_are_continuous_and_one_undo_step() {
    for tool in [Tool::Pencil,Tool::Eraser,Tool::DitherBrush,Tool::ShadeBrush] {
        let mut s=editor();
        s.tool=tool;
        let before=[20,30,40,255];
        for x in 0..32 {
            s.doc.as_mut().unwrap().active_cel_mut().unwrap().put_pixel(x,12,Rgba(before));
        }
        s.begin_stroke(0,12,false);
        s.continue_stroke(17,12,false);
        s.continue_stroke(17,12,false);
        s.continue_stroke(31,12,false);
        s.end_stroke();
        for x in 0..32 {
            assert_ne!(pixel(&s,x,12),before,"{tool:?} missed pixel {x}");
            if tool==Tool::ShadeBrush {assert_eq!(pixel(&s,x,12),[38,48,58,255]);}
        }
        assert_eq!(s.past.len(),1);
        assert!(s.undo());
        assert_eq!(pixel(&s,17,12),before);
        assert!(s.redo());
        assert_ne!(pixel(&s,17,12),before);
    }
}

#[test]
fn perfect_corner_restores_old_pixels_including_mirrors_and_revisits(){
    let mut s=editor();
    s.symmetry.horizontal=true;
    let old=[22,11,76,240];
    s.doc.as_mut().unwrap().active_cel_mut().unwrap().put_pixel(2,1,Rgba(old));
    s.begin_stroke(1,1,false);
    s.continue_stroke(2,1,false);
    s.continue_stroke(2,2,false);
    assert_eq!(pixel(&s,2,1),old);
    assert_eq!(pixel(&s,29,1),[0;4]);
    assert_eq!(pixel(&s,29,2),s.fg_color);
    s.continue_stroke(2,3,false);
    s.continue_stroke(2,2,false);
    s.continue_stroke(3,2,false);
    assert_eq!(pixel(&s,2,2),s.fg_color);
    s.cancel_stroke();
    assert_eq!(pixel(&s,2,2),[0;4]);
    assert!(s.past.is_empty());
}

#[test]
fn no_op_and_locked_strokes_preserve_redo_and_clean_state(){
    let mut s=editor();
    s.begin_stroke(1,1,false);
    s.end_stroke();
    assert!(s.is_dirty());
    assert!(s.undo());
    s.begin_stroke(1,1,true);
    s.end_stroke();
    assert!(!s.is_dirty());
    s.doc.as_mut().unwrap().layers[0].locked=true;
    s.begin_stroke(1,1,false);
    s.end_stroke();
    assert_eq!(pixel(&s,1,1),[0;4]);
    assert!(s.past.is_empty());
    assert!(s.redo());
    assert_eq!(pixel(&s,1,1),s.fg_color);
    s.mark_saved();
    assert!(!s.is_dirty());
}

#[test]
fn selected_move_tracks_bounds_and_clear_is_undoable(){
    let mut s=editor();
    s.begin_stroke(4,4,false);
    s.continue_stroke(8,4,false);
    s.end_stroke();
    s.doc.as_mut().unwrap().selection=Some(Selection::rect(4,4,3,1));
    s.tool=Tool::Move;
    s.begin_stroke(6,4,false);
    s.continue_stroke(1,5,false);
    s.end_stroke();
    let sel=s.doc.as_ref().unwrap().selection.as_ref().unwrap();
    assert_eq!((sel.x,sel.y,sel.w,sel.h),(0,5,2,1));
    assert_eq!(pixel(&s,0,5),s.fg_color);
    s.clear_pixels();
    assert_eq!(pixel(&s,0,5),[0;4]);
    assert_eq!(pixel(&s,8,4),s.fg_color);
    assert!(s.undo());
    assert_eq!(pixel(&s,0,5),s.fg_color);
}

#[test]
fn previews_reset_only_the_editable_cel_and_snapshots_share_unchanged_frames(){
    let mut s=editor();
    let doc=s.doc.as_mut().unwrap();
    doc.add_frame(true);
    let original=doc.layers[0].cels[0].as_ref().unwrap().clone();
    assert!(Arc::ptr_eq(&original,doc.layers[0].cels[1].as_ref().unwrap()));
    s.tool=Tool::Line;
    s.begin_stroke(1,1,false);
    s.continue_stroke(9,1,false);
    s.continue_stroke(1,9,false);
    s.end_stroke();
    assert_eq!(pixel(&s,9,1),[0;4]);
    assert_eq!(pixel(&s,1,9),s.fg_color);
    assert!(Arc::ptr_eq(&original,s.past[0].layers[0].cels[0].as_ref().unwrap()));
    assert!(Arc::ptr_eq(&original,s.doc.as_ref().unwrap().layers[0].cels[0].as_ref().unwrap()));
    assert_eq!(original.get_pixel(1,9).0,[0;4]);
}

#[test]
fn nearest_view_matches_full_composite_for_all_blends_and_repeated_samples(){
    let mut doc=SpriteDocument::new_blank(4,4,"blend");
    doc.active_cel_mut().unwrap().put_pixel(1,2,Rgba([224,100,12,153]));
    doc.add_layer(None);
    let img=doc.active_cel_mut().unwrap();
    img.put_pixel(1,2,Rgba([91,183,113,111]));
    img.put_pixel(3,1,Rgba([43,17,99,255]));
    let xs=[1,1,3];
    let ys=[1,2,2];
    for &blend in LayerBlendMode::all(){
        doc.layers[1].blend_mode=blend;
        doc.layers[1].opacity=0.7;
        let full=doc.composite_frame(0);
        let view=sample_frame_at(&doc,0,&xs,&ys);
        let gpu=sample_frame_bgra(&doc,None,false,&xs,&ys);
        for (x,y,p) in view.enumerate_pixels(){
            assert_eq!(p,full.get_pixel(xs[x as usize],ys[y as usize]));
            assert_eq!(gpu.get_pixel(x,y).0,[p[2],p[1],p[0],p[3]]);
        }
    }
}

#[test]
fn flatten_preserves_every_frame(){
    let mut doc=SpriteDocument::new_blank(8,8,"animation");
    doc.active_cel_mut().unwrap().put_pixel(1,1,Rgba([200,106,19,255]));
    doc.add_frame(true);
    doc.add_layer(None);
    doc.active_cel_mut().unwrap().put_pixel(4,4,Rgba([136,51,34,255]));
    let original=[doc.composite_frame(0),doc.composite_frame(1)];
    doc.flatten_all();
    assert_eq!(doc.layers.len(),1);
    assert_eq!(original,[doc.composite_frame(0),doc.composite_frame(1)]);
}

#[test]
fn clipped_onion_skin_matches_full_composite(){
    let mut doc=SpriteDocument::new_blank(4,4,"frames");
    for i in 0..3 {
        if i>0 {doc.add_frame(false);}
        doc.active_cel_mut().unwrap().put_pixel(1,1,Rgba([i*42,79,220,110]));
    }
    for i in 0..3{
        doc.active_frame=i;
        let full=doc.composite_with_onion_skin(i,1,1,0.35);
        let p=full.get_pixel(1,1);
        let preview=sample_frame_bgra(&doc,None,true,&[1],&[1]);
        assert_eq!(preview.get_pixel(0,0).0,[p[2],p[1],p[0],p[3]]);
    }
}
