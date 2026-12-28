#[cfg(windows)]
pub(crate) mod placement;
pub(crate) mod transfer;
mod tray;
pub(crate) mod window;

pub(crate) use tray::PinTray;

use crate::AppState;
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, EventTarget, Manager, WebviewWindow};
use tokio::sync::oneshot;

const PREFIX: &str = "capture-pin-";

// Keep the payload out of URLs, app-wide events and persistent storage. Only the
// requesting webview can take its own image, and only once.
struct Pin {
    image: Option<Vec<u8>>,
    rgba: Option<[u32; 2]>,
    claimed: bool,
    #[cfg(windows)]
    shared: bool,
    started: Instant,
    loading: Option<oneshot::Sender<Result<(), String>>>,
    hidden: bool,
}

#[derive(Default)]
pub(crate) struct Pins {
    active: Mutex<HashMap<String, Pin>>,
    #[cfg(windows)]
    spare: tokio::sync::Mutex<Option<String>>,
}

impl Pins {
    fn entries(&self) -> MutexGuard<'_, HashMap<String, Pin>> {
        self.active
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }
}

pub(super) fn is_pin(window: &WebviewWindow) -> bool {
    window.label().starts_with(PREFIX)
        && window
            .try_state::<Pins>()
            .is_some_and(|pins| pins.entries().contains_key(window.label()))
}

fn remove_pin(app: &AppHandle, label: &str) {
    let empty = {
        let pins = app.state::<Pins>();
        let mut entries = pins.entries();
        entries.remove(label).is_some() && entries.is_empty()
    };
    if empty {
        app.state::<AppState>().tray.pins.set_enabled(false);
    }
}

#[tauri::command]
pub(crate) async fn pin_capture_image(app: AppHandle, data_url: String) -> Result<(), String> {
    let started = Instant::now();
    let image = super::decode_image(&data_url)?;
    drop(data_url);
    show(&app, image, None, started).await
}

fn trace(started: Instant, stage: &str) {
    if cfg!(debug_assertions) {
        eprintln!("[pin] +{} ms: {stage}", started.elapsed().as_millis());
    }
}

async fn show(
    app: &AppHandle,
    image: Vec<u8>,
    rgba: Option<[u32; 2]>,
    started: Instant,
) -> Result<(), String> {
    let (window, warm) = window::acquire(app).await?;
    trace(started, if warm { "warm window" } else { "new window" });
    let label = window.label();
    let (sender, ready) = oneshot::channel();
    app.state::<Pins>().entries().insert(
        label.to_owned(),
        Pin {
            image: Some(image),
            rgba,
            started,
            claimed: false,
            #[cfg(windows)]
            shared: false,
            loading: Some(sender),
            hidden: false,
        },
    );
    // A cold page also pulls on mount. The claim in transfer is atomic, so
    // notification and initial load can race without consuming the image twice.
    let result = match window.emit_to(EventTarget::window(label), "capture-pin-available", ()) {
        Err(error) => Err(error.to_string()),
        Ok(()) => match tokio::time::timeout(Duration::from_secs(15), ready).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err("Pin closed before loading".into()),
            Err(_) => Err("Pin window timed out".into()),
        },
    };
    if result.is_err() {
        remove_pin(app, label);
        let _ = window.destroy();
    }
    result
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PinAction {
    Ready,
    Failed,
    ClickThrough,
    RestoreMouse,
    HideAll,
    ShowAll,
    CloseAll,
}

#[tauri::command]
pub(crate) fn capture_pin_action(window: WebviewWindow, action: PinAction) -> Result<(), String> {
    use PinAction::*;
    if !is_pin(&window) {
        return Err("Not a pin window".into());
    }
    match action {
        Ready | Failed => {
            let (sender, hidden, started) = {
                let pins = window.state::<Pins>();
                let mut entries = pins.entries();
                let pin = entries.get_mut(window.label()).ok_or("Unknown pin")?;
                // A shared mapping kept the original alive for binary fallback.
                pin.image = None;
                (
                    pin.loading.take().ok_or("Pin already loaded")?,
                    pin.hidden,
                    pin.started,
                )
            };
            let result = if matches!(action, Failed) {
                Err("Could not load capture image".into())
            } else {
                window.state::<AppState>().tray.pins.set_enabled(true);
                if hidden {
                    Ok(())
                } else {
                    window.show().map_err(|e| e.to_string())
                }
            };
            trace(
                started,
                if result.is_ok() {
                    "pin ready"
                } else {
                    "pin failed"
                },
            );
            let _ = sender.send(result);
            Ok(())
        }
        ClickThrough => window
            .set_ignore_cursor_events(true)
            .map_err(|e| e.to_string()),
        _ => apply_to_all(window.app_handle(), action),
    }
}

fn apply_to_all(app: &AppHandle, action: PinAction) -> Result<(), String> {
    use PinAction::*;
    let Some(pins) = app.try_state::<Pins>() else {
        return Ok(());
    };
    // A destroy event can synchronously remove a pin. Never call native window
    // methods under the registry lock, including for the initiating window.
    let mut targets = Vec::new();
    for (label, pin) in pins.entries().iter_mut() {
        if matches!(action, HideAll | ShowAll) {
            pin.hidden = matches!(action, HideAll);
        }
        if pin.loading.is_none() || matches!(action, CloseAll) {
            targets.push(label.clone());
        }
    }
    let mut failure = None;
    for label in targets {
        let Some(window) = app.get_webview_window(&label) else {
            continue;
        };
        let result = match action {
            HideAll => window.hide(),
            ShowAll => window.show(),
            RestoreMouse => window
                .set_ignore_cursor_events(false)
                .and_then(|_| window.emit_to(window.label(), "capture-pin-interactive", ())),
            CloseAll => window.destroy(),
            _ => unreachable!(),
        };
        if let Err(error) = result {
            failure = Some(error.to_string());
        }
    }
    failure.map_or(Ok(()), Err)
}
