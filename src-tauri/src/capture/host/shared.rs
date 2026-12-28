//! A single read-only WebView2 mapping per frame. Keep the original until the
//! renderer confirms its canvas write, so a failed handoff never needs a retake.
use super::{err, require_host, trace, Session};
use tauri::{webview::PlatformWebview, Manager, State, WebviewWindow};
use tokio::sync::oneshot;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Environment12, ICoreWebView2_17, COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
};
use windows::core::{Interface, HSTRING};

fn post(
    view: PlatformWebview,
    session: &Session,
    ticket: u32,
    frame_id: u32,
) -> Result<(), String> {
    let (size, started) = {
        let mut slot = session.lock();
        let active = slot.current(ticket)?;
        if !active.claimed
            || active.frame.info.frame_id != frame_id
            || active.shared_frame == Some(frame_id)
        {
            return Err("Capture frame unavailable".into());
        }
        let pixels = active
            .frame
            .pixels
            .as_ref()
            .ok_or("Frame already consumed")?;
        active.shared_frame = Some(frame_id);
        (pixels.len(), active.started)
    };
    trace(started, "sharing pixels");
    post_buffer(view, ticket, frame_id, size, |destination| {
        // Never hold the session lock over WebView calls. A timeout or retake
        // during allocation may already have consumed or replaced this frame.
        let mut slot = session.lock();
        let active = slot.current(ticket)?;
        let pixels = active
            .frame
            .pixels
            .as_ref()
            .filter(|p| active.frame.info.frame_id == frame_id && p.len() == size)
            .ok_or("Capture frame expired")?;
        destination.copy_from_slice(pixels);
        Ok(())
    })?;
    trace(started, "shared buffer posted");
    Ok(())
}

pub(in crate::capture) fn post_buffer(
    view: PlatformWebview,
    ticket: u32,
    frame_id: u32,
    size: usize,
    fill: impl FnOnce(&mut [u8]) -> Result<(), String>,
) -> Result<(), String> {
    let env: ICoreWebView2Environment12 = view.environment().cast().map_err(err)?;
    // SAFETY: with_webview keeps all COM calls and the mapping on the UI thread.
    let core: ICoreWebView2_17 = unsafe { view.controller().CoreWebView2() }
        .and_then(|core| core.cast())
        .map_err(err)?;
    let buffer = unsafe { env.CreateSharedBuffer(size as u64) }.map_err(err)?;
    let mut destination = std::ptr::null_mut();
    unsafe { buffer.Buffer(&mut destination) }.map_err(err)?;
    if destination.is_null() {
        return Err("Shared mapping unavailable".into());
    }
    // SAFETY: this is a new mapping of exactly `size` bytes. The temporary
    // slice expires before the read-only buffer becomes accessible to script.
    fill(unsafe { std::slice::from_raw_parts_mut(destination, size) })?;
    let metadata = HSTRING::from(format!(r#"{{"ticket":{ticket},"frameId":{frame_id}}}"#));
    // WebView2 gives the page its own reference, released by releaseBuffer().
    unsafe {
        core.PostSharedBufferToScript(
            &buffer,
            COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
            &metadata,
        )
    }
    .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn share_capture_pixels(
    window: WebviewWindow,
    ticket: u32,
    frame_id: u32,
) -> Result<(), String> {
    require_host(&window)?;
    let app = window.app_handle().clone();
    let (tx, rx) = oneshot::channel();
    window
        .with_webview(move |view| {
            let _ = tx.send(post(view, &app.state::<Session>(), ticket, frame_id));
        })
        .map_err(err)?;
    rx.await.map_err(err)?
}

#[tauri::command]
pub(crate) async fn accept_capture_pixels(
    window: WebviewWindow,
    session: State<'_, Session>,
    ticket: u32,
    frame_id: u32,
) -> Result<(), String> {
    require_host(&window)?;
    let pixels = session.lock().accept_shared(ticket, frame_id)?;
    drop(pixels);
    Ok(())
}
