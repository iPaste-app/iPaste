// Check native opt-out metadata before asking the clipboard owner for any content.
// None means the clipboard was busy; retry instead of recording an unverified item.
#[cfg(windows)]
pub(crate) fn is_sensitive() -> Option<bool> {
    use std::sync::LazyLock;
    use windows_sys::Win32::System::{
        DataExchange::{
            CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
            RegisterClipboardFormatW,
        },
        Memory::{GlobalLock, GlobalSize, GlobalUnlock},
    };

    static FORMATS: LazyLock<(u32, u32)> = LazyLock::new(|| unsafe {
        (
            RegisterClipboardFormatW(windows_sys::w!(
                "ExcludeClipboardContentFromMonitorProcessing"
            )),
            RegisterClipboardFormatW(windows_sys::w!("CanIncludeInClipboardHistory")),
        )
    });
    let (exclude, history) = *FORMATS;
    let _access = super::access::lock();
    unsafe {
        if IsClipboardFormatAvailable(exclude) != 0 {
            return Some(true);
        }
        if IsClipboardFormatAvailable(history) == 0 {
            return Some(false);
        }
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return None;
        }
        // CanIncludeInClipboardHistory is a DWORD. Only an explicit opt-in allows capture.
        let handle = GetClipboardData(history);
        let mut allowed = false;
        if !handle.is_null() && GlobalSize(handle) >= size_of::<u32>() {
            let data = GlobalLock(handle).cast::<u32>();
            if !data.is_null() {
                allowed = data.read_unaligned() == 1;
                GlobalUnlock(handle);
            }
        }
        CloseClipboard();
        Some(!allowed)
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn is_sensitive() -> Option<bool> {
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{ns_string, NSArray};
    let types = NSArray::from_slice(&[ns_string!("org.nspasteboard.ConcealedType")]);
    Some(
        NSPasteboard::generalPasteboard()
            .availableTypeFromArray(&types)
            .is_some(),
    )
}

#[cfg(target_os = "linux")]
pub(crate) fn is_sensitive() -> Option<bool> {
    use gtk::{gdk, glib, Clipboard};
    use std::{sync::mpsc, time::Duration};
    let (tx, rx) = mpsc::channel();
    glib::idle_add_once(move || {
        let clipboard = Clipboard::get(&gdk::SELECTION_CLIPBOARD);
        clipboard.request_contents(&gdk::Atom::intern("TARGETS"), move |_, data| {
            let hidden = data.targets().is_some_and(|targets| {
                targets.contains(&gdk::Atom::intern("x-kde-passwordManagerHint"))
            });
            let _ = tx.send(hidden);
        });
    });
    rx.recv_timeout(Duration::from_millis(500)).ok()
}
