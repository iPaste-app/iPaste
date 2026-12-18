#[cfg(target_os = "macos")]
use objc2_app_kit::NSPasteboard;
use std::sync::Mutex;
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;

#[cfg(target_os = "linux")]
pub(super) use crate::linux::clipboard_generation as observed_clipboard_change_id;
#[cfg(not(target_os = "linux"))]
pub(super) use clipboard_change_id as observed_clipboard_change_id;

#[derive(Default)]
struct LastChange {
    id: Option<u64>,
    hash: Option<String>,
}

/// Publish a clipboard sequence number and its content hash together. The watcher
/// must not observe a new sequence number paired with a previous write's hash.
#[derive(Default)]
pub(crate) struct ClipboardMarker(Mutex<LastChange>);

impl ClipboardMarker {
    fn last(&self) -> std::sync::MutexGuard<'_, LastChange> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn already_seen(&self, id: Option<u64>) -> bool {
        id.is_some() && self.last().id == id
    }

    pub(crate) fn should_capture(&self, id: Option<u64>, hash: &str) -> bool {
        let last = self.last();
        let same_hash = last.hash.as_deref() == Some(hash);
        // X11 notifies asynchronously. Do not record our own one-time code as history.
        if cfg!(target_os = "linux") && last.id.is_none() && same_hash {
            return false;
        }
        match id {
            Some(_) => last.id != id,
            None => !same_hash,
        }
    }

    pub(crate) fn remember_current(&self, hash: Option<String>) {
        let id = clipboard_change_id();
        let mut last = self.last();
        // On X11 the next selection notification will provide the actual generation.
        if cfg!(target_os = "linux") || id.is_some() {
            last.id = id;
        }
        if hash.is_some() {
            last.hash = hash;
        }
    }

    pub(crate) fn remember(&self, id: Option<u64>, hash: Option<String>) {
        let mut last = self.last();
        if id.is_some() {
            last.id = id;
        }
        if hash.is_some() {
            last.hash = hash;
        }
    }
}

#[cfg(target_os = "windows")]
pub(super) fn clipboard_change_id() -> Option<u64> {
    let value = unsafe { GetClipboardSequenceNumber() };
    (value != 0).then_some(value as u64)
}

#[cfg(target_os = "macos")]
pub(super) fn clipboard_change_id() -> Option<u64> {
    let value = NSPasteboard::generalPasteboard().changeCount();
    (value >= 0).then_some(value as u64)
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub(super) fn clipboard_change_id() -> Option<u64> {
    None
}
