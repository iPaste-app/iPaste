use super::{marker::ClipboardMarker, writer::write_clipboard_text, ClipboardState};
use crate::{
    app_locale::localized_text,
    models::{CapturedClipboardItem, ClipboardCaptured},
    support::{hash_text, new_id},
    AppState, Store,
};
use serde::Serialize;
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{menu::MenuItem, Emitter};

#[derive(Debug, Default)]
pub(crate) struct AppendCopyState {
    pub(crate) is_enabled: bool,
    pub(crate) clip_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppendCopyChanged {
    is_enabled: bool,
}

pub(crate) fn set_enabled(
    app: &tauri::AppHandle,
    state: &AppState,
    enabled: bool,
) -> Result<bool, String> {
    let (is_enabled, timer_session_id) = {
        let mut append_copy = state
            .clipboard
            .append_copy
            .lock()
            .map_err(|error| error.to_string())?;
        let mut timer_session_id = None;

        if append_copy.is_enabled != enabled {
            append_copy.is_enabled = enabled;
            append_copy.clip_id = None;
            append_copy.text.clear();
            append_copy.session_id = enabled.then(new_id);
            timer_session_id = append_copy.session_id.clone();
        }

        (append_copy.is_enabled, timer_session_id)
    };

    state.tray.update_append_copy(&state.language(), is_enabled);
    let _ = app.emit(
        "ipaste://append-copy-changed",
        AppendCopyChanged { is_enabled },
    );
    if let Some(session_id) = timer_session_id {
        let settings = state.store.settings()?;
        let timeout = Duration::from_secs(settings.append_copy_timeout_minutes.max(1) as u64 * 60);
        spawn_append_copy_timeout(
            app.clone(),
            state.clipboard.clone(),
            state.tray.append_copy.clone(),
            session_id,
            timeout,
            settings.language,
        );
    }
    Ok(is_enabled)
}

fn spawn_append_copy_timeout(
    app: tauri::AppHandle,
    clipboard: Arc<ClipboardState>,
    append_copy_menu_item: MenuItem<tauri::Wry>,
    session_id: String,
    timeout: Duration,
    language: String,
) {
    thread::spawn(move || {
        thread::sleep(timeout);
        let should_emit = clipboard
            .append_copy
            .lock()
            .map(|mut append_copy| {
                if !append_copy.is_enabled
                    || append_copy.session_id.as_deref() != Some(session_id.as_str())
                {
                    return false;
                }

                append_copy.is_enabled = false;
                append_copy.clip_id = None;
                append_copy.session_id = None;
                append_copy.text.clear();
                true
            })
            .unwrap_or(false);

        if !should_emit {
            return;
        }

        let _ = append_copy_menu_item.set_text(localized_text(&language, "enable_append_copy"));
        let _ = app.emit(
            "ipaste://append-copy-changed",
            AppendCopyChanged { is_enabled: false },
        );
    });
}

pub(crate) fn capture_append_copy_item(
    store: &Store,
    append_copy_state: &Mutex<AppendCopyState>,
    marker: &ClipboardMarker,
    item: &CapturedClipboardItem,
    rules: &super::privacy::PrivacyRules,
) -> Result<Option<ClipboardCaptured>, String> {
    if matches!(item.clip_type.as_str(), "image" | "file") || item.text.trim().is_empty() {
        return Ok(None);
    }

    let (clip_id, session_id, next_text) = {
        let append_copy = append_copy_state
            .lock()
            .map_err(|error| error.to_string())?;

        if !append_copy.is_enabled {
            return Ok(None);
        }

        let Some(session_id) = append_copy.session_id.clone() else {
            return Ok(None);
        };

        let next_text = append_copy_text(&append_copy.text, &item.text);
        // A newly enabled rule may protect an earlier part of this session.
        // Never republish it; only record the already checked new item separately.
        if !append_copy.text.is_empty() && rules.ignores_text(&next_text) {
            return Ok(None);
        }
        (append_copy.clip_id.clone(), session_id, next_text)
    };

    let captured = store.upsert_append_copy_item(clip_id, &session_id, next_text)?;
    write_clipboard_text(&captured.clip.text)?;
    marker.remember_current(Some(hash_text(&captured.clip.text)));

    if let Ok(mut append_copy) = append_copy_state.lock() {
        if append_copy.is_enabled && append_copy.session_id.as_deref() == Some(session_id.as_str())
        {
            append_copy.clip_id = Some(captured.clip.id.clone());
            append_copy.text.clone_from(&captured.clip.text);
        }
    }

    Ok(Some(captured))
}

fn append_copy_text(current: &str, next: &str) -> String {
    let next = next.trim();
    let current = current.trim_end_matches(['\r', '\n']);

    if current.is_empty() {
        next.to_string()
    } else {
        format!("{current}\n{next}")
    }
}
