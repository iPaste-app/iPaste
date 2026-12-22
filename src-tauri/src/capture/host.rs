//! A hidden editor may outlive a capture. Only an explicit launch publishes a
//! frame; neither prewarming nor listening to the wake-up event reads the screen.
use super::{err, position, require_host, Frame, FrameInfo, LABEL};
use serde::Serialize;
use std::{
    sync::{atomic::AtomicBool, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tauri::{
    ipc::Response, AppHandle, Emitter, EventTarget, Manager, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use tokio::sync::oneshot;

#[derive(Default)]
pub(crate) struct Session {
    pub(super) opening: AtomicBool,
    // Only construction takes this lock. Window callbacks only touch the slot.
    creation: Mutex<()>,
    slot: Mutex<Slot>,
}

#[derive(Default)]
struct Slot {
    sequence: u32,
    active: Option<Active>,
}

struct Active {
    ticket: u32,
    frame: Frame,
    claimed: bool,
    ready: Option<oneshot::Sender<()>>,
    started: Instant,
}

#[derive(Serialize)]
pub(crate) struct Request {
    ticket: u32,
    info: FrameInfo,
}

impl Slot {
    fn publish(
        &mut self,
        frame: Frame,
        started: Instant,
    ) -> Result<(u32, oneshot::Receiver<()>), String> {
        if self.active.is_some() {
            return Err("Capture already active".into());
        }
        self.sequence = self.sequence.wrapping_add(1);
        let ticket = self.sequence;
        let (ready, receiver) = oneshot::channel();
        self.active = Some(Active {
            ticket,
            frame,
            claimed: false,
            ready: Some(ready),
            started,
        });
        Ok((ticket, receiver))
    }

    fn current(&mut self, ticket: u32) -> Result<&mut Active, String> {
        self.active
            .as_mut()
            .filter(|a| a.ticket == ticket)
            .ok_or_else(|| "Capture expired".into())
    }

    fn claim(&mut self) -> Option<Request> {
        let active = self.active.as_mut().filter(|a| !a.claimed)?;
        active.claimed = true;
        trace(active.started, "editor ready");
        Some(Request {
            ticket: active.ticket,
            info: active.frame.info.clone(),
        })
    }

    fn pixels(&mut self, ticket: u32) -> Result<Vec<u8>, String> {
        let active = self.current(ticket)?;
        if !active.claimed {
            return Err("Capture not claimed".into());
        }
        let bytes = active.frame.pixels.take().ok_or("Frame already consumed")?;
        if active.ready.is_some() {
            trace(active.started, "sending pixels");
        }
        Ok(bytes)
    }

    fn release(&mut self, ticket: u32) -> Result<(), String> {
        self.current(ticket)?;
        self.active = None;
        Ok(())
    }
}

impl Session {
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn active(&self) -> bool {
        self.lock().active.is_some()
    }

    pub(super) fn info(&self) -> Result<FrameInfo, String> {
        self.lock()
            .active
            .as_ref()
            .map(|a| a.frame.info.clone())
            .ok_or_else(|| "Capture expired".into())
    }

    pub(super) fn check(&self, ticket: u32) -> Result<(), String> {
        self.lock().current(ticket).map(|_| ())
    }

    pub(super) fn replace(&self, ticket: u32, frame: Frame) -> Result<(), String> {
        self.lock().current(ticket)?.frame = frame;
        Ok(())
    }
}

// Cumulative times, never the image, window list or desktop coordinates.
fn trace(started: Instant, stage: &str) {
    if cfg!(debug_assertions) {
        eprintln!("[capture] +{} ms: {stage}", started.elapsed().as_millis());
    }
}

fn editor(app: &AppHandle) -> Result<WebviewWindow, String> {
    let session = app.state::<Session>();
    let _creation = session.creation.lock().map_err(err)?;
    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(
        app,
        LABEL,
        WebviewUrl::App("index.html?window=capture".into()),
    )
    .title("iPaste · Capture")
    .visible(false)
    .focused(false)
    .decorations(false)
    .skip_taskbar(true)
    .shadow(false)
    .always_on_top(true)
    .resizable(false)
    .transparent(true)
    .disable_drag_drop_handler()
    .build()
    .map_err(err)?;
    let app = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            app.state::<Session>().lock().active = None;
        }
    });
    Ok(window)
}

#[cfg(windows)]
pub(crate) fn prewarm(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        // A failed prewarm is harmless: an actual capture retries construction.
        let _ = tauri::async_runtime::spawn_blocking(move || editor(&app)).await;
    });
}

pub(super) struct Pending {
    window: WebviewWindow,
    ticket: u32,
    ready: oneshot::Receiver<()>,
}

impl Pending {
    pub(super) async fn wait(self) -> Result<(), String> {
        match tokio::time::timeout(Duration::from_secs(30), self.ready).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err("Capture editor closed before loading".into()),
            Err(_) => {
                let expired = self
                    .window
                    .state::<Session>()
                    .lock()
                    .release(self.ticket)
                    .is_ok();
                if expired {
                    let _ = self.window.destroy();
                }
                Err("Capture editor did not start".into())
            }
        }
    }
}

pub(super) fn publish(app: &AppHandle, frame: Frame, started: Instant) -> Result<Pending, String> {
    trace(started, "frame prepared");
    let window = editor(app)?;
    position(&window, &frame.info)?;
    trace(started, "window positioned");
    let session = app.state::<Session>();
    let (ticket, ready) = session.lock().publish(frame, started)?;
    // The initial pull by a cold page and this wake-up race safely: claim is atomic.
    if let Err(error) = app.emit_to(EventTarget::window(LABEL), "capture-available", ()) {
        let _ = session.lock().release(ticket);
        let _ = window.destroy();
        return Err(err(error));
    }
    Ok(Pending {
        window,
        ticket,
        ready,
    })
}

#[tauri::command]
pub(crate) fn capture_info(
    window: WebviewWindow,
    session: State<'_, Session>,
    initial: bool,
) -> Result<Option<Request>, String> {
    require_host(&window)?;
    let mut slot = session.lock();
    // A document reload has lost the old canvases and recording controls. Close
    // it rather than leaving an invisible active session or rereading the screen.
    if initial && slot.active.as_ref().is_some_and(|a| a.ready.is_none()) {
        return Err("Capture editor was reloaded".into());
    }
    Ok(slot.claim())
}

#[tauri::command]
pub(crate) async fn capture_pixels(
    window: WebviewWindow,
    session: State<'_, Session>,
    ticket: u32,
) -> Result<Response, String> {
    require_host(&window)?;
    session.lock().pixels(ticket).map(Response::new)
}

#[tauri::command]
pub(crate) async fn present_capture(
    window: WebviewWindow,
    session: State<'_, Session>,
    ticket: u32,
) -> Result<(), String> {
    require_host(&window)?;
    let (started, ready) = {
        let mut slot = session.lock();
        let active = slot.current(ticket)?;
        if active.frame.pixels.is_some() {
            return Err("Capture not loaded".into());
        }
        (
            active.started,
            active.ready.take().ok_or("Capture already shown")?,
        )
    };
    trace(started, "canvas mounted");
    window.show().map_err(err)?;
    let _ = window.set_focus();
    trace(started, "window shown");
    let _ = ready.send(());
    Ok(())
}

#[tauri::command]
pub(crate) async fn release_capture(
    window: WebviewWindow,
    session: State<'_, Session>,
    ticket: u32,
) -> Result<(), String> {
    require_host(&window)?;
    // The page has already hidden the overlay and unmounted its canvases.
    session.lock().release(ticket)?;
    #[cfg(not(windows))]
    window.destroy().map_err(err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::desktop::Rect;

    fn frame(r: u8) -> Frame {
        let bounds = Rect {
            x: -1,
            y: 0,
            width: 1,
            height: 1,
        };
        Frame {
            info: FrameInfo {
                bounds,
                monitors: vec![bounds],
                #[cfg(windows)]
                monitor_scales: vec![1.0],
                windows: vec![],
                cursor: (-1, 0),
                include_cursor: false,
                image_size: None,
            },
            pixels: Some(vec![r, 0, 0, 255]),
        }
    }

    #[test]
    fn idle_host_has_no_pixels_and_one_launch_allows_one_claim() {
        let session = Session::default();
        assert!(!session.active());
        assert!(session.lock().claim().is_none());
        let mut slot = session.lock();
        let (ticket, _ready) = slot.publish(frame(1), Instant::now()).unwrap();
        assert!(slot.pixels(ticket).is_err());
        assert_eq!(slot.claim().unwrap().ticket, ticket);
        assert!(slot.claim().is_none());
        assert_eq!(slot.pixels(ticket).unwrap(), [1, 0, 0, 255]);
        assert!(slot.pixels(ticket).is_err());
        // Temporarily hidden (e.g. a long screenshot) is not idle.
        assert!(slot.publish(frame(2), Instant::now()).is_err());
    }

    #[test]
    fn expired_requests_cannot_read_replace_or_cancel_a_later_frame() {
        let session = Session::default();
        let (old, mut wait) = session.lock().publish(frame(1), Instant::now()).unwrap();
        session.lock().release(old).unwrap();
        assert_eq!(wait.try_recv(), Err(oneshot::error::TryRecvError::Closed));
        let (new, _ready) = session.lock().publish(frame(2), Instant::now()).unwrap();
        assert_ne!(new, old);
        assert_eq!(session.lock().claim().unwrap().ticket, new);
        assert!(session.lock().release(old).is_err());
        assert!(session.replace(old, frame(3)).is_err());
        assert!(session.lock().pixels(old).is_err());
        assert_eq!(session.lock().pixels(new).unwrap(), [2, 0, 0, 255]);
        session.lock().release(new).unwrap();
        assert!(!session.active());
        assert!(session.info().is_err());
    }

    #[test]
    fn retake_delivers_new_pixels_without_mounting_a_second_editor() {
        let session = Session::default();
        let (ticket, _ready) = session.lock().publish(frame(1), Instant::now()).unwrap();
        session.lock().claim().unwrap();
        session.lock().pixels(ticket).unwrap();
        session.replace(ticket, frame(2)).unwrap();
        assert!(session.lock().claim().is_none());
        assert_eq!(session.lock().pixels(ticket).unwrap(), [2, 0, 0, 255]);
        assert!(session.lock().pixels(ticket).is_err());
    }
}
