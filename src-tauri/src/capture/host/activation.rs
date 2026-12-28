//! A full-desktop WebView must not own mouse input until its renderer is
//! responsive. All handoffs are scoped to the originating capture ticket.
use super::{err, region::Clip, require_host, trace, Session};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::{Manager, WebviewWindow};
use tokio::sync::oneshot;
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::SetWindowRgn,
    UI::{
        Input::KeyboardAndMouse::{GetAsyncKeyState, SetActiveWindow, VK_ESCAPE},
        WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible, ShowWindow,
            SW_FORCEMINIMIZE,
        },
    },
};

fn escape_down() -> bool {
    // Only use the current down bit. The low bit can refer to an earlier session.
    unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE)) < 0 }
}

// The editor can't receive DOM events between the shortcut and activation.
// Observe a new press only in this gap, without registering a global hotkey.
pub(in crate::capture) struct Startup {
    cancelled: Arc<AtomicBool>,
    preview: Arc<AtomicUsize>,
    origin: usize,
    initially_down: bool,
}

impl Startup {
    pub(in crate::capture) fn listen() -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        let weak = Arc::downgrade(&cancelled);
        let preview = Arc::new(AtomicUsize::new(0));
        let target = preview.clone();
        let initially_down = escape_down();
        let origin = unsafe { GetForegroundWindow() } as usize;
        tauri::async_runtime::spawn(async move {
            let start = Instant::now();
            let mut held = initially_down;
            while start.elapsed() < Duration::from_secs(3) && weak.strong_count() > 0 {
                tokio::time::sleep(Duration::from_millis(8)).await;
                let Some(cancelled) = weak.upgrade() else {
                    break;
                };
                let down = escape_down();
                if down && !held {
                    let foreground = unsafe { GetForegroundWindow() } as usize;
                    if foreground == origin
                        || (foreground != 0 && foreground == target.load(Ordering::Acquire))
                    {
                        cancelled.store(true, Ordering::Release);
                        break;
                    }
                }
                held = down;
            }
        });
        Self {
            cancelled,
            preview,
            origin,
            initially_down,
        }
    }

    pub(in crate::capture) fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire) || (!self.initially_down && escape_down())
    }
}

// The second deadline only protects the untouched editor. Once a real input
// event reaches the renderer, editing, long shots and recordings have no timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Loading,
    Waking(Instant),
    Preview(Instant),
    WaitingForInput(Instant),
    InUse,
    Parked,
}

impl Phase {
    fn remaining(self, now: Instant) -> Option<Duration> {
        let deadline = match self {
            Self::Waking(at) | Self::Preview(at) => at + Duration::from_secs(2),
            Self::WaitingForInput(at) => at + Duration::from_secs(3),
            Self::Loading | Self::InUse | Self::Parked => return None,
        };
        Some(deadline.saturating_duration_since(now))
    }
}

pub(super) fn expire_loading(window: &WebviewWindow, ticket: u32) {
    let session = window.state::<Session>();
    let mut slot = session.lock();
    if slot
        .current(ticket)
        .is_ok_and(|a| a.phase == Phase::Loading)
    {
        let _ = slot.retire(ticket);
        drop(slot);
        let _ = window.destroy();
    }
}

fn watch_startup(window: WebviewWindow, ticket: u32, handle: usize) {
    // Never wait on a WebView callback or a main-thread HWND lookup here.
    tauri::async_runtime::spawn(async move {
        let session = window.state::<Session>();
        loop {
            let delay = {
                let mut slot = session.lock();
                let Ok(active) = slot.current(ticket) else {
                    return;
                };
                let Some(delay) = active.phase.remaining(Instant::now()) else {
                    return;
                };
                if delay.is_zero() {
                    eprintln!(
                        "[capture] +{} ms: {} stalled; safely retiring editor (ticket {})",
                        active.started.elapsed().as_millis(),
                        match active.phase {
                            Phase::Waking(_) => "renderer wake",
                            Phase::Preview(_) => "preview",
                            _ => "input heartbeat",
                        },
                        ticket
                    );
                    let _ = slot.retire(ticket);
                }
                delay
            };
            if delay.is_zero() {
                break;
            }
            tokio::time::sleep(delay).await;
        }
        let _ = window.hide();
        let _ = window.destroy();
        // These are queued operations. If the UI thread itself is stuck, use
        // the Windows cross-thread emergency minimize, never a focus retry.
        tokio::time::sleep(Duration::from_millis(150)).await;
        tauri::async_runtime::spawn_blocking(move || {
            let session = window.state::<Session>();
            let still_retiring = {
                let slot = session.lock();
                slot.retiring && slot.sequence == ticket
            };
            if still_retiring {
                minimize_stalled(handle);
            }
        });
    });
}

fn minimize_stalled(handle: usize) {
    let hwnd = handle as HWND;
    let mut pid = 0;
    // SAFETY: Windows validates the handle. Only operate on our own window,
    // never on the foreground application or the user's other desktop windows.
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == std::process::id() && IsWindowVisible(hwnd) != 0 {
            ShowWindow(hwnd, SW_FORCEMINIMIZE);
        }
    }
}

async fn on_ui<T: Send + 'static>(
    window: &WebviewWindow,
    action: impl FnOnce(&WebviewWindow, HWND) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = oneshot::channel();
    let editor = window.clone();
    window
        .run_on_main_thread(move || {
            let result = editor
                .hwnd()
                .map_err(err)
                .and_then(|hwnd| action(&editor, hwnd.0));
            let _ = tx.send(result);
        })
        .map_err(err)?;
    rx.await.map_err(err)?
}

// If the hotkey came from a pin, keep the handoff on our own UI thread. The
// ordinary cross-application foreground workaround is unnecessary in that case.
fn focus_preview(editor: &WebviewWindow, hwnd: HWND, origin: Option<usize>) {
    let previous = unsafe { GetForegroundWindow() };
    if previous == hwnd {
        return;
    }
    let from_pin = !previous.is_null()
        && origin == Some(previous as usize)
        && editor
            .webview_windows()
            .values()
            .any(|w| crate::capture::pins::is_pin(w) && w.hwnd().is_ok_and(|h| h.0 == previous));
    if from_pin {
        if unsafe { GetForegroundWindow() == previous } {
            unsafe {
                SetActiveWindow(hwnd);
            }
        }
    } else {
        let _ = editor.set_focus();
    }
}

// Both the normal path and the one bounded wake-up use the same owner-thread
// gate. A delayed wake cannot re-show a cancelled or already interactive ticket.
async fn activate(window: &WebviewWindow, ticket: u32, wake: bool) -> Result<bool, String> {
    on_ui(window, move |editor, hwnd| {
        let session = editor.state::<Session>();
        let (started, clip, origin) = {
            let mut slot = session.lock();
            let active = slot.current(ticket)?;
            if wake && active.phase != Phase::Loading {
                return Ok(true);
            }
            if active.startup.as_ref().is_some_and(Startup::cancelled) {
                trace(active.started, "cancelled before display");
                return Ok(false);
            }
            if matches!(active.phase, Phase::Waking(_)) {
                active.phase = Phase::Preview(Instant::now());
                trace(active.started, "renderer awake, waiting for paint");
                return Ok(true);
            }
            if active.phase != Phase::Loading {
                return Err("Capture already presented".into());
            }
            let clip = Clip::preview(&active.frame.info)?;
            if let Some(startup) = &active.startup {
                startup.preview.store(hwnd as usize, Ordering::Release);
            }
            active.phase = if wake {
                Phase::Waking(Instant::now())
            } else {
                Phase::Preview(Instant::now())
            };
            (
                active.started,
                clip,
                active.startup.as_ref().map(|s| s.origin),
            )
        };
        watch_startup(editor.clone(), ticket, hwnd as usize);
        clip.apply(hwnd)?;
        editor.set_focusable(true).map_err(err)?;
        if !clip.matches(hwnd) {
            return Err("Failed to verify capture preview region".into());
        }
        session.check(ticket)?;
        editor.show().map_err(err)?;
        if !clip.matches(hwnd) {
            let _ = editor.hide();
            return Err("Capture preview lost its protected region".into());
        }
        focus_preview(editor, hwnd, origin);
        trace(
            started,
            if wake {
                "waking slow renderer (protected)"
            } else {
                "waiting for paint (protected)"
            },
        );
        Ok(true)
    })
    .await
}

pub(super) async fn present(window: &WebviewWindow, ticket: u32) -> Result<bool, String> {
    activate(window, ticket, false).await
}

pub(super) async fn wake_if_loading(window: &WebviewWindow, ticket: u32) {
    {
        let session = window.state::<Session>();
        let mut slot = session.lock();
        if !slot.listening
            || !slot
                .current(ticket)
                .is_ok_and(|a| a.phase == Phase::Loading)
        {
            return;
        }
    }
    match activate(window, ticket, true).await {
        Ok(true) => (),
        Ok(false) => expire_loading(window, ticket),
        Err(cause) => eprintln!("[capture] protected wake skipped: {cause}"),
    }
}

#[tauri::command]
pub(crate) async fn park_capture(window: WebviewWindow, ticket: u32) -> Result<(), String> {
    require_host(&window)?;
    on_ui(&window, move |editor, hwnd| {
        let session = editor.state::<Session>();
        session.check(ticket)?;
        editor.hide().map_err(err)?;
        Clip::EMPTY.apply(hwnd)?;
        if unsafe { IsWindowVisible(hwnd) != 0 } {
            return Err("Capture window failed to hide".into());
        }
        let mut slot = session.lock();
        let active = slot.current(ticket)?;
        active.phase = Phase::Parked;
        active.startup = None;
        // Esc while loading has finished the launch. A subsequent shortcut
        // can wait for unmount rather than being swallowed by `opening`.
        if let Some(ready) = active.ready.take() {
            let _ = ready.send(());
        }
        Ok(())
    })
    .await
}

// A top-level HWND can be foreground while the keyboard is still routed to a
// different WebView. Only respond to a delayed DOM report for this ticket.
#[tauri::command]
pub(crate) async fn capture_preview_status(
    window: WebviewWindow,
    ticket: u32,
    focused: bool,
    visible: bool,
    layout: bool,
    frames: u32,
) -> Result<(), String> {
    require_host(&window)?;
    on_ui(&window, move |editor, hwnd| {
        let session = editor.state::<Session>();
        let started = {
            let mut slot = session.lock();
            let active = slot.current(ticket)?;
            if !matches!(active.phase, Phase::Preview(_)) { return Ok(()); }
            active.started
        };
        let foreground = unsafe { GetForegroundWindow() == hwnd && IsWindowVisible(hwnd) != 0 };
        trace(started, &format!(
            "preview pending: foreground={foreground}, focused={focused}, visible={visible}, layout={layout}, frames={frames}"
        ));
        if foreground && !focused {
            let view: &tauri::Webview = editor.as_ref();
            view.set_focus().map_err(err)?;
        }
        Ok(())
    }).await
}

#[tauri::command]
pub(crate) async fn capture_painted(window: WebviewWindow, ticket: u32) -> Result<bool, String> {
    require_host(&window)?;
    on_ui(&window, move |editor, hwnd| {
        let session = editor.state::<Session>();
        let clip = {
            let mut slot = session.lock();
            let active = slot.current(ticket)?;
            if !matches!(active.phase, Phase::Preview(_)) || active.frame.pixels.is_some() {
                return Err("Capture preview expired".into());
            }
            Clip::preview(&active.frame.info)?
        };
        if !clip.matches(hwnd)
            || unsafe {
                IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || GetForegroundWindow() != hwnd
            }
        {
            eprintln!(
                "[capture] preview lost foreground, visibility or protected region; input refused"
            );
            return Ok(false);
        }
        // Re-check after the native calls, then arm the next deadline BEFORE
        // restoring input. No HWND operations are performed under the lock.
        {
            let mut slot = session.lock();
            let active = slot.current(ticket)?;
            if !matches!(active.phase, Phase::Preview(_))
                || active.startup.take().is_some_and(|s| s.cancelled())
            {
                return Ok(false);
            }
            active.phase = Phase::WaitingForInput(Instant::now());
        }
        // NULL restores normal hit testing and redraws the existing surface.
        if unsafe { SetWindowRgn(hwnd, std::ptr::null_mut(), 1) } == 0 {
            return Err("Failed to enable capture input".into());
        }
        let mut slot = session.lock();
        let active = slot.current(ticket)?;
        if let Some(ready) = active.ready.take() {
            let _ = ready.send(());
        }
        trace(active.started, "canvas ready, input enabled");
        Ok(true)
    })
    .await
}

#[tauri::command]
pub(crate) fn capture_responsive(
    window: WebviewWindow,
    ticket: u32,
    interacted: bool,
) -> Result<(), String> {
    require_host(&window)?;
    let session = window.state::<Session>();
    let mut slot = session.lock();
    let active = slot.current(ticket)?;
    if matches!(active.phase, Phase::WaitingForInput(_)) {
        active.phase = if interacted {
            Phase::InUse
        } else {
            Phase::WaitingForInput(Instant::now())
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_preview_and_unresponsive_untouched_editor_can_expire() {
        let now = Instant::now();
        let later = now + Duration::from_secs(60);
        assert_eq!(Phase::Loading.remaining(later), None);
        assert_eq!(Phase::Parked.remaining(later), None);
        assert_eq!(Phase::Waking(now).remaining(later), Some(Duration::ZERO));
        assert_eq!(
            Phase::Preview(now).remaining(now),
            Some(Duration::from_secs(2))
        );
        assert_eq!(Phase::Preview(now).remaining(later), Some(Duration::ZERO));
        assert_eq!(
            Phase::WaitingForInput(now).remaining(later),
            Some(Duration::ZERO)
        );
        assert_eq!(
            Phase::WaitingForInput(later).remaining(later),
            Some(Duration::from_secs(3))
        );
        assert_eq!(Phase::InUse.remaining(later), None);
    }
}
