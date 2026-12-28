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

#[cfg(windows)]
pub(crate) mod activation;
#[cfg(windows)]
mod region;
#[cfg(windows)]
pub(crate) mod shared;

#[derive(Default)]
pub(crate) struct Session {
    pub(super) opening: AtomicBool,
    // Only construction takes this lock. Window callbacks only touch the slot.
    creation: Mutex<()>,
    slot: Mutex<Slot>,
    #[cfg(windows)]
    changed: std::sync::Condvar,
}

#[derive(Default)]
struct Slot {
    sequence: u32,
    warming: Option<Instant>,
    active: Option<Active>,
    #[cfg(windows)]
    retiring: bool,
    #[cfg(windows)]
    listening: bool,
}

struct Active {
    ticket: u32,
    frame: Frame,
    claimed: bool,
    #[cfg(windows)]
    shared_frame: Option<u32>,
    #[cfg(windows)]
    startup: Option<activation::Startup>,
    #[cfg(windows)]
    phase: activation::Phase,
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
        #[cfg(windows)]
        if self.retiring {
            return Err("Capture window is closing".into());
        }
        self.sequence = self.sequence.wrapping_add(1);
        let ticket = self.sequence;
        let (ready, receiver) = oneshot::channel();
        self.active = Some(Active {
            ticket,
            frame,
            claimed: false,
            #[cfg(windows)]
            shared_frame: None,
            #[cfg(windows)]
            startup: None,
            #[cfg(windows)]
            phase: activation::Phase::Loading,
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
        trace(active.started, "host claimed frame");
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

    #[cfg(windows)]
    fn accept_shared(&mut self, ticket: u32, frame_id: u32) -> Result<Vec<u8>, String> {
        let active = self.current(ticket)?;
        if !active.claimed
            || active.frame.info.frame_id != frame_id
            || active.shared_frame != Some(frame_id)
        {
            return Err("Capture frame expired".into());
        }
        active
            .frame
            .pixels
            .take()
            .ok_or_else(|| "Frame already consumed".into())
    }

    fn release(&mut self, ticket: u32) -> Result<(), String> {
        self.current(ticket)?;
        self.active = None;
        Ok(())
    }

    // Keep this label unavailable until Tauri has removed both the old HWND
    // and its WebView. No new ticket can be attached to a dying editor.
    #[cfg(windows)]
    fn retire(&mut self, ticket: u32) -> Result<(), String> {
        // The safety watchdog deliberately cancelled this launch. A dropped
        // sender is reserved for an actual, unexpected loss of the renderer.
        if let Some(ready) = self.current(ticket)?.ready.take() {
            let _ = ready.send(());
        }
        self.release(ticket)?;
        self.retiring = true;
        Ok(())
    }

    fn destroyed(&mut self) -> bool {
        self.active = None;
        #[cfg(windows)]
        {
            self.listening = false;
            std::mem::take(&mut self.retiring)
        }
        #[cfg(not(windows))]
        false
    }
}

impl Session {
    fn lock(&self) -> MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn active(&self) -> bool {
        self.lock().active.is_some()
    }

    // Called only on the launch worker. If a pin has just taken over, don't
    // treat the disappearing editor as an existing screenshot to refocus.
    #[cfg(windows)]
    pub(super) fn wait_for_handoff(&self, app: &AppHandle) -> Result<(), String> {
        let (mut slot, _) = self
            .changed
            .wait_timeout_while(self.lock(), Duration::from_millis(600), |s| {
                s.active
                    .as_ref()
                    .is_some_and(|a| a.phase == activation::Phase::Parked)
            })
            .map_err(err)?;
        if let Some(a) = slot
            .active
            .as_ref()
            .filter(|a| a.phase == activation::Phase::Parked)
        {
            // The owner is already hidden and clipped, but the old page has
            // not confirmed unmount. Never attach a new frame to that page.
            let ticket = a.ticket;
            trace(a.started, "unmount stalled, replacing parked editor");
            slot.retire(ticket)?;
            drop(slot);
            if let Some(window) = app.get_webview_window(LABEL) {
                window.destroy().map_err(err)?;
            }
        }
        Ok(())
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
        let mut slot = self.lock();
        let active = slot.current(ticket)?;
        active.frame = frame;
        Ok(())
    }
}

// Cumulative times, never the image, window list or desktop coordinates.
pub(super) fn trace(started: Instant, stage: &str) {
    if cfg!(debug_assertions) {
        eprintln!("[capture] +{} ms: {stage}", started.elapsed().as_millis());
    }
}

// A renderer receiving a shared image must never navigate off the app origin.
pub(super) fn local_navigation(app: &AppHandle) -> impl Fn(&tauri::Url) -> bool + Send + 'static {
    let dev = app
        .config()
        .build
        .dev_url
        .clone()
        .filter(|_| tauri::is_dev());
    move |url| {
        dev.as_ref().map_or_else(
            || {
                matches!(
                    (url.scheme(), url.host_str(), url.port()),
                    ("tauri", Some("localhost"), None)
                        | ("http" | "https", Some("tauri.localhost"), None)
                )
            },
            |origin| url.origin() == origin.origin(),
        )
    }
}

fn editor(app: &AppHandle) -> Result<WebviewWindow, String> {
    let session = app.state::<Session>();
    let _creation = session.creation.lock().map_err(err)?;
    #[cfg(windows)]
    {
        // Runs on a worker. Only a stalled editor now needs replacement.
        let (slot, _) = session
            .changed
            .wait_timeout_while(session.lock(), Duration::from_secs(2), |s| s.retiring)
            .map_err(err)?;
        if slot.retiring {
            return Err("Previous capture window did not close".into());
        }
    }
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
    .on_navigation(local_navigation(app))
    .disable_drag_drop_handler()
    .build()
    .map_err(err)?;
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        super::desktop::configure_overlay(hwnd.0);
    }
    let app = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let session = app.state::<Session>();
            let _renew = session.lock().destroyed();
            #[cfg(windows)]
            {
                session.changed.notify_all();
                if _renew {
                    prewarm(app.clone());
                }
            }
        }
    });
    Ok(window)
}

#[cfg(windows)]
pub(crate) fn prewarm(app: AppHandle) {
    // Creating a WebView from the setup thread can deadlock on Windows. Queue
    // it immediately, but don't block the event loop or read the desktop.
    app.state::<Session>().lock().warming = Some(Instant::now());
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(cause) = editor(&app) {
            app.state::<Session>().lock().warming = None;
            eprintln!("[capture] prewarm failed: {cause}");
        }
    });
}

pub(super) struct Pending {
    window: WebviewWindow,
    ticket: u32,
    ready: oneshot::Receiver<()>,
}

impl Pending {
    pub(super) async fn wait(self) -> Result<(), String> {
        #[cfg(windows)]
        {
            let (window, ticket) = (self.window.clone(), self.ticket);
            tauri::async_runtime::spawn(async move {
                // A hidden renderer may stop processing IPC, even after a
                // successful claim. Wake only a known, already-loaded page.
                for delay in [140, 260] {
                    tokio::time::sleep(Duration::from_millis(delay)).await;
                    if delay == 140 {
                        activation::wake_if_loading(&window, ticket).await;
                    }
                    {
                        let session = window.state::<Session>();
                        let mut slot = session.lock();
                        let Ok(active) = slot.current(ticket) else {
                            return;
                        };
                        if active.claimed {
                            return;
                        }
                        trace(active.started, "retrying editor notification");
                    }
                    let _ = window.emit_to(EventTarget::window(LABEL), "capture-available", ());
                }
            });
        }
        match tokio::time::timeout(Duration::from_secs(30), self.ready).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err("Capture editor closed before loading".into()),
            Err(_) => {
                #[cfg(windows)]
                activation::expire_loading(&self.window, self.ticket);
                #[cfg(not(windows))]
                if self
                    .window
                    .state::<Session>()
                    .lock()
                    .release(self.ticket)
                    .is_ok()
                {
                    let _ = self.window.destroy();
                }
                Err("Capture editor did not start".into())
            }
        }
    }
}

pub(super) fn publish(
    app: &AppHandle,
    frame: Frame,
    started: Instant,
    #[cfg(windows)] startup: Option<activation::Startup>,
) -> Result<Pending, String> {
    trace(started, "frame prepared");
    let window = editor(app)?;
    position(&window, &frame.info)?;
    trace(started, "window positioned");
    let session = app.state::<Session>();
    let (ticket, ready) = {
        let mut slot = session.lock();
        let published = slot.publish(frame, started)?;
        #[cfg(windows)]
        {
            slot.current(published.0)?.startup = startup;
        }
        published
    };
    // The initial pull by a cold page and this wake-up race safely: claim is atomic.
    if let Err(error) = app.emit_to(EventTarget::window(LABEL), "capture-available", ()) {
        #[cfg(windows)]
        activation::expire_loading(&window, ticket);
        #[cfg(not(windows))]
        {
            let _ = session.lock().release(ticket);
            let _ = window.destroy();
        }
        return Err(err(error));
    }
    trace(started, "editor notified");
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
    if initial {
        #[cfg(windows)]
        {
            slot.listening = true;
        }
        if let Some(started) = slot.warming.take() {
            trace(started, "prewarm: editor and listener ready");
        }
    }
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
    frame_id: Option<u32>,
) -> Result<Response, String> {
    require_host(&window)?;
    let mut slot = session.lock();
    #[cfg(windows)]
    if let Some(id) = frame_id {
        if slot.current(ticket)?.frame.info.frame_id != id {
            return Err("Capture frame expired".into());
        }
    }
    #[cfg(not(windows))]
    let _ = frame_id;
    slot.pixels(ticket).map(Response::new)
}

#[cfg(windows)]
#[tauri::command]
pub(crate) async fn capture_regions(
    window: WebviewWindow,
    session: State<'_, Session>,
    frame_id: u32,
    index: usize,
) -> Result<Vec<super::desktop::Rect>, String> {
    require_host(&window)?;
    let target = {
        let slot = session.lock();
        let active = slot
            .active
            .as_ref()
            .filter(|a| a.claimed && a.frame.info.frame_id == frame_id)
            .ok_or("Capture frame expired")?;
        active
            .frame
            .info
            .window_regions
            .iter()
            .find(|g| g.index == index && g.probe)
            .cloned()
            .ok_or("Window not available")?
    };
    // An unresponsive provider must not block the renderer or create an
    // unbounded queue of native workers, even across repeated captures.
    static PROBES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let probe = async move {
        let permit = PROBES.acquire().await.map_err(err)?;
        tauri::async_runtime::spawn_blocking(move || {
            let _permit = permit;
            target.refine()
        })
        .await
        .map_err(err)
    };
    let areas = tokio::time::timeout(Duration::from_millis(550), probe)
        .await
        .unwrap_or_else(|_| Ok(vec![]))?;
    let slot = session.lock();
    if slot
        .active
        .as_ref()
        .is_none_or(|a| a.frame.info.frame_id != frame_id)
    {
        return Err("Capture frame expired".into());
    }
    Ok(areas)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LoadTiming {
    shared: bool,
    transfer_ms: u32,
    canvas_ms: u32,
    wait_ms: u32,
    mount_ms: u32,
}

#[tauri::command]
pub(crate) async fn present_capture(
    window: WebviewWindow,
    session: State<'_, Session>,
    ticket: u32,
    shared_frame_id: Option<u32>,
    timing: Option<LoadTiming>,
) -> Result<bool, String> {
    require_host(&window)?;
    #[cfg(windows)]
    if let Some(frame_id) = shared_frame_id {
        let pixels = session.lock().accept_shared(ticket, frame_id)?;
        drop(pixels);
    }
    #[cfg(not(windows))]
    let _ = shared_frame_id;
    let started = {
        let mut slot = session.lock();
        let active = slot.current(ticket)?;
        if !active.claimed || active.frame.pixels.is_some() {
            return Err("Capture not loaded".into());
        }
        active.started
    };
    trace(started, "canvas mounted");
    if let Some(t) = timing.filter(|_| cfg!(debug_assertions)) {
        eprintln!(
            "[capture] {}: transfer={} ms, canvas={} ms, setup gap={} ms, mount={} ms",
            if t.shared { "shared" } else { "ipc" },
            t.transfer_ms,
            t.canvas_ms,
            t.wait_ms,
            t.mount_ms
        );
    }
    #[cfg(windows)]
    return activation::present(&window, ticket).await;
    #[cfg(not(windows))]
    {
        let ready = session
            .lock()
            .current(ticket)?
            .ready
            .take()
            .ok_or("Capture already shown")?;
        window.show().map_err(err)?;
        let _ = window.set_focus();
        trace(started, "window shown");
        let _ = ready.send(());
        Ok(true)
    }
}

#[tauri::command]
pub(crate) async fn release_capture(
    window: WebviewWindow,
    session: State<'_, Session>,
    ticket: u32,
) -> Result<(), String> {
    require_host(&window)?;
    #[cfg(windows)]
    {
        // Only a verified, hidden and input-clipped owner can be reused. Vue
        // has now unmounted the old canvas, key handlers and recording state.
        let mut slot = session.lock();
        let active = slot.current(ticket)?;
        if active.phase != activation::Phase::Parked {
            return Err("Capture window was not parked".into());
        }
        slot.release(ticket)?;
        drop(slot);
        session.changed.notify_all();
    }
    #[cfg(not(windows))]
    {
        session.lock().release(ticket)?;
        window.destroy().map_err(err)?;
    }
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
                #[cfg(windows)]
                frame_id: u32::from(r),
                #[cfg(windows)]
                window_regions: vec![],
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

    #[cfg(windows)]
    #[test]
    fn a_watchdog_retirement_cancels_the_wait_and_blocks_reuse_until_destroyed() {
        let mut slot = Slot::default();
        let (old, mut ready) = slot.publish(frame(1), Instant::now()).unwrap();
        slot.retire(old).unwrap();
        assert_eq!(ready.try_recv(), Ok(()));
        assert!(slot.retiring);
        assert!(slot.claim().is_none());
        assert!(slot.publish(frame(2), Instant::now()).is_err());
        assert!(slot.destroyed());
        let (new, _ready) = slot.publish(frame(2), Instant::now()).unwrap();
        assert_ne!(old, new);
        assert!(slot.retire(old).is_err());
        assert!(!slot.retiring);
        assert_eq!(slot.claim().unwrap().ticket, new);
        assert_eq!(slot.pixels(new).unwrap(), [2, 0, 0, 255]);
    }

    #[cfg(windows)]
    #[test]
    fn shared_acceptance_is_bound_to_the_claimed_frame_and_its_ticket() {
        let mut slot = Slot::default();
        let (ticket, _ready) = slot.publish(frame(8), Instant::now()).unwrap();
        assert!(slot.accept_shared(ticket, 8).is_err());
        slot.claim().unwrap();
        assert!(slot.accept_shared(ticket, 8).is_err());
        slot.current(ticket).unwrap().shared_frame = Some(8);
        assert!(slot.accept_shared(ticket + 1, 8).is_err());
        assert!(slot.accept_shared(ticket, 9).is_err());
        assert_eq!(slot.accept_shared(ticket, 8).unwrap(), [8, 0, 0, 255]);
        assert!(slot.accept_shared(ticket, 8).is_err());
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
