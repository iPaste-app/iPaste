//! The scrolling toolbar deliberately leaves keyboard focus on the target
//! window. Borrow Esc only for that live session, never while recording or
//! while a native save dialog owns the keyboard.
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const KEY: &str = "Escape";

pub(super) struct Escape(AppHandle);

impl Escape {
    pub(super) fn listen(window: &WebviewWindow) -> Option<Self> {
        let shortcuts = window.app_handle().global_shortcut();
        if shortcuts.is_registered(KEY) {
            return None;
        }
        let label = window.label().to_owned();
        // A conflicting binding must not prevent scrolling or be unregistered
        // by our guard. Windows uses MOD_NOREPEAT for these registrations.
        shortcuts
            .on_shortcut(KEY, move |app, _, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = app.emit_to(label.as_str(), "capture-scroll-escape", ());
                }
            })
            .ok()?;
        Some(Self(window.app_handle().clone()))
    }
}

impl Drop for Escape {
    fn drop(&mut self) {
        let _ = self.0.global_shortcut().unregister(KEY);
    }
}
