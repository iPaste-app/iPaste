use super::{
    append::capture_append_copy_item,
    emit_captured,
    marker::observed_clipboard_change_id,
    reader::{read_clipboard_item, ClipboardRead},
    ClipboardState,
};
use crate::{
    models::{CapturedClipboardItem, ClipboardCaptured},
    Store,
};
use std::{sync::Arc, thread, time::Duration};
use tauri::Emitter;

pub(crate) fn spawn_clipboard_watcher(
    app: tauri::AppHandle,
    store: Store,
    clipboard: Arc<ClipboardState>,
) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_millis(poll(&app, &store, &clipboard)));
    });
}

fn poll(app: &tauri::AppHandle, store: &Store, clipboard: &ClipboardState) -> u64 {
    let enabled = clipboard.is_listening().unwrap_or(false);
    if !enabled {
        return 500;
    }

    let before_change_id = observed_clipboard_change_id();
    if clipboard.marker.already_seen(before_change_id) {
        return 150;
    }
    let capture_started = std::time::Instant::now();

    // A selection notification may arrive before its writer has marked
    // the payload as ephemeral. Take the command lock before reading it.
    #[cfg(target_os = "linux")]
    let _capture_guard = super::access::lock_capture();
    let check_flags = clipboard
        .privacy
        .read()
        .map(|rules| rules.sensitive)
        .unwrap_or(true);
    if check_flags {
        match super::sensitive::is_sensitive() {
            Some(true) => {
                clipboard.marker.remember(before_change_id, None);
                return 150;
            }
            None => return 150,
            Some(false) => {}
        }
    }
    match read_clipboard_item() {
        Ok(ClipboardRead::Item(item)) => {
            let after_change_id = observed_clipboard_change_id();
            if before_change_id.is_some()
                && after_change_id.is_some()
                && before_change_id != after_change_id
            {
                return 120;
            }

            let change_id = after_change_id.or(before_change_id);
            if !clipboard
                .marker
                .should_capture(change_id, &item.content_hash)
            {
                #[cfg(target_os = "linux")]
                clipboard.marker.remember(change_id, None);
                return 150;
            }

            let is_image = item.clip_type == "image";
            let read_elapsed = capture_started.elapsed();
            let capture_result = persist_capture(store, clipboard, item, change_id);
            if cfg!(debug_assertions) && is_image {
                eprintln!(
                    "[image capture] read={:?}, persist={:?}, success={}",
                    read_elapsed,
                    capture_started.elapsed().saturating_sub(read_elapsed),
                    capture_result.is_ok(),
                );
            }

            match capture_result {
                Ok(Some(captured)) => emit_captured(app, captured),
                Ok(None) => {}
                Err(error) => {
                    let _ = app.emit("ipaste://capture-error", error);
                }
            }
        }
        Ok(ClipboardRead::Empty) => {
            if observed_clipboard_change_id() == before_change_id {
                clipboard.marker.remember(before_change_id, None);
            }
        }
        Ok(ClipboardRead::Occupied) => {}
        Err(error) => {
            let _ = app.emit("ipaste://capture-error", error);
            return 700;
        }
    }

    150
}

fn persist_capture(
    store: &Store,
    clipboard: &ClipboardState,
    item: CapturedClipboardItem,
    change_id: Option<u64>,
) -> Result<Option<ClipboardCaptured>, String> {
    let rules = clipboard.privacy.read().map_err(|e| e.to_string())?;
    if rules.ignores(&item) {
        // Without sequence numbers, remember only the in-memory deduplication hash.
        clipboard
            .marker
            .remember(change_id, change_id.is_none().then_some(item.content_hash));
        return Ok(None);
    }
    // Append-copy records the marker for its newly combined text, not the input.
    if let Some(captured) = capture_append_copy_item(
        store,
        &clipboard.append_copy,
        &clipboard.marker,
        &item,
        &rules,
    )? {
        return Ok(Some(captured));
    }
    let content_hash = item.content_hash.clone();
    let captured = store.insert_captured_item(item)?;
    // Busy or failed reads remain retryable. A newer clipboard change must not be acknowledged.
    if observed_clipboard_change_id() == change_id {
        clipboard.marker.remember(change_id, Some(content_hash));
    }
    Ok(Some(captured))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::capture::captured_text;

    #[test]
    fn privacy_skip_never_enters_history_or_append_buffer() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("private.sqlite")).unwrap();
        let clipboard = ClipboardState::new(Default::default());
        let before = store.snapshot().unwrap().0.total_count;
        for enabled in [false, true] {
            {
                let mut append = clipboard.append_copy.lock().unwrap();
                append.is_enabled = enabled;
                append.session_id = Some("session".into());
                append.text = "keep".into();
            }
            let item = captured_text(None, "password=example").unwrap();
            let id = if enabled { Some(42) } else { None };
            let hash = item.content_hash.clone();
            assert!(persist_capture(&store, &clipboard, item, id)
                .unwrap()
                .is_none());
            assert!(!clipboard.marker.should_capture(id, &hash));
            assert_eq!(clipboard.append_copy.lock().unwrap().text, "keep");
            assert_eq!(store.snapshot().unwrap().0.total_count, before);
        }
    }
}
