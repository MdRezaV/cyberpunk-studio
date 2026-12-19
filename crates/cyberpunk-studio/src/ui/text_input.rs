//! Lightweight single-line text input element for GPUI.

use crate::theme;
use gpui::{
    div, prelude::*, px, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    KeyDownEvent, MouseButton, Render, Window,
};

#[derive(Clone, Debug)]
pub enum TextInputEvent {
    Changed(String),
    Submitted(String),
}

pub struct TextInput {
    focus_handle: FocusHandle,
    value: String,
    cursor: usize,
    placeholder: String,
    max_len: Option<usize>,
    monospace: bool,
    select_all: bool,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(placeholder: impl Into<String>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            value: String::new(),
            cursor: 0,
            placeholder: placeholder.into(),
            max_len: None,
            monospace: false,
            select_all: false,
        }
    }

    pub fn with_max_len(mut self, max_len: usize) -> Self {
        self.max_len = Some(max_len);
        self
    }

    pub fn with_monospace(mut self, monospace: bool) -> Self {
        self.monospace = monospace;
        self
    }

    pub fn text(&self) -> &str {
        &self.value
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let next = text.into();
        if self.value == next {
            return;
        }
        self.select_all=false;
        self.value = next;
        self.cursor = self.value.len();
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    fn clamp_cursor(&mut self) {
        self.cursor = self.cursor.min(self.value.len());
        while self.cursor > 0 && !self.value.is_char_boundary(self.cursor) {
            self.cursor -= 1;
        }
    }

    fn insert_str(&mut self, s: &str, cx: &mut Context<Self>) {
        if s.is_empty() {
            return;
        }
        if self.select_all {self.value.clear();self.cursor=0;self.select_all=false;}
        if let Some(max) = self.max_len {
            let current_chars = self.value.chars().count();
            if current_chars >= max {
                return;
            }
            let allowed: String = s.chars().take(max - current_chars).collect();
            self.value.insert_str(self.cursor, &allowed);
            self.cursor += allowed.len();
        } else {
            self.value.insert_str(self.cursor, s);
            self.cursor += s.len();
        }
        cx.emit(TextInputEvent::Changed(self.value.clone()));
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let cmd = ks.modifiers.control || ks.modifiers.platform;

        if cmd {
            match ks.key.as_str() {
                "v" => {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(text) = item.text() {
                            let clean = text.replace(['\r', '\n'], " ");
                            self.insert_str(&clean, cx);
                        }
                    }
                    return;
                }
                "a"=>{self.select_all=true;cx.notify();return;}
                "c" if self.select_all=>{cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.value.clone()));return;}
                "u" => {
                    self.select_all=false;
                    self.value.clear();
                    self.cursor = 0;
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                    return;
                }
                _ => return,
            }
        }

        if self.select_all && matches!(ks.key.as_str(),"delete"|"backspace") {
            self.value.clear();self.cursor=0;self.select_all=false;
            cx.emit(TextInputEvent::Changed(String::new()));cx.notify();return;
        }
        if matches!(ks.key.as_str(),"left"|"right"|"home"|"end"|"enter"){self.select_all=false;}
        match ks.key.as_str() {
            "backspace" => {
                if self.cursor > 0 {
                    let prev = self.value[..self.cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    self.value.replace_range(prev..self.cursor, "");
                    self.cursor = prev;
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
            }
            "delete" => {
                if self.cursor < self.value.len() {
                    let next = self.value[self.cursor..]
                        .char_indices()
                        .nth(1)
                        .map(|(i, _)| self.cursor + i)
                        .unwrap_or(self.value.len());
                    self.value.replace_range(self.cursor..next, "");
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
            }
            "left" => {
                if self.cursor > 0 {
                    self.cursor = self.value[..self.cursor]
                        .char_indices()
                        .next_back()
                        .map(|(i, _)| i)
                        .unwrap_or(0);
                    cx.notify();
                }
            }
            "right" => {
                if self.cursor < self.value.len() {
                    self.cursor = self.value[self.cursor..]
                        .char_indices()
                        .nth(1)
                        .map(|(i, _)| self.cursor + i)
                        .unwrap_or(self.value.len());
                    cx.notify();
                }
            }
            "home" => {
                self.cursor = 0;
                cx.notify();
            }
            "end" => {
                self.cursor = self.value.len();
                cx.notify();
            }
            "enter" => {
                cx.emit(TextInputEvent::Submitted(self.value.clone()));
            }
            _ => {
                if let Some(ch) = &ks.key_char {
                    if !ch.chars().any(|c| c.is_control()) {
                        self.insert_str(ch, cx);
                    }
                } else if ks.key.chars().count() == 1 && !ks.modifiers.alt {
                    let ch = &ks.key;
                    if !ch.chars().any(|c| c.is_control()) {
                        self.insert_str(ch, cx);
                    }
                }
            }
        }
        self.clamp_cursor();
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        if !focused {self.select_all=false;}
        let is_empty = self.value.is_empty();
        let before = self.value[..self.cursor].to_string();
        let after = self.value[self.cursor..].to_string();

        let container = div()
            .id("text-input").key_context("TextInput")
            .track_focus(&self.focus_handle)
            .font_family(theme::FONT_FAMILY)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    this.select_all=event.click_count>1;
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                    cx.stop_propagation();
                }),
            )
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .items_center()
            .w_full()
            .h(px(30.0))
            .px(px(8.0))
            .bg(theme::input_bg())
            .border_1()
            .border_color(if focused {
                theme::primary()
            } else {
                theme::border()
            })
            .text_size(px(14.0))
            .whitespace_nowrap()
            .overflow_hidden()
            .cursor_text();

        if focused && self.select_all && !is_empty {
            container.child(div().bg(theme::selected()).text_color(theme::fg()).child(self.value.clone()))
        } else if is_empty && !focused {
            container.text_color(theme::muted_fg_dim()).child(self.placeholder.clone())
        } else if is_empty && focused {
            container
                .child(div().w(px(2.0)).h(px(14.0)).bg(theme::primary()))
                .child(
                    div()
                        .ml(px(2.0))
                        .text_color(theme::muted_fg_dim())
                        .child(self.placeholder.clone()),
                )
        } else {
            container
                .text_color(theme::fg())
                .child(before)
                .when(focused, |el| {
                    el.child(div().w(px(2.0)).h(px(14.0)).bg(theme::primary()))
                })
                .child(after)
        }
    }
}
