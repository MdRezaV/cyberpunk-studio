//! Schema-driven parameter controls for every `ParamKind`.

use crate::state::StudioModel;
use crate::theme;
use crate::ui::text_input::{TextInput, TextInputEvent};
use cyberpunk_engine::params::{parse_hex, ParamKind, ParamSpec, Value};
use gpui::{
    canvas, div, prelude::*, px, rgb, Bounds, Context, Entity, Focusable, MouseButton,
    MouseMoveEvent, Pixels, Render, SharedString, Subscription, Window,
};
use std::cell::Cell;
use std::rc::Rc;

fn choice_label(choice: &str) -> &str {
    match choice {
        "none" => "None",
        "floydsteinberg" => "Floyd-Steinberg",
        "ordered" => "Ordered",
        "smart_most_used" => "Smart, most used",
        "most_used" => "Most used",
        "auto" => "Auto",
        "median" => "Median",
        "octree" => "Octree",
        "vertical" => "Vertical",
        "horizontal" => "Horizontal",
        "bright" => "Bright",
        "dark" => "Dark",
        "all" => "All",
        "voronoi" => "Voronoi Polygons",
        "blocks" => "Adaptive Blocks",
        "triangles" => "Adaptive Triangles",
        "hexagons" => "Adaptive Hexagons",
        "diamond" => "Diamond Facets",
        "crystals" => "Crystal Shards",
        "circles" => "Adaptive Bubbles",
        "free" => "Free Scatter",
        "carriage" => "Typewriter Carriage",
        "contour" => "Edge & Flow",
        "typewriter" => "Classic Typewriter",
        "mono" => "Clean Mono",
        "pixel" => "Geist Pixel",
        "smart" => "Smart Shape",
        "density" => "Tone Match",
        "phrase" => "Type Phrase",
        "classic" => "Classic Ink",
        "photo_paper" => "Photo Color (Paper)",
        "photo_dark" => "Photo Color (Dark)",
        "inverted" => "Inverted Ink",
        "nord" => "Nord",
        "dracula" => "Dracula",
        "mocha" => "Dark Mocha",
        "cyberpunk" => "Cyberpunk Neon",
        "tokyo_night" => "Tokyo Night",
        "catppuccin" => "Catppuccin Mocha",
        "gruvbox" => "Gruvbox",
        "solarized" => "Solarized",
        "synthwave" => "Synthwave",
        "gameboy" => "Game Boy DMG",
        "cga" => "Retro CGA",
        "custom" => "Custom Colors",
        "perceptual" => "Perceptual (Lab)",
        "luma_priority" => "Luma Priority",
        "hue_priority" => "Hue / Accent Priority",
        "rgb" => "Euclidean RGB",
        other => other,
    }
}

pub enum ParamWidget {
    Slider(Entity<SliderControl>),
    Text(Entity<TextInput>, Subscription),
    Enum(Entity<EnumControl>),
    Bool,
}

pub struct ParamRow {
    pub spec: ParamSpec,
    pub widget: ParamWidget,
}

impl ParamRow {
    pub fn new(spec: ParamSpec, model: Entity<StudioModel>, cx: &mut gpui::App) -> Self {
        let initial = model
            .read(cx)
            .state
            .values
            .get(&spec.key)
            .cloned()
            .unwrap_or_else(|| spec.default.clone());

        let widget = match spec.kind {
            ParamKind::Int | ParamKind::Float => {
                let spec_clone = spec.clone();
                let model_clone = model.clone();
                let slider = cx.new(|_cx| SliderControl::new(spec_clone, model_clone));
                ParamWidget::Slider(slider)
            }
            ParamKind::Bool => ParamWidget::Bool,
            ParamKind::Enum => {
                let spec_clone = spec.clone();
                let model_clone = model.clone();
                let ctrl = cx.new(|_cx| EnumControl::new(spec_clone, model_clone));
                ParamWidget::Enum(ctrl)
            }
            ParamKind::Hex | ParamKind::Colors | ParamKind::Text => {
                let placeholder = if spec.placeholder.is_empty() {
                    match spec.kind {
                        ParamKind::Hex => "#ff00ff".to_string(),
                        ParamKind::Colors => "ff00ff,00ff00".to_string(),
                        _ => String::new(),
                    }
                } else {
                    spec.placeholder.clone()
                };
                let input = cx.new(|cx| {
                    let mut ti = TextInput::new(placeholder, cx).with_monospace(true);
                    if let Some(s) = initial.as_text() {
                        ti.set_text(s.to_string(), cx);
                    }
                    ti
                });
                let key = spec.key.clone();
                let kind = spec.kind;
                let model_clone = model.clone();
                let sub = input.update(cx, |_, cx| {
                    cx.subscribe_self(move |_this, event: &TextInputEvent, cx| {
                        if let TextInputEvent::Changed(text) = event {
                            let trimmed = text.trim();
                            match kind {
                                ParamKind::Hex => {
                                    if trimmed.is_empty() {
                                        model_clone
                                            .update(cx, |m, cx| m.set_value(&key, Value::None, cx));
                                    } else if parse_hex(trimmed).is_some() {
                                        let normalized = if trimmed.starts_with('#') {
                                            trimmed.to_string()
                                        } else {
                                            format!("#{trimmed}")
                                        };
                                        model_clone.update(cx, |m, cx| {
                                            m.set_value(&key, Value::Text(normalized), cx)
                                        });
                                    }
                                }
                                ParamKind::Colors => {
                                    let val = if trimmed.is_empty() {
                                        Value::None
                                    } else {
                                        Value::Text(trimmed.to_string())
                                    };
                                    model_clone.update(cx, |m, cx| m.set_value(&key, val, cx));
                                }
                                ParamKind::Text => {
                                    model_clone.update(cx, |m, cx| {
                                        m.set_value(&key, Value::Text(text.clone()), cx)
                                    });
                                }
                                _ => {}
                            }
                        }
                    })
                });
                ParamWidget::Text(input, sub)
            }
        };

        Self { spec, widget }
    }

    pub fn sync_from_model(&self, cx: &mut gpui::App) {
        if let ParamWidget::Text(input, _) = &self.widget {
            let val = self
                .model_value(cx)
                .and_then(|v| v.as_text().map(|s| s.to_string()))
                .unwrap_or_default();
            // Only sync if not focused? Actually TextInput::set_text is no-op if equal,
            // so if user is typing a partial hex it won't overwrite unless model changed externally.
            input.update(cx, |ti, cx| {
                if ti.text() != val {
                    ti.set_text(val, cx);
                }
            });
        }
    }

    fn model_value(&self, _cx: &gpui::App) -> Option<Value> {
        None
    }

    pub fn render(
        &self,
        model: &Entity<StudioModel>,
        window: &Window,
        cx: &mut gpui::App,
    ) -> impl IntoElement {
        let value = model
            .read(cx)
            .state
            .values
            .get(&self.spec.key)
            .cloned()
            .unwrap_or_else(|| self.spec.default.clone());
        let is_modified = value != self.spec.default;
        let key_reset = self.spec.key.clone();
        let default_reset = self.spec.default.clone();
        let model_reset = model.clone();

        if let ParamWidget::Text(input, _) = &self.widget {
            if !input.read(cx).focus_handle(cx).is_focused(window) {
                let model_text = value.as_text().unwrap_or("").to_string();
                input.update(cx, |ti, cx| {
                    if ti.text() != model_text {
                        ti.set_text(model_text, cx);
                    }
                });
            }
        }

        let body: gpui::AnyElement = match &self.widget {
            ParamWidget::Slider(slider) => slider.clone().into_any_element(),
            ParamWidget::Enum(ctrl) => ctrl.clone().into_any_element(),
            ParamWidget::Bool => {
                let checked = value.as_bool().unwrap_or(false);
                let key = self.spec.key.clone();
                let model_toggle = model.clone();
                render_switch(
                    SharedString::from(format!("bool-{}", self.spec.key)),
                    checked,
                    move |_window, cx| {
                        model_toggle.update(cx, |m, cx| {
                            m.set_value(&key, Value::Bool(!checked), cx);
                        });
                    },
                )
                .into_any_element()
            }
            ParamWidget::Text(input, _) => {
                if self.spec.kind == ParamKind::Text {
                    input.clone().into_any_element()
                } else if self.spec.kind == ParamKind::Hex {
                    let hex_color = value
                        .as_text()
                        .and_then(parse_hex)
                        .map(|[r, g, b]| {
                            rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
                        })
                        .unwrap_or_else(theme::card_muted);
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(28.0))
                                .h(px(28.0))
                                .flex_shrink_0()
                                .bg(hex_color)
                                .border_1()
                                .border_color(theme::border()),
                        )
                        .child(div().flex_1().min_w_0().child(input.clone()))
                        .into_any_element()
                } else {
                    let text = value.as_text().unwrap_or("");
                    let swatches: Vec<_> = text
                        .split(',')
                        .filter_map(|part| parse_hex(part.trim()))
                        .collect();
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(input.clone())
                        .when(!swatches.is_empty(), |el| {
                            el.child(div().flex().flex_wrap().gap(px(4.0)).children(
                                swatches.into_iter().map(|[r, g, b]| {
                                    div()
                                        .w(px(14.0))
                                        .h(px(14.0))
                                        .bg(rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32)))
                                        .border_1()
                                        .border_color(theme::border())
                                }),
                            ))
                        })
                        .into_any_element()
                }
            }
        };

        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .py(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(4.0))
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .text_color(theme::muted_fg())
                                    .truncate()
                                    .child(self.spec.label.clone()),
                            )
                            .when(!self.spec.unit.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(theme::muted_fg_dim())
                                        .child(self.spec.unit.clone()),
                                )
                            }),
                    )
                    .when(is_modified, |el| {
                        el.child(
                            div()
                                .id(SharedString::from(format!("reset-{}", self.spec.key)))
                                .px(px(5.0))
                                .py(px(1.0))
                                .border_1()
                                .border_color(theme::border())
                                .text_size(px(12.0))
                                .text_color(theme::muted_fg())
                                .cursor_pointer()
                                .hover(|s| s.bg(theme::accent()).border_color(theme::primary()).text_color(theme::fg()))
                                .on_click(move |_ev, _window, cx| {
                                    model_reset.update(cx, |m, cx| {
                                        m.set_value(&key_reset, default_reset.clone(), cx);
                                    });
                                })
                                .child("Reset"),
                        )
                    }),
            )
            .child(body)
    }
}

pub fn render_switch(
    id: SharedString,
    checked: bool,
    on_toggle: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(34.0))
        .h(px(18.0))
        .flex_shrink_0()
        .p(px(2.0))
        .flex()
        .items_center()
        .justify_start()
        .bg(if checked {
            theme::primary()
        } else {
            theme::bg()
        })
        .border_1()
        .border_color(if checked {
            theme::primary()
        } else {
            theme::border()
        })
        .cursor_pointer()
        .on_click(move |_ev, window, cx| on_toggle(window, cx))
        .child(
            div()
                .w(px(10.0))
                .h(px(10.0))
                .ml(if checked { px(17.0) } else { px(0.0) })
                .bg(if checked {
                    theme::primary_fg()
                } else {
                    theme::fg()
                }),
        )
}

pub struct SliderControl {
    spec: ParamSpec,
    model: Entity<StudioModel>,
    dragging: bool,
    track_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl SliderControl {
    pub fn new(spec: ParamSpec, model: Entity<StudioModel>) -> Self {
        Self {
            spec,
            model,
            dragging: false,
            track_bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }

    fn set_from_x(&self, x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.track_bounds.get();
        let w = f32::from(bounds.size.width) as f64;
        if w <= 0.0 {
            return;
        }
        let min = self.spec.minimum.unwrap_or(0.0);
        let max = self.spec.maximum.unwrap_or(100.0);
        let step = self.spec.step.unwrap_or(1.0);
        let ratio = ((f32::from(x - bounds.origin.x) as f64) / w).clamp(0.0, 1.0);
        let raw = min + ratio * (max - min);
        let snapped = if step > 0.0 {
            min + ((raw - min) / step).round() * step
        } else {
            raw
        };
        let clamped = snapped.clamp(min, max);
        let val = match self.spec.kind {
            ParamKind::Int => Value::Int(clamped.round() as i64),
            _ => {
                // Round to avoid floating point noise
                let rounded = (clamped * 10000.0).round() / 10000.0;
                Value::Float(rounded)
            }
        };
        let key = self.spec.key.clone();
        self.model.update(cx, |m, cx| m.set_value(&key, val, cx));
    }

    fn nudge(&self, dir: f64, cx: &mut Context<Self>) {
        let min = self.spec.minimum.unwrap_or(0.0);
        let max = self.spec.maximum.unwrap_or(100.0);
        let step = self.spec.step.unwrap_or(1.0);
        let cur = self
            .model
            .read(cx)
            .state
            .values
            .get(&self.spec.key)
            .and_then(|v| v.as_f64())
            .unwrap_or(min);
        let next = (cur + dir * step).clamp(min, max);
        let val = match self.spec.kind {
            ParamKind::Int => Value::Int(next.round() as i64),
            _ => Value::Float((next * 10000.0).round() / 10000.0),
        };
        let key = self.spec.key.clone();
        self.model.update(cx, |m, cx| m.set_value(&key, val, cx));
    }
}

impl Render for SliderControl {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min = self.spec.minimum.unwrap_or(0.0);
        let max = self.spec.maximum.unwrap_or(100.0);
        let current = self
            .model
            .read(cx)
            .state
            .values
            .get(&self.spec.key)
            .and_then(|v| v.as_f64())
            .unwrap_or(min);
        let ratio = if max > min {
            ((current - min) / (max - min)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };

        let formatted = match self.spec.kind {
            ParamKind::Int => format!("{}", current.round() as i64),
            _ => {
                if self.spec.step.unwrap_or(0.1) < 0.05 {
                    format!("{current:.2}")
                } else {
                    format!("{current:.1}")
                }
            }
        };

        let track_bounds = self.track_bounds.clone();

        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            // Slider track
            .child(
                div()
                    .id(SharedString::from(format!("slider-{}", self.spec.key)))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(20.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &gpui::MouseDownEvent, _window, cx| {
                            this.dragging = true;
                            this.set_from_x(ev.position.x, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                        if this.dragging {
                            this.set_from_x(ev.position.x, cx);
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, _cx| {
                            this.dragging = false;
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _ev, _window, _cx| {
                            this.dragging = false;
                        }),
                    )
                    .child(
                        canvas(
                            move |bounds, _window, _cx| {
                                track_bounds.set(bounds);
                            },
                            |_bounds, _, _window, _cx| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(8.0))
                            .bg(theme::input_bg())
                            .border_1()
                            .border_color(theme::border())
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(ratio))
                                    .bg(theme::primary()),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(-5.0))
                                    .left(gpui::relative(ratio))
                                    .ml(px(-4.0))
                                    .w(px(9.0))
                                    .h(px(16.0))
                                    .bg(theme::fg())
                                    .border_1()
                                    .border_color(theme::shadow()),
                            ),
                    ),
            )
            // Compact +/- + numeric readout
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        div()
                            .id(SharedString::from(format!("dec-{}", self.spec.key)))
                            .w(px(24.0))
                            .h(px(26.0))
                            .bg(theme::bg())
                            .border_1()
                            .border_color(theme::border())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .text_color(theme::muted_fg())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::accent()).border_color(theme::primary()).text_color(theme::fg()))
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.nudge(-1.0, cx);
                            }))
                            .child("-"),
                    )
                    .child(
                        div()
                            .w(px(52.0))
                            .h(px(26.0))
                            .bg(theme::input_bg())
                            .border_1()
                            .border_color(theme::border())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .text_color(theme::secondary())
                            .whitespace_nowrap()
                            .child(formatted),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("inc-{}", self.spec.key)))
                            .w(px(24.0))
                            .h(px(26.0))
                            .bg(theme::bg())
                            .border_1()
                            .border_color(theme::border())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.0))
                            .text_color(theme::muted_fg())
                            .cursor_pointer()
                            .hover(|s| s.bg(theme::accent()).border_color(theme::primary()).text_color(theme::fg()))
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.nudge(1.0, cx);
                            }))
                            .child("+"),
                    ),
            )
    }
}

pub struct EnumControl {
    spec: ParamSpec,
    model: Entity<StudioModel>,
    open: bool,
}

impl EnumControl {
    pub fn new(spec: ParamSpec, model: Entity<StudioModel>) -> Self {
        Self {
            spec,
            model,
            open: false,
        }
    }
}

impl Render for EnumControl {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self
            .model
            .read(cx)
            .state
            .values
            .get(&self.spec.key)
            .and_then(|v| v.as_text())
            .unwrap_or_else(|| self.spec.choices.first().map(|s| s.as_str()).unwrap_or(""))
            .to_string();

        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .id(SharedString::from(format!("enum-trigger-{}", self.spec.key)))
                    .h(px(28.0))
                    .px(px(8.0))
                    .bg(theme::input_bg())
                    .border_1()
                    .border_color(if self.open {
                        theme::primary()
                    } else {
                        theme::border()
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(13.0))
                    .text_color(theme::fg())
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.open = !this.open;
                        cx.notify();
                    }))
                    .child(choice_label(&current).to_string())
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(theme::secondary())
                            .child(super::controls::icon(if self.open {super::controls::Icon::Up} else {super::controls::Icon::Down},theme::muted_fg())),
                    ),
            )
            .when(self.open, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .p(px(3.0))
                        .bg(theme::popover())
                        .border_1()
                        .border_color(theme::border())
                        .shadow(theme::pixel_shadow())
                        .children(self.spec.choices.iter().enumerate().map(|(i, choice)| {
                            let choice_val = choice.clone();
                            let active = choice == &current;
                            let key = self.spec.key.clone();
                            div()
                                .id(SharedString::from(format!(
                                    "enum-opt-{}-{i}",
                                    self.spec.key
                                )))
                                .px(px(8.0))
                                .py(px(5.0))
                                .text_size(px(13.0))
                                .bg(if active {
                                    theme::primary()
                                } else {
                                    gpui::rgba(0x00000000)
                                })
                                .text_color(if active {
                                    theme::primary_fg()
                                } else {
                                    theme::fg()
                                })
                                .cursor_pointer()
                                .hover(|s| {
                                    if active {
                                        s.bg(theme::primary_hover())
                                    } else {
                                        s.bg(theme::accent())
                                    }
                                })
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.model.update(cx, |m, cx| {
                                        m.set_value(&key, Value::Text(choice_val.clone()), cx);
                                    });
                                    this.open = false;
                                    cx.notify();
                                }))
                                .child(choice_label(choice).to_string())
                        })),
                )
            })
    }
}
