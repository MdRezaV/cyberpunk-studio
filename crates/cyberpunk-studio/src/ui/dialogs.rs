//! Modal dialogs: Save/Rename Preset and Export Image.

use crate::backend::{export_gif_loop_in, export_image_in, export_rgba_scaled_in};
use crate::export::{encode_sprite_gif, write_atomic, write_sprite_sheet, ExportScale};
use cyberpunk_engine::SheetLayout;
use crate::state::StudioModel;
use crate::theme;
use crate::ui::param_control::render_switch;
use crate::ui::text_input::{TextInput, TextInputEvent};
use gpui::{
    canvas, div, prelude::*, px, Bounds, Context, Entity, MouseButton, MouseMoveEvent, Pixels,
    Render, SharedString, Subscription, Window,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum PresetDialogMode {
    Save,
    Rename(String),
}

pub struct PresetDialog {
    model: Entity<StudioModel>,
    mode: PresetDialogMode,
    input: Entity<TextInput>,
    _sub: Subscription,
    on_close: Box<dyn Fn(&mut Window, &mut gpui::App)>,
}

impl PresetDialog {
    pub fn new(
        model: Entity<StudioModel>,
        mode: PresetDialogMode,
        on_close: impl Fn(&mut Window, &mut gpui::App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial = match &mode {
            PresetDialogMode::Save => String::new(),
            PresetDialogMode::Rename(name) => name.clone(),
        };
        let input = cx.new(|cx| {
            let mut ti = TextInput::new("My neon look", cx).with_max_len(64);
            ti.set_text(initial, cx);
            ti.focus(window, cx);
            ti
        });
        let sub = cx.subscribe_in(&input, window, |this, _input, event, window, cx| {
            if let TextInputEvent::Submitted(_) = event {
                this.confirm(window, cx);
            }
        });

        Self {
            model,
            mode,
            input,
            _sub: sub,
            on_close: Box::new(on_close),
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.input.read(cx).text().trim().to_string();
        if name.is_empty() || name.chars().count() > 64 {
            return;
        }
        match &self.mode {
            PresetDialogMode::Save => {
                self.model.update(cx, |m, cx| m.save_preset(&name, cx));
            }
            PresetDialogMode::Rename(old) => {
                let old = old.clone();
                self.model
                    .update(cx, |m, cx| m.rename_preset(&old, &name, cx));
            }
        }
        (self.on_close)(window, cx);
    }
}

impl Render for PresetDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let trimmed = self.input.read(cx).text().trim().to_string();
        let valid = !trimmed.is_empty() && trimmed.chars().count() <= 64;
        let (title, desc, confirm_label) = match &self.mode {
            PresetDialogMode::Save => (
                "Save preset",
                "Store the current effect settings as a preset.",
                "Save",
            ),
            PresetDialogMode::Rename(_) => (
                "Rename preset",
                "Choose a new name for the preset.",
                "Rename",
            ),
        };

        div()
            .id("preset-dialog-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::overlay_scrim())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(px(360.0))
                    .p(px(20.0))
                    .bg(theme::surface())
                    .border_2()
                    .border_color(theme::border())
                    .shadow(theme::pixel_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::fg())
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::muted_fg())
                                    .child(desc),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::muted_fg())
                                    .child("Preset name"),
                            )
                            .child(self.input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("preset-cancel")
                                    .h(px(30.0))
                                    .px(px(12.0))
                                    .bg(theme::bg())
                                    .border_2()
                                    .border_color(theme::border())
                                    .shadow(theme::pixel_shadow_sm())
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .text_color(theme::muted_fg())
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(theme::accent())
                                            .border_color(theme::primary())
                                            .text_color(theme::fg())
                                    })
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        (this.on_close)(window, cx);
                                    }))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("preset-confirm")
                                    .h(px(30.0))
                                    .px(px(14.0))
                                    .border_2()
                                    .border_color(if valid {
                                        theme::primary()
                                    } else {
                                        theme::border_subtle()
                                    })
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .bg(if valid {
                                        theme::primary()
                                    } else {
                                        theme::card_muted()
                                    })
                                    .text_color(if valid {
                                        theme::primary_fg()
                                    } else {
                                        theme::muted_fg_dim()
                                    })
                                    .when(valid, |el| {
                                        el.shadow(theme::pixel_shadow_sm())
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(theme::primary_hover())
                                                    .border_color(theme::primary_hover())
                                            })
                                            .on_click(cx.listener(|this, _ev, window, cx| {
                                                this.confirm(window, cx);
                                            }))
                                    })
                                    .child(confirm_label),
                            ),
                    ),
            )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportFormatKind {
    Png,
    Jpeg,
    Webp,
    Tiff,
    Bmp,
    GifLoop,
    SpriteSheet,
    Aseprite,
}

impl ExportFormatKind {
    fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Tiff => "TIFF",
            Self::Bmp => "BMP",
            Self::GifLoop => "GIF",
            Self::SpriteSheet => "Sheet",
            Self::Aseprite => "ASE",
        }
    }

    fn ext(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
            Self::GifLoop => "gif",
            Self::SpriteSheet => "png",
            Self::Aseprite => "aseprite",
        }
    }
}

pub struct ExportDialog {
    model: Entity<StudioModel>,
    format: ExportFormatKind,
    scale: ExportScale,
    quality: u8,
    preserve_exif: bool,
    target: Option<PathBuf>,
    confirm_overwrite: Option<PathBuf>,
    busy: bool,
    dragging_quality: bool,
    quality_bounds: Rc<Cell<Bounds<Pixels>>>,
    on_close: Box<dyn Fn(&mut Window, &mut gpui::App)>,
}

impl ExportDialog {
    pub fn new(
        model: Entity<StudioModel>,
        on_close: impl Fn(&mut Window, &mut gpui::App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = model.read(cx).settings.clone();
        Self {
            model,
            format: ExportFormatKind::Png,
            scale: ExportScale::X1,
            quality: settings.export_quality.clamp(10, 100),
            preserve_exif: settings.preserve_exif,
            target: None,
            confirm_overwrite: None,
            busy: false,
            dragging_quality: false,
            quality_bounds: Rc::new(Cell::new(Bounds::default())),
            on_close: Box::new(on_close),
        }
    }

    fn suggested_name(&self, cx: &gpui::App) -> String {
        let ext = self.format.ext();
        if let Some(img) = &self.model.read(cx).image {
            let stem = PathBuf::from(&img.name)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "image".into());
            format!("{stem}-cyberpunk.{ext}")
        } else {
            format!("cyberpunk.{ext}")
        }
    }

    fn choose_target(&mut self, cx: &mut Context<Self>) {
        let suggested = self.suggested_name(cx);
        let ext = self.format.ext();
        let label = self.format.label();
        let start_dir = self
            .model
            .read(cx)
            .settings
            .last_export_dir
            .as_ref()
            .map(PathBuf::from);

        cx.spawn(async move |this, cx| {
            let mut dialog = rfd::AsyncFileDialog::new()
                .set_file_name(&suggested)
                .add_filter(label, &[ext]);
            if let Some(dir) = start_dir {
                if dir.exists() {
                    dialog = dialog.set_directory(dir);
                }
            }
            if let Some(file) = dialog.save_file().await {
                let path = file.path().to_path_buf();
                let _ = this.update(cx, |dlg, cx| {
                    dlg.target = Some(path);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.target.clone() else {
            self.choose_target(cx);
            return;
        };
        if path.exists() {
            self.confirm_overwrite = Some(path);
            cx.notify();
            return;
        }
        self.write_export(path, window, cx);
    }

    fn write_export(&mut self, path: PathBuf, _window: &mut Window, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();

        let (backend, state_json, quality, preserve_exif, scale, sprite_doc, sprite_active, apply_fx) = {
            let m = self.model.read(cx);
            (
                m.backend.clone(),
                m.state.to_json(),
                self.quality,
                self.preserve_exif,
                self.scale,
                m.sprite.doc.clone(),
                m.sprite.active,
                m.sprite.apply_fx_to_sprite,
            )
        };
        let model = self.model.clone();

        let format_kind = self.format;
        let scale_factor: u32 = match scale {
            ExportScale::X2 => 2,
            ExportScale::X4 => 4,
            ExportScale::X8 => 8,
            ExportScale::X16 => 16,
            _ => 1,
        };
        cx.spawn(async move |this, cx| {
            let path_clone = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    if format_kind == ExportFormatKind::Aseprite {
                        let doc = sprite_doc
                            .ok_or_else(|| "No sprite open for .aseprite export".to_string())?;
                        let bytes = cyberpunk_engine::encode_aseprite(&doc)?;
                        write_atomic(&path_clone, &bytes).map_err(|e| e.to_string())?;
                        return Ok(crate::backend::ExportInfo {
                            path: path_clone.to_string_lossy().to_string(),
                            bytes: bytes.len() as u64,
                        });
                    }
                    if format_kind == ExportFormatKind::SpriteSheet {
                        let doc = sprite_doc
                            .ok_or_else(|| "No sprite open for sprite sheet export".to_string())?;
                        let (png_b, json_b) = write_sprite_sheet(
                            &doc,
                            &path_clone,
                            SheetLayout::Horizontal,
                            0,
                            scale_factor,
                        )
                        .map_err(|e| e.to_string())?;
                        return Ok(crate::backend::ExportInfo {
                            path: format!("{} (+ .json)", path_clone.to_string_lossy()),
                            bytes: png_b + json_b,
                        });
                    }
                    if format_kind == ExportFormatKind::GifLoop {
                        if let Some(doc) = sprite_doc.filter(|_| sprite_active) {
                            let fx = if apply_fx {
                                Some(cyberpunk_engine::StudioState::from_json(&state_json))
                            } else {
                                None
                            };
                            let bytes = encode_sprite_gif(&doc, fx.as_ref(), scale_factor)
                                .map_err(|e| e.to_string())?;
                            write_atomic(&path_clone, &bytes).map_err(|e| e.to_string())?;
                            return Ok(crate::backend::ExportInfo {
                                path: path_clone.to_string_lossy().to_string(),
                                bytes: bytes.len() as u64,
                            });
                        }
                        return export_gif_loop_in(&backend, &state_json, &path_clone, 12, 10);
                    }
                    if let Some(doc) = sprite_doc.filter(|_| sprite_active) {
                        let mut rgba = doc.composite_frame(doc.active_frame);
                        if apply_fx {
                            let st = cyberpunk_engine::StudioState::from_json(&state_json);
                            rgba = cyberpunk_engine::process_state_rgba(&rgba, &st);
                        }
                        return export_rgba_scaled_in(
                            &rgba,
                            &path_clone,
                            quality,
                            scale,
                            None,
                            false,
                        );
                    }
                    if scale != ExportScale::X1 {
                        if let Some(loaded) = backend.session.get() {
                            let st = cyberpunk_engine::StudioState::from_json(&state_json);
                            let rgba = cyberpunk_engine::process_state_rgba(&loaded.rgba, &st);
                            return export_rgba_scaled_in(
                                &rgba,
                                &path_clone,
                                quality,
                                scale,
                                loaded.exif.as_deref(),
                                preserve_exif,
                            );
                        }
                    }
                    export_image_in(&backend, &state_json, &path_clone, quality, preserve_exif)
                })
                .await;

            let _ = this.update(cx, |dlg, cx| {
                dlg.busy = false;
                match result {
                    Ok(info) => {
                        let parent = path
                            .parent()
                            .map(|p| p.to_string_lossy().to_string());
                        model.update(cx, |m, cx| {
                            m.status = format!(
                                "Exported to {} ({} kB)",
                                info.path,
                                (info.bytes / 1024).max(1)
                            );
                            m.update_export_settings(quality, preserve_exif, parent);
                            cx.notify();
                        });
                        dlg.target = None;
                        cx.notify();
                    }
                    Err(err) => {
                        model.update(cx, |m, cx| {
                            m.status = format!("Export failed: {err}");
                            cx.notify();
                        });
                    }
                }
            });
        })
        .detach();
    }

    fn set_quality_from_x(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.quality_bounds.get();
        let w = f32::from(bounds.size.width) as f64;
        if w <= 0.0 {
            return;
        }
        let ratio = ((f32::from(x - bounds.origin.x) as f64) / w).clamp(0.0, 1.0);
        self.quality = (10.0 + ratio * 90.0).round().clamp(10.0, 100.0) as u8;
        cx.notify();
    }
}

impl Render for ExportDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_image = {
            let m = self.model.read(cx);
            m.image.is_some() || m.sprite.doc.is_some()
        };
        let quality_applies = self.format != ExportFormatKind::Png;
        let q_ratio = ((self.quality as f32 - 10.0) / 90.0).clamp(0.0, 1.0);
        let q_bounds = self.quality_bounds.clone();

        div()
            .id("export-dialog-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::overlay_scrim())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(px(420.0))
                    .p(px(20.0))
                    .bg(theme::surface())
                    .border_2()
                    .border_color(theme::border())
                    .shadow(theme::pixel_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme::fg())
                                    .child("Export image"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::muted_fg())
                                    .child("The image is rendered at the full resolution of the source."),
                            ),
                    )
                    // Format selector
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::muted_fg())
                                    .child("Format"),
                            )
                            .child(
                                div().flex().flex_wrap().gap(px(6.0)).children(
                                    [
                                        ExportFormatKind::Png,
                                        ExportFormatKind::Jpeg,
                                        ExportFormatKind::Webp,
                                        ExportFormatKind::Tiff,
                                        ExportFormatKind::Bmp,
                                        ExportFormatKind::GifLoop,
                                        ExportFormatKind::SpriteSheet,
                                        ExportFormatKind::Aseprite,
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, fmt)| {
                                        let active = self.format == fmt;
                                        div()
                                            .id(SharedString::from(format!("fmt-{i}")))
                                            .flex_1()
                                            .h(px(30.0))
                                            .border_2()
                                            .border_color(if active {
                                                theme::primary()
                                            } else {
                                                theme::border()
                                            })
                                            .bg(if active {
                                                theme::primary()
                                            } else {
                                                theme::input_bg()
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(11.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .whitespace_nowrap()
                                            .text_color(if active {
                                                theme::primary_fg()
                                            } else {
                                                theme::muted_fg()
                                            })
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                                this.format = fmt;
                                                cx.notify();
                                            }))
                                            .child(fmt.label())
                                    }),
                                ),
                            ),
                    )
                    // Integer / pixel-art upscale selector
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::muted_fg())
                                    .child("Pixel Scale / Upscaler"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.0))
                                    .children(
                                        [
                                            ExportScale::X1,
                                            ExportScale::X2,
                                            ExportScale::X4,
                                            ExportScale::X8,
                                            ExportScale::X16,
                                            ExportScale::Scale2x,
                                            ExportScale::Scale3x,
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        .map(|(i, sc)| {
                                            let active = self.scale == sc;
                                            div()
                                                .id(SharedString::from(format!("escale-{i}")))
                                                .flex_1()
                                                .h(px(26.0))
                                                .border_2()
                                                .border_color(if active {
                                                    theme::primary()
                                                } else {
                                                    theme::border()
                                                })
                                                .bg(if active {
                                                    theme::primary()
                                                } else {
                                                    theme::input_bg()
                                                })
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(10.0))
                                                .text_color(if active {
                                                    theme::primary_fg()
                                                } else {
                                                    theme::muted_fg()
                                                })
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.scale = sc;
                                                    cx.notify();
                                                }))
                                                .child(sc.label())
                                        }),
                                    ),
                            ),
                    )
                    // Quality slider
                    .when(quality_applies, |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(theme::muted_fg())
                                                .child("Quality"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(theme::fg())
                                                .child(format!("{}%", self.quality)),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("export-quality-slider")
                                        .relative()
                                        .h(px(20.0))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, ev: &gpui::MouseDownEvent, _, cx| {
                                                this.dragging_quality = true;
                                                this.set_quality_from_x(ev.position.x, cx);
                                            }),
                                        )
                                        .on_mouse_move(cx.listener(
                                            |this, ev: &MouseMoveEvent, _, cx| {
                                                if this.dragging_quality {
                                                    this.set_quality_from_x(ev.position.x, cx);
                                                }
                                            },
                                        ))
                                        .on_mouse_up(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, _| {
                                                this.dragging_quality = false;
                                            }),
                                        )
                                        .child(
                                            canvas(
                                                move |bounds, _, _| q_bounds.set(bounds),
                                                |_, _, _, _| {},
                                            )
                                            .absolute()
                                            .inset_0(),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(8.0))
                                                .bg(theme::input_bg())
                                                .border_1()
                                                .border_color(theme::border())
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .w(gpui::relative(q_ratio))
                                                        .bg(theme::primary()),
                                                ),
                                        ),
                                ),
                        )
                    })
                    // Keep EXIF
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(12.0))
                            .py(px(8.0))
                            .bg(theme::input_bg())
                            .border_2()
                            .border_color(theme::border())
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::fg())
                                    .child("Keep the EXIF metadata"),
                            )
                            .child(render_switch(
                                SharedString::from("export-exif-switch"),
                                self.preserve_exif,
                                {
                                    let entity = cx.entity().clone();
                                    move |_window, cx| {
                                        entity.update(cx, |this, cx| {
                                            this.preserve_exif = !this.preserve_exif;
                                            cx.notify();
                                        });
                                    }
                                },
                            )),
                    )
                    // Target file
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme::muted_fg())
                                    .child("Target file"),
                            )
                            .child(
                                div()
                                    .id("export-choose-target")
                                    .w_full()
                                    .h(px(32.0))
                                    .px(px(10.0))
                                    .bg(theme::input_bg())
                                    .border_2()
                                    .border_color(theme::border())
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.0))
                                    .text_color(if self.target.is_some() {
                                        theme::fg()
                                    } else {
                                        theme::muted_fg()
                                    })
                                    .cursor_pointer()
                                    .hover(|s| s.border_color(theme::primary()))
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.choose_target(cx);
                                    }))
                                    .child(div().truncate().child(
                                        self.target
                                            .as_ref()
                                            .map(|p| p.to_string_lossy().to_string())
                                            .unwrap_or_else(|| "Choose a file...".into()),
                                    )),
                            ),
                    )
                    // Overwrite confirmation inline banner
                    .when_some(self.confirm_overwrite.clone(), |el, path| {
                        let path_confirm = path.clone();
                        el.child(
                            div()
                                .p(px(10.0))
                                .bg(theme::card_muted())
                                .border_2()
                                .border_color(theme::destructive())
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(theme::fg())
                                        .child(format!(
                                            "{} already exists. Replace it?",
                                            path.display()
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .id("overwrite-cancel")
                                                .px(px(10.0))
                                                .py(px(4.0))
                                                .border_1()
                                                .border_color(theme::border())
                                                .text_size(px(11.0))
                                                .text_color(theme::muted_fg())
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.confirm_overwrite = None;
                                                    cx.notify();
                                                }))
                                                .child("Cancel"),
                                        )
                                        .child(
                                            div()
                                                .id("overwrite-ok")
                                                .px(px(10.0))
                                                .py(px(4.0))
                                                .bg(theme::destructive())
                                                .border_2()
                                                .border_color(theme::destructive())
                                                .text_size(px(11.0))
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(theme::primary_fg())
                                                .cursor_pointer()
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.confirm_overwrite = None;
                                                        this.write_export(
                                                            path_confirm.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    },
                                                ))
                                                .child("Overwrite"),
                                        ),
                                ),
                        )
                    })
                    // Footer buttons
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("export-cancel")
                                    .h(px(30.0))
                                    .px(px(12.0))
                                    .bg(theme::bg())
                                    .border_2()
                                    .border_color(theme::border())
                                    .shadow(theme::pixel_shadow_sm())
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .text_color(theme::muted_fg())
                                    .cursor_pointer()
                                    .hover(|s| {
                                        s.bg(theme::accent())
                                            .border_color(theme::primary())
                                            .text_color(theme::fg())
                                    })
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        (this.on_close)(window, cx);
                                    }))
                                    .child("Close"),
                            )
                            .child(
                                div()
                                    .id("export-go")
                                    .h(px(30.0))
                                    .px(px(14.0))
                                    .border_2()
                                    .border_color(if !self.busy && has_image {
                                        theme::primary()
                                    } else {
                                        theme::border_subtle()
                                    })
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .bg(if !self.busy && has_image {
                                        theme::primary()
                                    } else {
                                        theme::card_muted()
                                    })
                                    .text_color(if !self.busy && has_image {
                                        theme::primary_fg()
                                    } else {
                                        theme::muted_fg_dim()
                                    })
                                    .when(!self.busy && has_image, |el| {
                                        el.shadow(theme::pixel_shadow_sm())
                                            .cursor_pointer()
                                            .hover(|s| {
                                                s.bg(theme::primary_hover())
                                                    .border_color(theme::primary_hover())
                                            })
                                            .on_click(cx.listener(|this, _ev, window, cx| {
                                                this.start_export(window, cx);
                                            }))
                                    })
                                    .child(if self.busy { "Exporting..." } else { "Export" }),
                            ),
                    ),
            )
    }
}

/// Dialog for creating a new blank pixel-art sprite document.
pub struct NewSpriteDialog {
    model: Entity<StudioModel>,
    width: u32,
    height: u32,
    on_close: Box<dyn Fn(&mut Window, &mut gpui::App)>,
}

impl NewSpriteDialog {
    pub fn new(
        model: Entity<StudioModel>,
        on_close: impl Fn(&mut Window, &mut gpui::App) + 'static,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            model,
            width: 32,
            height: 32,
            on_close: Box::new(on_close),
        }
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (w, h) = (self.width.clamp(1, 1024), self.height.clamp(1, 1024));
        self.model.update(cx, |m, cx| m.new_blank_sprite(w, h, cx));
        (self.on_close)(window, cx);
    }
}

impl Render for NewSpriteDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let presets = [(16u32, 16u32), (32, 32), (64, 64), (128, 128), (256, 256), (32, 48)];
        div()
            .id("new-sprite-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::overlay_scrim())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(px(380.0))
                    .p(px(20.0))
                    .bg(theme::surface())
                    .border_2()
                    .border_color(theme::border())
                    .shadow(theme::pixel_shadow())
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(theme::fg())
                            .child("NEW PIXEL SPRITE"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme::muted_fg())
                            .child("Choose a canvas size (transparent RGBA background)."),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(presets.into_iter().map(|(pw, ph)| {
                                let active = self.width == pw && self.height == ph;
                                div()
                                    .id(SharedString::from(format!("ns-{pw}x{ph}")))
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .border_2()
                                    .border_color(if active {
                                        theme::primary()
                                    } else {
                                        theme::border()
                                    })
                                    .bg(if active {
                                        theme::primary()
                                    } else {
                                        theme::input_bg()
                                    })
                                    .text_size(px(11.0))
                                    .text_color(if active {
                                        theme::primary_fg()
                                    } else {
                                        theme::fg()
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.width = pw;
                                        this.height = ph;
                                        cx.notify();
                                    }))
                                    .child(format!("{pw}x{ph}"))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ns-cancel")
                                    .h(px(30.0))
                                    .px(px(12.0))
                                    .border_2()
                                    .border_color(theme::border())
                                    .bg(theme::card_muted())
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .text_color(theme::fg())
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, w, cx| {
                                        (this.on_close)(w, cx);
                                    }))
                                    .child("Cancel"),
                            )
                            .child(
                                div()
                                    .id("ns-create")
                                    .h(px(30.0))
                                    .px(px(14.0))
                                    .border_2()
                                    .border_color(theme::primary())
                                    .bg(theme::primary())
                                    .flex()
                                    .items_center()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::primary_fg())
                                    .shadow(theme::pixel_shadow_sm())
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, w, cx| {
                                        this.create(w, cx);
                                    }))
                                    .child(format!("Create {}x{}", self.width, self.height)),
                            ),
                    ),
            )
    }
}
