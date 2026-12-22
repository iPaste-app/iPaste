mod tray;

pub(crate) use tray::PinTray;

use crate::AppState;
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
    time::Duration,
};
use tauri::{
    ipc::Response, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use tokio::sync::oneshot;

const PREFIX: &str = "capture-pin-";

// Keep the payload out of URLs, app-wide events and persistent storage. Only the
// requesting webview can take its own image, and only once.
struct Pin {
    image: Option<Vec<u8>>,
    loading: Option<oneshot::Sender<Result<(), String>>>,
    hidden: bool,
}

#[derive(Default)]
pub(crate) struct Pins(Mutex<HashMap<String, Pin>>);

impl Pins {
    fn entries(&self) -> MutexGuard<'_, HashMap<String, Pin>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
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
        entries.remove(label);
        entries.is_empty()
    };
    if empty {
        app.state::<AppState>().tray.pins.set_enabled(false);
    }
}

#[tauri::command]
pub(crate) async fn pin_capture_image(app: AppHandle, data_url: String) -> Result<(), String> {
    let image = super::decode_image(&data_url)?;
    drop(data_url);
    let label = format!("{PREFIX}{}", uuid::Uuid::new_v4());
    let (sender, ready) = oneshot::channel();
    app.state::<Pins>().entries().insert(
        label.clone(),
        Pin {
            image: Some(image),
            loading: Some(sender),
            hidden: false,
        },
    );

    let window = WebviewWindowBuilder::new(
        &app,
        &label,
        WebviewUrl::App("index.html?window=capture-pin".into()),
    )
    .title("iPaste")
    .visible(false)
    .focused(false)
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
    .map_err(|error| {
        remove_pin(&app, &label);
        error.to_string()
    })?;
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            remove_pin(&app, &label);
        }
    });

    // The caller can safely dismiss the editor once the image has decoded and
    // been displayed. A failed webview bootstrap mustn't leave a hidden window.
    let result = match tokio::time::timeout(Duration::from_secs(30), ready).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => return Err("Pin closed before loading".into()),
        Err(_) => Err("Pin window timed out".into()),
    };
    if result.is_err() {
        let _ = window.destroy();
    }
    result
}

#[tauri::command]
pub(crate) fn take_capture_pin(window: WebviewWindow) -> Result<Response, String> {
    window
        .try_state::<Pins>()
        .and_then(|pins| pins.entries().get_mut(window.label())?.image.take())
        .map(Response::new)
        .ok_or_else(|| "No pending capture for this window".into())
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
            let (sender, hidden) = {
                let pins = window.state::<Pins>();
                let mut entries = pins.entries();
                let pin = entries.get_mut(window.label()).ok_or("Unknown pin")?;
                (pin.loading.take().ok_or("Pin already loaded")?, pin.hidden)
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
