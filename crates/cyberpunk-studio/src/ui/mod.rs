//! Root GPUI view for Cyberpunk Studio.

pub mod canvas;
mod controls;
pub mod dialogs;
pub mod effect_panel;
pub mod library_panel;
pub mod param_control;
pub mod pixel_panels;
pub mod status_bar;
pub mod text_input;
pub mod timeline;
pub mod toolbar;
mod viewport;

use crate::actions::*;
use crate::state::{create_studio_model, is_supported_image_path, save_window_size, StudioModel};
use crate::theme;
use crate::ui::canvas::CanvasView;
use crate::ui::dialogs::{ExportDialog, NewSpriteDialog, PresetDialog, PresetDialogMode};
use crate::ui::effect_panel::EffectPanel;
use crate::ui::library_panel::LibraryPanel;
use crate::ui::pixel_panels::{Inspector, render_tool_strip};
use crate::ui::status_bar::render_status_bar;
use crate::ui::timeline::render_timeline;
use crate::ui::toolbar::render_toolbar;
use cyberpunk_engine::tools::Tool;
use gpui::{
    div, prelude::*, px, Context, Entity, ExternalPaths, FocusHandle, Focusable, Render,
    Subscription, Window, StyleRefinement,
};

// Keep fixed panels out of the pointer/paint path. Their cached GPUI
// subtrees are invalidated by model notifications at command boundaries.
enum Panel {
    Tools(Entity<StudioModel>),
    Header(Entity<StudioModel>),
    Timeline(Entity<StudioModel>),
}

impl Render for Panel {
    fn render(&mut self, window:&mut Window, cx:&mut Context<Self>)->impl IntoElement {
        match self {
            Self::Tools(model)=>render_tool_strip(model,cx).into_any_element(),
            Self::Header(model)=>render_toolbar(model,window.viewport_size().width.into(),cx).into_any_element(),
            Self::Timeline(model)=>render_timeline(model,window.viewport_size().width.into(),cx).into_any_element(),
        }
    }
}

pub struct StudioView {
    tools: Entity<Panel>,
    header: Entity<Panel>,
    timeline: Entity<Panel>,
    inspector: Entity<Inspector>,
    focus_handle: FocusHandle,
    model: Entity<StudioModel>,
    canvas: Entity<CanvasView>,
    library: Entity<LibraryPanel>,
    effects: Entity<EffectPanel>,
    export_dialog: Option<Entity<ExportDialog>>,
    preset_dialog: Option<Entity<PresetDialog>>,
    new_sprite_dialog: Option<Entity<NewSpriteDialog>>,
    help: bool,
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
        let close_model=model.clone();
        window.on_window_should_close(cx,move|_,cx|{
            if !close_model.read(cx).sprite.is_dirty(){return true;}
            close_model.update(cx,|m,cx|{
                m.stop_playback();
                m.pending=Some(crate::state::Pending::Close);
                cx.notify();
            });
            false
        });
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

        let tools = cx.new(|_|Panel::Tools(model.clone()));
        let header = cx.new(|_|Panel::Header(model.clone()));
        let timeline = cx.new(|_|Panel::Timeline(model.clone()));
        let inspector = cx.new(|cx|Inspector::new(model.clone(),cx));
        let _model_sub = cx.observe(&model, |this: &mut Self, _model, cx| {
            gpui::App::notify(cx,this.tools.entity_id());
            gpui::App::notify(cx,this.inspector.entity_id());
            gpui::App::notify(cx,this.timeline.entity_id());
            gpui::App::notify(cx,this.header.entity_id());
            gpui::App::notify(cx,this.library.entity_id());
            gpui::App::notify(cx,this.effects.entity_id());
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
            new_sprite_dialog: None,
            help:false,
            tools,header,timeline,inspector,
            _model_sub,
            _bounds_sub,
        }
    }

    fn open_file_dialog(&mut self, cx: &mut Context<Self>) {
        let model = self.model.clone();
        cx.spawn(async move |_this, cx| {
            let file = rfd::AsyncFileDialog::new()
                .add_filter(
                    "Images & Aseprite",
                    &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "ase", "aseprite"],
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

    fn open_export_dialog(&mut self, save_sprite: bool, cx: &mut Context<Self>) {
        let m = self.model.read(cx);
        if if m.sprite.active { m.sprite.doc.is_none() } else { m.image.is_none() } {
            return;
        }
        let view_entity = cx.entity().clone();
        let model = self.model.clone();
        let dlg = cx.new(|cx| {
            ExportDialog::new(
                model, save_sprite,
                move |_window, cx| {
                    view_entity.update(cx, |this, cx| {
                        this.export_dialog = None;
                        cx.notify();
                    });
                },
                cx,
            )
        });
        self.model.update(cx,|m,_|m.stop_playback());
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

    fn open_new_sprite_dialog(&mut self, cx: &mut Context<Self>) {
        let view_entity = cx.entity().clone();
        let model = self.model.clone();
        let dlg = cx.new(|cx| {
            NewSpriteDialog::new(
                model,
                move |window, cx| {
                    view_entity.update(cx, |this, cx| {
                        this.new_sprite_dialog = None;
                        this.focus_handle.focus(window, cx);
                        cx.notify();
                    });
                },
                cx,
            )
        });
        self.new_sprite_dialog = Some(dlg);
        cx.notify();
    }
}

impl Render for StudioView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (focus_mode, sprite_active, show_timeline) = {
            let m = self.model.read(cx);
            (m.view.focus, m.sprite.active && m.sprite.doc.is_some(), m.sprite.show_timeline)
        };

        let pending=self.model.read(cx).pending.as_ref().map(|p|matches!(p,crate::state::Pending::Close));
        let modal = pending.is_some() || self.export_dialog.is_some() || self.preset_dialog.is_some() || self.new_sprite_dialog.is_some() || self.help;
        let width = f32::from(window.viewport_size().width);
        let scale = self.canvas.read(cx).current_scale(cx).0;
        div()
            .id("studio-root")
            .key_context(if modal { "Dialog" } else if sprite_active { "Studio Pixel" } else { "Studio FX" })
            .on_mouse_down(gpui::MouseButton::Left,cx.listener(move|this,_,w,cx|{
                if !modal {this.focus_handle.focus(w,cx);}
            }))
            .track_focus(&self.focus_handle)
            .font_family(theme::FONT_FAMILY)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::bg())
            .text_color(theme::fg())
            .text_size(px(14.))
            .on_action(cx.listener(|this, _: &ShowHelp, _, cx| {this.help=true;cx.notify();}))
            .on_action(cx.listener(|this, _: &SwapColors, _, cx|this.model.update(cx,|m,cx|{
                std::mem::swap(&mut m.sprite.fg_color,&mut m.sprite.bg_color);cx.notify();
            })))
            .on_action(cx.listener(|this, _: &BrushDown, _, cx|this.model.update(cx,|m,cx|{
                m.sprite.brush_size=m.sprite.brush_size.saturating_sub(1).max(1);cx.notify();
            })))
            .on_action(cx.listener(|this, _: &BrushUp, _, cx|this.model.update(cx,|m,cx|{
                m.sprite.brush_size=(m.sprite.brush_size+1).min(32);cx.notify();
            })))
            .on_action(cx.listener(|this, _: &ToggleTimeline, _, cx|this.model.update(cx,|m,cx|{
                m.sprite.show_timeline=!m.sprite.show_timeline;cx.notify();
            })))
            .on_action(cx.listener(|this, _: &ToggleChecks, _, cx|this.model.update(cx,|m,cx|{
                m.sprite.checkerboard=!m.sprite.checkerboard;cx.notify();
            })))
            .on_action(cx.listener(|this, _: &MoveTool, _, cx|this.model.update(cx,|m,cx|m.select_tool(Tool::Move,cx))))
            .on_action(cx.listener(|this, _: &ClearPixels, _, cx|this.model.update(cx,|m,cx|{
                if m.sprite.stroke_snapshot.is_none() && m.sprite.doc.as_ref().is_some_and(|d| d.selection.is_some()) {
                    m.sprite.clear_pixels();m.refresh_sprite_render(cx);
                }
            })))
            .on_action(cx.listener(|this, _: &Deselect, _, cx|this.model.update(cx,|m,cx|{
                if let Some(doc)=m.sprite.doc.as_mut(){doc.selection=None;cx.notify();}
            })))
            .on_action(cx.listener(|this, _: &PreviousFrame, _, cx|this.model.update(cx,|m,cx|m.change_frame(-1,cx))))
            .on_action(cx.listener(|this, _: &NextFrame, _, cx|this.model.update(cx,|m,cx|m.change_frame(1,cx))))
            // Actions
            .on_action(cx.listener(|this, _: &OpenImage, _w, cx| {
                this.open_file_dialog(cx);
            }))
            .on_action(cx.listener(|this, _: &NewSprite, _w, cx| {
                this.open_new_sprite_dialog(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSpriteMode, _w, cx| {
                this.model.update(cx, |m, cx| m.toggle_sprite_mode(cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleGrid, _w, cx| {
                this.model.update(cx, |m, cx| m.cycle_grid_size(cx));
            }))
            .on_action(cx.listener(|this, _: &ToggleTiled, _w, cx| {
                this.model.update(cx, |m, cx| m.toggle_tiled_preview(cx));
            }))
            .on_action(cx.listener(|this, _: &TogglePlayback, _w, cx| {
                this.model.update(cx, |m, cx| m.toggle_sprite_playback(cx));
            }))
            .on_action(cx.listener(|this, _: &ToolPencil, _w, cx| {
                this.model.update(cx, |m, cx| {
                    m.select_tool(Tool::Pencil,cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ToolEraser, _w, cx| {
                this.model.update(cx, |m, cx| {
                    m.select_tool(Tool::Eraser,cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ToolFill, _w, cx| {
                this.model.update(cx, |m, cx| {
                    m.select_tool(Tool::Fill,cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ToolLine, _w, cx| {
                this.model.update(cx, |m, cx| {
                    m.select_tool(Tool::Line,cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ToolRect, _w, cx| {
                this.model.update(cx, |m, cx| {
                    m.select_tool(Tool::Rect,cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ToolMarquee, _w, cx| {
                this.model.update(cx, |m, cx| {
                    m.select_tool(Tool::Marquee,cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ExportImage, _w, cx| {
                this.open_export_dialog(false,cx);
            }))
            .on_action(cx.listener(|this, _: &SavePreset, w, cx| {
                if this.model.read(cx).sprite.active {this.open_export_dialog(true,cx);} else {this.open_preset_dialog(PresetDialogMode::Save, w, cx);}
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
                let base = this.canvas.read(cx).current_scale(cx).0;
                this.model.update(cx, |m, cx| {
                    m.set_zoom(false, (base * 1.25).min(64.0), cx);
                });
            }))
            .on_action(cx.listener(|this, _: &ZoomOut, _w, cx| {
                let base = this.canvas.read(cx).current_scale(cx).0;
                this.model.update(cx, |m, cx| {
                    m.set_zoom(false, (base / 1.25).max(0.001), cx);
                });
            }))
            .on_action(cx.listener(|this, _: &CloseDialog, w, cx| {
                if this.model.read(cx).pending.is_some(){
                    this.model.update(cx,|m,cx|{m.pending=None;cx.notify();});
                } else if this.help || this.export_dialog.is_some()
                    || this.preset_dialog.is_some()
                    || this.new_sprite_dialog.is_some()
                {
                    this.help = false;
                    this.export_dialog = None;
                    this.preset_dialog = None;
                    this.new_sprite_dialog = None;
                    this.focus_handle.focus(w, cx);
                    cx.notify();
                } else if !this.focus_handle.is_focused(w) {
                    this.focus_handle.focus(w,cx);
                    cx.notify();
                } else {
                    this.model.update(cx,|m,cx|{
                        if m.sprite.stroke_snapshot.is_some() {m.sprite.cancel_stroke();m.refresh_sprite_render(cx);}
                        else if m.sprite.active && m.sprite.doc.as_ref().is_some_and(|d|d.selection.is_some()) {
                            if let Some(doc) = m.sprite.doc.as_mut(){doc.selection=None;}
                            cx.notify();
                        } else if m.view.focus {m.toggle_focus(cx);}
                        else if m.eyedropper {m.toggle_eyedropper(cx);}
                    });
                }
            }))
            // Drag and drop external image files
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, _w, cx| {
                if modal {return;}
                if let Some(path) = paths.paths().iter().find(|p| is_supported_image_path(p)) {
                    let p = path.clone();
                    this.model.update(cx, |m, cx| m.open_path(p, false, cx));
                }
            }))
            // Top toolbar
            .child(self.header.clone().cached(StyleRefinement::default().w_full().h(px(104.)).flex_shrink_0()))
            // Main 3-column workspace
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(!focus_mode && !sprite_active, |el| {
                        el.child(
                            div()
                                .w(px(if width < 1100. {217.}else{260.}))
                                .h_full()
                                .flex_shrink_0()
                                .border_r_1()
                                .border_color(theme::border())
                                .child(self.library.clone().cached(StyleRefinement::default().size_full())),
                        )
                    })
                    .when(!focus_mode && sprite_active, |el| {
                        el.child(self.tools.clone().cached(StyleRefinement::default().w(px(176.)).h_full().flex_shrink_0()))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.canvas.clone()),
                    )
                    .when(!focus_mode && sprite_active, |el| {
                        el.child(self.inspector.clone().cached(StyleRefinement::default().w(px(282.)).h_full().flex_shrink_0()))
                    })
                    .when(!focus_mode && !sprite_active, |el| {
                        el.child(
                            div()
                                .w(px(if width < 1100. {298.}else{338.}))
                                .h_full()
                                .flex_shrink_0()
                                .border_l_1()
                                .border_color(theme::border())
                                .child(self.effects.clone().cached(StyleRefinement::default().size_full())),
                        )
                    }),
            )
            // Collapsible animation timeline in Sprite Editor mode
            .when(sprite_active && show_timeline && !focus_mode, |el| {
                el.child(self.timeline.clone().cached(StyleRefinement::default().w_full().h(px(76.)).flex_shrink_0()))
            })
            // Bottom status bar
            .child(render_status_bar(&self.model,scale,cx))
            .when(self.help, |el|el.child(dialogs::help()))
            // Modal dialogs
            .when_some(self.export_dialog.clone(), |el, dlg| el.child(dlg))
            .when_some(self.preset_dialog.clone(), |el, dlg| el.child(dlg))
            .when_some(self.new_sprite_dialog.clone(), |el, dlg| el.child(dlg))
            .when_some(pending,|el,closing|el.child(dialogs::discard(&self.model,closing)))
    }
}
