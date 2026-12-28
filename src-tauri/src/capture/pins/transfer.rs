//! Only the editor can submit raw pixels. A pin can request just the single
//! payload assigned to its private WebView, never someone else's label.
use super::{show, trace, Pins};
use crate::capture::{check_size, outputs, require_editor};
use serde::Serialize;
use std::time::Instant;
use tauri::{
    ipc::{InvokeBody, Request, Response},
    Manager, WebviewWindow,
};

const MAX_RGBA_BYTES: usize = 64 * 1024 * 1024;

fn dimensions(request: &Request<'_>) -> Result<Option<[u32; 2]>, String> {
    let headers = request.headers();
    if !headers.contains_key("x-ipaste-width") && !headers.contains_key("x-ipaste-height") {
        return Ok(None);
    }
    let read = |key: &str| {
        headers
            .get(key)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or("Missing pixel dimensions")
    };
    let (width, height) = (read("x-ipaste-width")?, read("x-ipaste-height")?);
    check_size(width, height)?;
    Ok(Some([width, height]))
}

#[tauri::command]
pub(crate) async fn pin_capture_pixels(
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<bool, String> {
    require_editor(&window)?;
    #[cfg(windows)]
    let ticket = {
        let ticket = request
            .headers()
            .get("x-ipaste-ticket")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u32>().ok())
            .ok_or("Missing capture ticket")?;
        window.state::<crate::capture::Session>().check(ticket)?;
        ticket
    };
    let started = Instant::now();
    let rgba = dimensions(&request)?;
    let bytes = if let Some([width, height]) = rgba {
        let InvokeBody::Raw(bytes) = request.body() else {
            return Err("Expected RGBA pixels".into());
        };
        if bytes.len() > MAX_RGBA_BYTES || bytes.len() != width as usize * height as usize * 4 {
            return Err("Invalid pin dimensions".into());
        }
        bytes.as_slice()
    } else {
        // Very tall stitches use asynchronous PNG instead of multiple huge
        // uncompressed allocations. Never send them as Base64 in JSON.
        outputs::png(&window, &request)?
    };
    if cfg!(debug_assertions) {
        let ms = |key: &str| {
            request
                .headers()
                .get(key)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u128>().ok())
                .unwrap_or_default()
        };
        let export = ms("x-ipaste-export-ms");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let transfer = now.saturating_sub(ms("x-ipaste-sent-at"));
        eprintln!(
            "[pin] {} received, export={export} ms, upload={transfer} ms",
            if rgba.is_some() { "rgba" } else { "png" }
        );
    }
    show(window.app_handle(), bytes.to_vec(), rgba, started).await?;
    // The pin has its own pixels and is already visible. Don't wait for an
    // IPC round trip through a now-unfocused editor to relinquish the desktop.
    #[cfg(windows)]
    {
        match crate::capture::host::activation::park_capture(window, ticket).await {
            Ok(()) => return Ok(true),
            Err(error) => eprintln!("[pin] falling back to normal editor close: {error}"),
        }
    }
    Ok(false)
}

#[derive(Serialize)]
pub(crate) struct PinInfo {
    rgba: Option<[u32; 2]>,
    index: usize,
}

#[tauri::command]
pub(crate) fn capture_pin_info(window: WebviewWindow) -> Option<PinInfo> {
    let pins = window.state::<Pins>();
    let mut entries = pins.entries();
    let index = entries.len().saturating_sub(1);
    let pin = entries.get_mut(window.label())?;
    if pin.claimed || pin.loading.is_none() {
        return None;
    }
    pin.claimed = true;
    trace(pin.started, "renderer claimed image");
    Some(PinInfo {
        rgba: pin.rgba,
        index,
    })
}

#[tauri::command]
pub(crate) fn take_capture_pin(window: WebviewWindow) -> Result<Response, String> {
    window
        .try_state::<Pins>()
        .and_then(|pins| {
            pins.entries()
                .get_mut(window.label())
                .filter(|pin| pin.claimed)?
                .image
                .take()
        })
        .map(Response::new)
        .ok_or_else(|| "No pending capture for this window".into())
}

#[cfg(windows)]
#[tauri::command]
pub(crate) async fn share_pin_pixels(window: WebviewWindow) -> Result<(), String> {
    use crate::capture::{err, host::shared::post_buffer};
    let label = window.label().to_owned();
    let app = window.app_handle().clone();
    let size = {
        let pins = app.state::<Pins>();
        let mut entries = pins.entries();
        let pin = entries
            .get_mut(&label)
            .filter(|p| p.claimed && !p.shared && p.rgba.is_some())
            .ok_or("No pending pin pixels")?;
        pin.shared = true;
        pin.image.as_ref().ok_or("Pin already consumed")?.len()
    };
    let (tx, rx) = tokio::sync::oneshot::channel();
    window
        .with_webview(move |view| {
            // Each pin is single-use. No editor ticket or frame can be requested here.
            let result = post_buffer(view, 0, 0, size, |destination| {
                let pins = app.state::<Pins>();
                let entries = pins.entries();
                let image = entries
                    .get(&label)
                    .and_then(|p| p.image.as_ref())
                    .ok_or("Pin expired")?;
                destination.copy_from_slice(image);
                Ok(())
            });
            let _ = tx.send(result);
        })
        .map_err(err)?;
    rx.await.map_err(err)?
}
