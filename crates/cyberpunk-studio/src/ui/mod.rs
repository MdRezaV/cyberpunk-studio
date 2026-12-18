//! Root GPUI view for Cyberpunk Studio.

pub mod canvas;
pub mod dialogs;
pub mod effect_panel;
pub mod library_panel;
pub mod param_control;
pub mod status_bar;
pub mod text_input;
pub mod toolbar;

use crate::actions::{
    ClearAll, CloseDialog, CopyImage, ExportImage, OpenImage, PasteImage, RandomizeEffects, Redo,
    ResetAll, SavePreset, ToggleEyedropper, ToggleFocus, ToggleHistogram, ToggleWipe, Undo,
    ViewOriginal, ViewProcessed, ViewSplit, ViewWipe, ZoomActual, ZoomFit, ZoomIn, ZoomOut,
};
use crate::state::{create_studio_model, is_supported_image_path, save_window_size, StudioModel};
use crate::theme;
use crate::ui::canvas::CanvasView;
use crate::ui::dialogs::{ExportDialog, PresetDialog, PresetDialogMode};
use crate::ui::effect_panel::EffectPanel;
use crate::ui::library_panel::LibraryPanel;
use crate::ui::status_bar::render_status_bar;
use crate::ui::toolbar::render_toolbar;
use gpui::{
    div, prelude::*, px, Context, Entity, ExternalPaths, FocusHandle, Focusable, Render,
    Subscription, Window,
};

pub struct StudioView {
    focus_handle: FocusHandle,
    model: Entity<StudioModel>,
    canvas: Entity<CanvasView>,
    library: Entity<LibraryPanel>,
    effects: Entity<EffectPanel>,
    export_dialog: Option<Entity<ExportDialog>>,
    preset_dialog: Option<Entity<PresetDialog>>,
    _model_sub: Subscription,
    _bounds_sub: Subscription,
}

impl Focusable for StudioView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl StudioView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let model = create_studio_model(cx);
        let canvas = cx.new(|cx| CanvasView::new(model.clone(), cx));
        let effects = cx.new(|cx| EffectPanel::new(model.clone(), cx));

        let view_entity = cx.entity().clone();
        let model_for_lib = model.clone();
        let library = cx.new(|cx| {
            LibraryPanel::new(
                model_for_lib,
                move |name, window, cx| {
                    view_entity.update(cx, |this, cx| {
                        this.open_preset_dialog(PresetDialogMode::Rename(name), window, cx);
                    });
                },
                cx,
            )
        });

        let _model_sub = cx.observe(&model, |_this, _model, cx| {
            cx.notify();
        });

        let backend = model.read(cx).backend.clone();
        let _bounds_sub = cx.observe_window_bounds(window, move |_, window, _| {
            let bounds = window.bounds();
            let w = f32::from(bounds.size.width).round() as u32;
            let h = f32::from(bounds.size.height).round() as u32;
            save_window_size(&backend, w, h);
        });

        Self {
            focus_handle,
            model,
            canvas,
            library,
            effects,
            export_dialog: None,
            preset_dialog: None,
            _model_sub,
            _bounds_sub,
        }
    }

    fn open_file_dialog(&mut self, cx: &mut Context<Self>) {
        let model = self.model.clone();
        cx.spawn(async move |_this, cx| {
            let file = rfd::AsyncFileDialog::new()
                .add_filter(
                    "Images",
                    &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff"],
                )
                .pick_file()
                .await;
            if let Some(handle) = file {
                let path = handle.path().to_path_buf();
                let _ = model.update(cx, |m, cx| {
                    m.open_path(path, false, cx);
                });
            }
        })
        .detach();
    }

    fn open_export_dialog(&mut self, cx: &mut Context<Self>) {
        if self.model.read(cx).image.is_none() {
            return;
        }
        let view_entity = cx.entity().clone();
        let model = self.model.clone();
        let dlg = cx.new(|cx| {
            ExportDialog::new(
                model,
                move |_window, cx| {
                    view_entity.update(cx, |this, cx| {
                        this.export_dialog = None;
                        cx.notify();
                    });
                },
                cx,
            )
        });
        self.export_dialog = Some(dlg);
        cx.notify();
    }

    fn open_preset_dialog(
        &mut self,
        mode: PresetDialogMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view_entity = cx.entity().clone();
        let model = self.model.clone();
        let dlg = cx.new(|cx| {
            PresetDialog::new(
                model,
                mode,
                move |window, cx| {
                    view_entity.update(cx, |this, cx| {
                        this.preset_dialog = None;
                        this.focus_handle.focus(window, cx);
                        cx.notify();
                    });
                },
                window,
                cx,
            )
        });
        self.preset_dialog = Some(dlg);
        cx.notify();
    }
}

impl Render for StudioView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus_mode = self.model.read(cx).view.focus;

        div()
            .id("studio-root")
            .key_context("Studio")
            .track_focus(&self.focus_handle)
            .font_family(theme::FONT_FAMILY)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::bg())
            .text_color(theme::fg())
            // Actions
            .on_action(cx.listener(|this, _: &OpenImage, _w, cx| {
                this.open_file_dialog(cx);
            }))
            .on_action(cx.listener(|this, _: &ExportImage, _w, cx| {
                this.open_export_dialog(cx);
            }))
            .on_action(cx.listener(|this, _: &SavePreset, w, cx| {
                this.open_preset_dialog(PresetDialogMode::Save, w, cx);
            }))
            .on_action(cx.listener(|this, _: &Undo, _w, cx| {
                this.model.update(cx, |m, cx| m.undo(cx));
            }))
            .on_action(cx.listener(|this, _: &Redo, _w, cx| {
                this.model.update(cx, |m, cx| m.redo(cx));
            }))
            .on_action(cx.listener(|this, _: &ResetAll, _w, cx| {
                this.model.update(cx, |m, cx| m.reset_all(cx));
            }))
            .on_action(cx.listener(|this, _: &ClearAll, _w, cx| {
                this.model.update(cx, |m, cx| m.clear_all(cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleWipe, _w, cx| {
                this.model.update(cx, |m, cx| {
                    let next = if m.view.mode == "wipe" {
                        "processed"
                    } else {
                        "wipe"
                    };
                    m.set_view_mode(next, cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ViewOriginal, _w, cx| {
                this.model.update(cx, |m, cx| m.set_view_mode("original", cx));
            }))
            .on_action(cx.listener(|this, _: &ViewProcessed, _w, cx| {
                this.model.update(cx, |m, cx| m.set_view_mode("processed", cx));
            }))
            .on_action(cx.listener(|this, _: &ViewWipe, _w, cx| {
                this.model.update(cx, |m, cx| m.set_view_mode("wipe", cx));
            }))
            .on_action(cx.listener(|this, _: &ViewSplit, _w, cx| {
                this.model.update(cx, |m, cx| m.set_view_mode("side_by_side", cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleFocus, _w, cx| {
                this.model.update(cx, |m, cx| m.toggle_focus(cx));
            }))
            .on_action(cx.listener(|this, _: &PasteImage, _w, cx| {
                this.model.update(cx, |m, cx| m.paste_image_from_clipboard(cx));
            }))
            .on_action(cx.listener(|this, _: &CopyImage, _w, cx| {
                this.model.update(cx, |m, cx| m.copy_image_to_clipboard(cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleEyedropper, _w, cx| {
                this.model.update(cx, |m, cx| m.toggle_eyedropper(cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleHistogram, _w, cx| {
                this.model.update(cx, |m, cx| m.toggle_histogram(cx));
            }))
            .on_action(cx.listener(|this, _: &RandomizeEffects, _w, cx| {
                this.model.update(cx, |m, cx| m.randomize_effects(cx));
            }))
            .on_action(cx.listener(|this, _: &ZoomFit, _w, cx| {
                this.model.update(cx, |m, cx| m.set_zoom(true, 1.0, cx));
            }))
            .on_action(cx.listener(|this, _: &ZoomActual, _w, cx| {
                this.model.update(cx, |m, cx| m.set_zoom(false, 1.0, cx));
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, _w, cx| {
                this.model.update(cx, |m, cx| {
                    let base = if m.view.fit { 1.0 } else { m.view.zoom };
                    m.set_zoom(false, (base * 1.2).min(8.0), cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ZoomOut, _w, cx| {
                this.model.update(cx, |m, cx| {
                    let base = if m.view.fit { 1.0 } else { m.view.zoom };
                    m.set_zoom(false, (base / 1.2).max(0.1), cx);
                });
            }))
            .on_action(cx.listener(|this, _: &CloseDialog, w, cx| {
                if this.export_dialog.is_some() || this.preset_dialog.is_some() {
                    this.export_dialog = None;
                    this.preset_dialog = None;
                    this.focus_handle.focus(w, cx);
                    cx.notify();
                }
            }))
            // Drag and drop external image files
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _w, cx| {
                if let Some(path) = paths.paths().iter().find(|p| is_supported_image_path(p)) {
                    let p = path.clone();
                    this.model.update(cx, |m, cx| m.open_path(p, false, cx));
                }
            }))
            // Top toolbar
            .child(render_toolbar(&self.model, cx))
            // Main 3-column workspace
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(!focus_mode, |el| {
                        el.child(
                            div()
                                .w(px(264.0))
                                .h_full()
                                .flex_shrink_0()
                                .border_r_2()
                                .border_color(theme::border())
                                .child(self.library.clone()),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.canvas.clone()),
                    )
                    .when(!focus_mode, |el| {
                        el.child(
                            div()
                                .w(px(324.0))
                                .h_full()
                                .flex_shrink_0()
                                .border_l_2()
                                .border_color(theme::border())
                                .child(self.effects.clone()),
                        )
                    }),
            )
            // Bottom status bar
            .child(render_status_bar(&self.model, cx))
            // Modal dialogs
            .when_some(self.export_dialog.clone(), |el, dlg| el.child(dlg))
            .when_some(self.preset_dialog.clone(), |el, dlg| el.child(dlg))
    }
}
