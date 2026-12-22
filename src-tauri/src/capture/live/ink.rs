//! One interactive surface per recording. The editor owns the reservation even
//! while the webview is loading, so pause/cancel can revoke it at any point.
#[cfg(target_os = "linux")]
#[path = "ink/x11.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "ink/macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "ink/windows.rs"]
mod platform;

use super::{err, Live, Mode, Recording, Session};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, LazyLock, Mutex, Weak,
    },
    time::{Duration, Instant},
};
use tauri::{
    async_runtime::spawn_blocking, AppHandle, Emitter, EventTarget, Manager, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tokio::sync::oneshot;

// Allow a little more than the recorder's three-second heartbeat deadline.
const MAX_IDLE: Duration = Duration::from_secs(4);

// Only the actual calling webview can consume its one-shot. Never put a Live
// resource, window handle or a means of selecting another window in this map.
static PENDING: LazyLock<Mutex<HashMap<String, oneshot::Sender<()>>>> =
    LazyLock::new(Mutex::default);

fn take_ready(label: &str) -> Option<oneshot::Sender<()>> {
    PENDING
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(label)
}

#[tauri::command]
pub(crate) fn live_ink_ready(window: WebviewWindow) -> Result<(), String> {
    take_ready(window.label())
        .ok_or("inactive")?
        .send(())
        .map_err(|_| "inactive".into())
}

pub(super) struct Overlay {
    label: String,
    surface: Option<Arc<Surface>>,
}

impl Drop for Overlay {
    fn drop(&mut self) {
        if let Some(surface) = &self.surface {
            surface.destroy();
        } else {
            take_ready(&self.label);
        }
    }
}

struct Surface {
    window: WebviewWindow,
    closed: AtomicBool,
}

impl Surface {
    fn build(app: AppHandle, label: String, tool: &str) -> Result<Arc<Self>, String> {
        let url = format!("index.html?window=capture-ink&tool={tool}");
        // No capture exclusion and no owner relationship to the control bar:
        // Windows would force an owned drawing surface ABOVE its owner.
        let window = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(url.into()))
            .title("iPaste")
            .visible(false)
            .focused(false)
            .focusable(false)
            .accept_first_mouse(true)
            .transparent(true)
            .disable_drag_drop_handler()
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .build()
            .map_err(err)?;
        let surface = Arc::new(Self {
            window,
            closed: AtomicBool::new(false),
        });
        let weak = Arc::downgrade(&surface);
        surface.window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) {
                if let Some(surface) = weak.upgrade() {
                    surface.closed.store(true, Ordering::Release);
                }
                take_ready(&label);
            }
        });
        Ok(surface)
    }

    fn destroy(&self) {
        // Tauri queues Destroy even on the UI thread. Do not synchronously
        // query the manager or wait here: the resource table may be clearing.
        if !self.closed.swap(true, Ordering::AcqRel) {
            let _ = self.window.destroy();
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // Covers a failed or abandoned build before ownership was transferred.
        self.destroy();
    }
}

fn running(session: &Session) -> Result<(), String> {
    if session.mode == Mode::Scroll
        || session.clock.since.is_none()
        || !matches!(session.recording, Recording::Running(_))
    {
        return Err("inactive".into());
    }
    Ok(())
}

struct Opening {
    tool: String,
    label: String,
    ready: oneshot::Receiver<()>,
}

fn request(live: &Live, tool: String) -> Result<Option<Opening>, String> {
    let mut session = live.0.lock().map_err(err)?;
    running(&session)?;
    match tool.as_str() {
        "off" => {
            session.ink.take();
            return Ok(None);
        }
        "pen" | "arrow" | "rectangle" => {}
        _ => return Err("parameters".into()),
    }
    if let Some(ink) = &session.ink {
        let surface = ink.surface.as_ref().ok_or("Ink is still loading")?;
        if !surface.closed.load(Ordering::Acquire) {
            let surface = surface.clone();
            drop(session);
            let window = &surface.window;
            window
                .emit_to(
                    EventTarget::webview_window(window.label()),
                    "capture-ink-tool",
                    tool,
                )
                .inspect_err(|_| surface.destroy())
                .map_err(err)?;
            return Ok(None);
        }
    }
    let label = format!("capture-ink-{}", uuid::Uuid::new_v4());
    let (sender, ready) = oneshot::channel();
    PENDING.lock().map_err(err)?.insert(label.clone(), sender);
    session.ink = Some(Overlay {
        label: label.clone(),
        surface: None,
    });
    Ok(Some(Opening { label, ready, tool }))
}

async fn open(bar: WebviewWindow, id: u32, opening: Opening) -> Result<(), String> {
    let app = bar.app_handle().clone();
    let Opening { label, ready, tool } = opening;
    let surface = spawn_blocking(move || Surface::build(app, label, &tool))
        .await
        .map_err(err)??;
    ready.await.map_err(|_| "inactive")?;

    // Reacquire the resource, not an Arc kept alive over the webview load.
    // A pause followed by resume (or off followed by on) invalidates the label.
    let live = super::session(&bar, id)?;
    let weak = Arc::downgrade(&surface);
    let owner = Arc::downgrade(&live);
    let area = spawn_blocking(move || {
        let mut session = live.0.lock().map_err(err)?;
        running(&session)?;
        if session
            .clock
            .since
            .is_some_and(|since| since.elapsed() >= MAX_IDLE)
        {
            return Err("inactive".into());
        }
        let ink = session
            .ink
            .as_mut()
            .filter(|ink| ink.label == surface.window.label())
            .ok_or("inactive")?;
        ink.surface = Some(surface);
        Ok::<_, String>(session.area)
    })
    .await
    .map_err(err)??;

    // Only the native positioning/map transaction runs on the UI thread. A
    // delayed callback must not resurrect a window whose session has ended.
    tauri::async_runtime::spawn(watch(owner, weak.clone()));
    let (tx, rx) = oneshot::channel();
    let app = bar.app_handle().clone();
    app.run_on_main_thread(move || {
        let Some(surface) = weak.upgrade() else {
            return;
        };
        if tx.is_closed() || surface.closed.load(Ordering::Acquire) {
            surface.destroy();
            return;
        }
        let result = platform::show(&surface.window, &bar, area);
        if result.is_err() {
            surface.destroy();
        }
        if tx.send(result).is_err() {
            surface.destroy();
        }
    })
    .map_err(err)?;
    let placement = rx.await.map_err(err)?;
    #[cfg(target_os = "linux")]
    let placement = {
        let plan = placement?;
        spawn_blocking(move || plan.align().map_err(err))
            .await
            .map_err(err)?
    };
    placement
}

// The recorder pauses itself if the editor stops sending samples. Also retire
// the input interceptor if the renderer hangs without issuing pause or cancel.
async fn watch(owner: Weak<Live>, surface: Weak<Surface>) {
    let mut last = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let (Some(owner), Some(surface)) = (owner.upgrade(), surface.upgrade()) else {
            break;
        };
        if surface.closed.load(Ordering::Acquire) {
            break;
        }
        if let Ok(session) = owner.0.try_lock() {
            if let Some(since) = session.clock.since {
                last = since;
            }
        }
        if last.elapsed() >= MAX_IDLE {
            surface.destroy();
            break;
        }
    }
}

#[tauri::command]
pub(crate) async fn live_ink(window: WebviewWindow, id: u32, tool: String) -> Result<(), String> {
    let live = super::session(&window, id)?;
    let owner = Arc::downgrade(&live);
    let opening = spawn_blocking(move || request(&live, tool))
        .await
        .map_err(err)??;
    let Some(opening) = opening else {
        return Ok(());
    };
    let label = opening.label.clone();
    let result = tokio::time::timeout(Duration::from_secs(10), open(window, id, opening))
        .await
        .unwrap_or_else(|_| Err("Ink window timed out".into()));
    if result.is_err() {
        spawn_blocking(move || {
            if let Some(live) = owner.upgrade() {
                let mut session = live.0.lock().unwrap_or_else(|e| e.into_inner());
                if session.ink.as_ref().is_some_and(|ink| ink.label == label) {
                    session.ink.take();
                }
            }
        })
        .await
        .map_err(err)?;
    }
    result
}
