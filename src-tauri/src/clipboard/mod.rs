pub(crate) mod access;
pub(crate) mod append;
pub(crate) mod capture;
pub(crate) mod marker;
mod native_image;
mod paste;
pub(crate) mod png;
pub(crate) mod reader;
mod watcher;
pub(crate) mod writer;

pub(crate) use paste::paste_to_previous_app;
pub(crate) use watcher::spawn_clipboard_watcher;

use crate::{
    models::{CapturedClipboardItem, ClipboardCaptured},
    AppState, Store,
};
use append::AppendCopyState;
use serde::Serialize;
use std::sync::Mutex;
use tauri::Emitter;

pub(crate) struct ClipboardState {
    is_listening: Mutex<bool>,
    append_copy: Mutex<AppendCopyState>,
    marker: marker::ClipboardMarker,
}

impl Default for ClipboardState {
    fn default() -> Self {
        Self {
            is_listening: Mutex::new(true),
            append_copy: Mutex::default(),
            marker: marker::ClipboardMarker::default(),
        }
    }
}

impl ClipboardState {
    pub(crate) fn is_listening(&self) -> Result<bool, String> {
        self.is_listening
            .lock()
            .map(|value| *value)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn append_copy_enabled(&self) -> Result<bool, String> {
        self.append_copy
            .lock()
            .map(|value| value.is_enabled)
            .map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ListeningChanged {
    is_listening: bool,
}

pub(crate) fn update_listening(
    app: &tauri::AppHandle,
    state: &AppState,
    change: impl FnOnce(bool) -> bool,
) -> Result<bool, String> {
    let is_listening = {
        let mut value = state
            .clipboard
            .is_listening
            .lock()
            .map_err(|e| e.to_string())?;
        *value = change(*value);
        *value
    };
    let _ = app.emit(
        "ipaste://listening-changed",
        ListeningChanged { is_listening },
    );
    state.tray.update_listening(&state.language(), is_listening);
    Ok(is_listening)
}

pub(crate) fn record_capture(
    app: &tauri::AppHandle,
    store: &Store,
    item: CapturedClipboardItem,
) -> Result<(), String> {
    let captured = store.insert_captured_item(item)?;
    emit_captured(app, captured);
    Ok(())
}

fn emit_captured(app: &tauri::AppHandle, captured: ClipboardCaptured) {
    let _ = app.emit("ipaste://clipboard-captured", captured);
}
