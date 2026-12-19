use cyberpunk_studio::sprite_state::SpriteEditorState;
use std::time::Instant;

// cargo test -p cyberpunk-studio --test stroke_perf -- --ignored --nocapture
#[test]
#[ignore = "manual timing check of pointer processing, excludes display and compositing"]
fn long_pencil_stroke() {
    let mut editor = SpriteEditorState::default();
    editor.new_blank(256, 256);
    let doc = editor.doc.as_mut().unwrap();
    for _ in 1..4 {
        doc.add_frame(true);
    }
    for _ in 1..4 {
        doc.duplicate_layer(doc.active_layer);
    }
    for count in [500, 2000] {
        let start = Instant::now();
        editor.begin_stroke(0, 0, false);
        for i in 1..=count {
            let x = if (i / 256) % 2 == 0 { i % 256 } else { 255 - i % 256 };
            editor.continue_stroke(x, i / 256, false);
        }
        editor.end_stroke();
        println!("{count} moves in {:?}", start.elapsed());
        assert!(editor.undo());
    }
}
