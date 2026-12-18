//! Keyboard actions and default keybindings for Cyberpunk Studio.

use gpui::{actions, App, KeyBinding};

actions!(
    cyberpunk_studio,
    [
        OpenImage,
        ExportImage,
        SavePreset,
        Undo,
        Redo,
        ResetAll,
        ClearAll,
        ToggleWipe,
        ViewOriginal,
        ViewProcessed,
        ViewWipe,
        ViewSplit,
        ToggleFocus,
        ZoomFit,
        ZoomActual,
        ZoomIn,
        ZoomOut,
        CloseDialog,
        PasteImage,
        CopyImage,
        ToggleEyedropper,
        ToggleHistogram,
        RandomizeEffects,
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", OpenImage, Some("Studio")),
        KeyBinding::new("ctrl-e", ExportImage, Some("Studio")),
        KeyBinding::new("ctrl-s", SavePreset, Some("Studio")),
        KeyBinding::new("ctrl-v", PasteImage, Some("Studio")),
        KeyBinding::new("ctrl-shift-c", CopyImage, Some("Studio")),
        KeyBinding::new("ctrl-z", Undo, Some("Studio")),
        KeyBinding::new("ctrl-y", Redo, Some("Studio")),
        KeyBinding::new("ctrl-shift-z", Redo, Some("Studio")),
        KeyBinding::new("ctrl-shift-r", ResetAll, Some("Studio")),
        KeyBinding::new("ctrl-0", ZoomFit, Some("Studio")),
        KeyBinding::new("ctrl-1", ZoomActual, Some("Studio")),
        KeyBinding::new("ctrl-=", ZoomIn, Some("Studio")),
        KeyBinding::new("ctrl-+", ZoomIn, Some("Studio")),
        KeyBinding::new("ctrl--", ZoomOut, Some("Studio")),
        KeyBinding::new("f11", ToggleFocus, Some("Studio")),
        KeyBinding::new("c", ToggleWipe, Some("Studio")),
        KeyBinding::new("o", ViewOriginal, Some("Studio")),
        KeyBinding::new("p", ViewProcessed, Some("Studio")),
        KeyBinding::new("w", ViewWipe, Some("Studio")),
        KeyBinding::new("s", ViewSplit, Some("Studio")),
        KeyBinding::new("i", ToggleEyedropper, Some("Studio")),
        KeyBinding::new("h", ToggleHistogram, Some("Studio")),
        KeyBinding::new("r", RandomizeEffects, Some("Studio")),
        KeyBinding::new("escape", CloseDialog, Some("Studio")),
    ]);
}
