//! The library panel: built-in looks, custom presets, and recent files.

use crate::actions::SavePreset;
use crate::state::StudioModel;
use crate::theme;
use crate::ui::text_input::{TextInput, TextInputEvent};
use gpui::{
    div, img, prelude::*, px, Context, Entity, Render, RenderImage, SharedString, Subscription,
    Window,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct LibraryPanel {
    model: Entity<StudioModel>,
    search_input: Entity<TextInput>,
    filter: String,
    _sub: Subscription,
    on_rename: Box<dyn Fn(String, &mut Window, &mut gpui::App)>,
}

impl LibraryPanel {
    pub fn new(
        model: Entity<StudioModel>,
        on_rename: impl Fn(String, &mut Window, &mut gpui::App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| TextInput::new("Search presets...", cx));
        let sub = cx.subscribe(&search_input, |this, _input, event, cx| {
            if let TextInputEvent::Changed(text) = event {
                this.filter = text.clone();
                cx.notify();
            }
        });
        Self {
            model,
            search_input,
            filter: String::new(),
            _sub: sub,
            on_rename: Box::new(on_rename),
        }
    }
}

impl Render for LibraryPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (presets, thumbnails, recent_files) = {
            let m = self.model.read(cx);
            (
                m.presets.clone(),
                m.preset_thumbnails.clone(),
                m.settings.recent_files.clone(),
            )
        };

        let needle = self.filter.trim().to_lowercase();
        let builtins: Vec<_> = presets
            .iter()
            .filter(|p| p.builtin && (needle.is_empty() || p.name.to_lowercase().contains(&needle)))
            .cloned()
            .collect();
        let custom: Vec<_> = presets
            .iter()
            .filter(|p| {
                !p.builtin && (needle.is_empty() || p.name.to_lowercase().contains(&needle))
            })
            .cloned()
            .collect();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::bg())
            // Search header (48px to match effect panel header)
            .child(
                div()
                    .h(px(48.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .px(px(10.0))
                    .bg(theme::surface())
                    .border_b_2()
                    .border_color(theme::border())
                    .child(self.search_input.clone()),
            )
            // Scrollable content
            .child(
                div()
                    .id("library-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.0))
                    .pr(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    // Built-in looks
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::secondary())
                                    .child("BUILT-IN LOOKS"),
                            )
                            .child(render_builtin_grid(&builtins, &thumbnails, &self.model)),
                    )
                    // Custom presets
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(theme::secondary())
                                            .child("CUSTOM PRESETS"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .child({
                                                let model_imp = self.model.clone();
                                                div()
                                                    .id("import-preset-btn")
                                                    .px(px(6.0))
                                                    .py(px(3.0))
                                                    .bg(theme::bg())
                                                    .border_2()
                                                    .border_color(theme::border())
                                                    .text_size(px(10.0))
                                                    .text_color(theme::muted_fg())
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.border_color(theme::primary())
                                                            .text_color(theme::fg())
                                                    })
                                                    .on_click(move |_ev, _window, cx| {
                                                        let m = model_imp.clone();
                                                        cx.spawn(async move |cx| {
                                                            let file = rfd::AsyncFileDialog::new()
                                                                .add_filter("Preset JSON", &["json"])
                                                                .pick_file()
                                                                .await;
                                                            if let Some(handle) = file {
                                                                let path = handle.path().to_path_buf();
                                                                let _ = m.update(cx, |model, cx| {
                                                                    model.import_preset_file(&path, cx);
                                                                });
                                                            }
                                                        })
                                                        .detach();
                                                    })
                                                    .child("IMP")
                                            })
                                            .child({
                                                let model_exp = self.model.clone();
                                                div()
                                                    .id("export-preset-btn")
                                                    .px(px(6.0))
                                                    .py(px(3.0))
                                                    .bg(theme::bg())
                                                    .border_2()
                                                    .border_color(theme::border())
                                                    .text_size(px(10.0))
                                                    .text_color(theme::muted_fg())
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.border_color(theme::primary())
                                                            .text_color(theme::fg())
                                                    })
                                                    .on_click(move |_ev, _window, cx| {
                                                        let m = model_exp.clone();
                                                        cx.spawn(async move |cx| {
                                                            let file = rfd::AsyncFileDialog::new()
                                                                .set_file_name("cyberpunk_preset.json")
                                                                .add_filter("Preset JSON", &["json"])
                                                                .save_file()
                                                                .await;
                                                            if let Some(handle) = file {
                                                                let path = handle.path().to_path_buf();
                                                                let stem = path
                                                                    .file_stem()
                                                                    .and_then(|s| s.to_str())
                                                                    .unwrap_or("preset")
                                                                    .to_string();
                                                                let _ = m.update(cx, |model, cx| {
                                                                    model.export_preset_file(
                                                                        &stem, &path, cx,
                                                                    );
                                                                });
                                                            }
                                                        })
                                                        .detach();
                                                    })
                                                    .child("EXP")
                                            })
                                            .child(
                                                div()
                                                    .id("new-preset-btn")
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .bg(theme::primary())
                                                    .border_2()
                                                    .border_color(theme::primary())
                                                    .shadow(theme::pixel_shadow_sm())
                                                    .text_size(px(10.0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(theme::primary_fg())
                                                    .cursor_pointer()
                                                    .hover(|s| {
                                                        s.bg(theme::primary_hover())
                                                            .border_color(theme::primary_hover())
                                                    })
                                                    .on_click(|_ev, window, cx| {
                                                        window.dispatch_action(
                                                            Box::new(SavePreset),
                                                            cx,
                                                        );
                                                    })
                                                    .child("+ NEW"),
                                            ),
                                    ),
                            )
                            .child(if custom.is_empty() {
                                div()
                                    .p(px(12.0))
                                    .bg(theme::surface())
                                    .border_2()
                                    .border_color(theme::border())
                                    .shadow(theme::pixel_shadow())
                                    .text_size(px(11.0))
                                    .text_color(theme::muted_fg())
                                    .child("No custom presets yet. Adjust effects and save.")
                                    .into_any_element()
                            } else {
                                self.render_custom_list(&custom, cx).into_any_element()
                            }),
                    )
                    .child(div().h(px(2.0)).w_full().flex_shrink_0().bg(theme::border()))
                    // Recent files
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme::secondary())
                                    .child("RECENT"),
                            )
                            .child(if recent_files.is_empty() {
                                div()
                                    .text_size(px(11.0))
                                    .text_color(theme::muted_fg_dim())
                                    .child("Nothing opened yet")
                                    .into_any_element()
                            } else {
                                render_recent_list(&recent_files, &self.model).into_any_element()
                            }),
                    ),
            )
    }
}

impl LibraryPanel {
    fn render_custom_list(
        &self,
        custom: &[crate::storage::PresetInfo],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut list = div().flex().flex_col().gap(px(6.0));
        for (idx, preset) in custom.iter().enumerate() {
            let name_apply = preset.name.clone();
            let name_rename = preset.name.clone();
            let name_delete = preset.name.clone();
            let model_apply = self.model.clone();
            let model_delete = self.model.clone();

            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .p(px(2.0))
                    .bg(theme::surface())
                    .border_2()
                    .border_color(theme::border())
                    .shadow(theme::pixel_shadow_sm())
                    .child(
                        div()
                            .id(SharedString::from(format!("custom-preset-{idx}")))
                            .flex_1()
                            .min_w_0()
                            .h(px(26.0))
                            .px(px(6.0))
                            .flex()
                            .items_center()
                            .text_size(px(11.0))
                            .text_color(theme::fg())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::accent()))
                            .on_click(move |_ev, _window, cx| {
                                model_apply.update(cx, |m, cx| m.apply_preset(&name_apply, cx));
                            })
                            .child(div().truncate().child(preset.name.clone())),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("rename-preset-{idx}")))
                            .px(px(6.0))
                            .h(px(24.0))
                            .border_2()
                            .border_color(theme::border())
                            .flex()
                            .items_center()
                            .text_size(px(10.0))
                            .text_color(theme::secondary())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::accent()).border_color(theme::primary()))
                            .on_click(cx.listener(move |this, _ev, window, cx| {
                                (this.on_rename)(name_rename.clone(), window, cx);
                            }))
                            .child("REN"),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("delete-preset-{idx}")))
                            .px(px(6.0))
                            .h(px(24.0))
                            .border_2()
                            .border_color(theme::border())
                            .flex()
                            .items_center()
                            .text_size(px(10.0))
                            .text_color(theme::destructive())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::accent()).border_color(theme::destructive()))
                            .on_click(move |_ev, _window, cx| {
                                model_delete.update(cx, |m, cx| m.delete_preset(&name_delete, cx));
                            })
                            .child("DEL"),
                    ),
            );
        }
        list
    }
}

fn render_builtin_grid(
    builtins: &[crate::storage::PresetInfo],
    thumbnails: &std::collections::HashMap<String, Arc<RenderImage>>,
    model: &Entity<StudioModel>,
) -> impl IntoElement {
    let mut grid = div().flex().flex_col().gap(px(10.0));
    for chunk in builtins.chunks(2) {
        let mut row = div().flex().gap(px(10.0));
        for preset in chunk {
            let name = preset.name.clone();
            let thumb = thumbnails.get(&name).cloned();
            let model_clone = model.clone();
            let label = preset_label(&name);

            row = row.child(
                div()
                    .id(SharedString::from(format!("builtin-{name}")))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .border_2()
                    .border_color(theme::border())
                    .bg(theme::surface())
                    .shadow(theme::pixel_shadow())
                    .cursor_pointer()
                    .hover(|s| s.border_color(theme::primary()))
                    .on_click(move |_ev, _window, cx| {
                        model_clone.update(cx, |m, cx| m.apply_preset(&name, cx));
                    })
                    .child(
                        div()
                            .w_full()
                            .h(px(86.0))
                            .bg(theme::card_muted())
                            .border_b_2()
                            .border_color(theme::border())
                            .when_some(thumb, |el, im| {
                                el.child(img(im).size_full().object_fit(gpui::ObjectFit::Cover))
                            }),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(6.0))
                            .text_size(px(11.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme::fg())
                            .truncate()
                            .child(label),
                    ),
            );
        }
        if chunk.len() == 1 {
            row = row.child(div().flex_1());
        }
        grid = grid.child(row);
    }
    grid
}

fn render_recent_list(recent_files: &[String], model: &Entity<StudioModel>) -> impl IntoElement {
    let mut list = div().flex().flex_col().gap(px(4.0));
    for (idx, path_str) in recent_files.iter().enumerate() {
        let path = PathBuf::from(path_str);
        let label = Path::new(path_str)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path_str.clone());
        let model_clone = model.clone();

        list = list.child(
            div()
                .id(SharedString::from(format!("recent-{idx}")))
                .h(px(28.0))
                .px(px(8.0))
                .bg(theme::surface())
                .border_1()
                .border_color(theme::border())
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
                .on_click(move |_ev, _window, cx| {
                    model_clone.update(cx, |m, cx| m.open_path(path.clone(), false, cx));
                })
                .child(div().truncate().child(label)),
        );
    }
    list
}

fn preset_label(name: &str) -> String {
    name.split(['_', '-'])
        .filter(|s| !s.is_empty())
        .enumerate()
        .map(|(i, word)| {
            if i == 0 {
                let mut chars = word.chars();
                match chars.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
