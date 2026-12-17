//! Cyberpunk Studio — GPUI desktop application.

use cyberpunk_studio::actions::bind_keys;
use cyberpunk_studio::backend::default_config_dir;
use cyberpunk_studio::storage::Storage;
use cyberpunk_studio::ui::StudioView;
use gpui::{prelude::*, px, size, App, Bounds, WindowBounds, WindowOptions};

fn main() {
    let storage = Storage::new(default_config_dir());
    let saved_window = storage.load_window();
    let width = saved_window
        .map(|s| s.width.clamp(960, 3840) as f32)
        .unwrap_or(1360.0);
    let height = saved_window
        .map(|s| s.height.clamp(600, 2160) as f32)
        .unwrap_or(840.0);

    gpui_platform::application().run(move |cx: &mut App| {
        cyberpunk_studio::theme::register_fonts(cx);
        bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        cx.spawn(async move |cx| {
            let res = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |window, cx| {
                        window.set_window_title("Cyberpunk Studio");
                        cx.new(|cx| StudioView::new(window, cx))
                    },
                )
                .await;
            match res {
                Ok(_handle) => {
                    let _ = cx.update(|cx| cx.activate(true));
                }
                Err(err) => {
                    eprintln!("Failed to open window: {err:?}");
                }
            }
        })
        .detach();
    });
}
