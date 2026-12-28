pub(crate) mod clipboard;
mod desktop;
pub(crate) mod host;
pub(crate) use host::Session;
pub(crate) mod live;
pub(crate) mod outputs;
pub(crate) mod pins;

use self::desktop::Rect;
use crate::{
    image_assets,
    platform::{panel::is_native_main_panel_visible, remember_target_app_for_paste},
    window::{hide_main_window, show_main_window, MainWindowActivation},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State, WebviewWindow};

const LABEL: &str = "capture";
const MAX_PIXELS: u64 = 64 * 1024 * 1024;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FrameInfo {
    bounds: Rect,
    monitors: Vec<Rect>,
    #[cfg(windows)]
    monitor_scales: Vec<f64>,
    #[cfg(windows)]
    frame_id: u32,
    #[cfg(windows)]
    window_regions: Vec<desktop::WindowRegions>,
    windows: Vec<Rect>,
    cursor: (i32, i32),
    include_cursor: bool,
    image_size: Option<(u32, u32)>,
}

// Full frames stay in memory and are only available to the active editor.
struct Frame {
    info: FrameInfo,
    pixels: Option<Vec<u8>>,
}

// A delayed retake keeps the editor ticket but replaces the frozen desktop.
#[cfg(windows)]
fn next_frame_id() -> u32 {
    use std::sync::atomic::AtomicU32;
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn err(error: impl ToString) -> String {
    error.to_string()
}

fn check_size(width: u32, height: u32) -> Result<(), String> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > MAX_PIXELS || width > 32767 || height > 32767 {
        return Err("Image exceeds the capture canvas size limit".into());
    }
    Ok(())
}

fn grab(include_cursor: bool) -> Result<Frame, String> {
    #[cfg(windows)]
    let mut layout = desktop::screen_layout()?;
    #[cfg(not(windows))]
    let layout = desktop::layout()?;
    check_size(layout.bounds.width, layout.bounds.height)?;
    #[cfg(windows)]
    let (image, window_regions) = desktop::capture_still(&mut layout, include_cursor)?;
    #[cfg(not(windows))]
    let image = desktop::capture(layout.bounds, include_cursor)?;
    Ok(Frame {
        info: FrameInfo {
            bounds: layout.bounds,
            #[cfg(windows)]
            monitor_scales: desktop::monitor_scales(&layout.monitors)?,
            #[cfg(windows)]
            frame_id: next_frame_id(),
            #[cfg(windows)]
            window_regions,
            monitors: layout.monitors,
            windows: layout.windows,
            cursor: layout.cursor,
            include_cursor,
            image_size: None,
        },
        pixels: Some(image.into_raw()),
    })
}

fn decode_image(data_url: &str) -> Result<Vec<u8>, String> {
    let (_, bytes) = data_url
        .split_once(";base64,")
        .filter(|(mime, _)| mime.starts_with("data:image/"))
        .ok_or("Invalid capture image")?;
    if bytes.len() > 192 * 1024 * 1024 {
        return Err("Image data too large".into());
    }
    let image = STANDARD.decode(bytes).map_err(err)?;
    let (_, width, height) = image_assets::encoded_image_info(&image)?;
    check_size(width, height)?;
    Ok(image)
}

// Editing a history item must not request permission to read the screen.
fn history_frame(app: &AppHandle, data: &str) -> Result<Frame, String> {
    let bytes = decode_image(data)?;
    let image = image_assets::decode(&bytes)?.into_rgba8();
    let cursor = app.cursor_position().map_err(err)?;
    let monitor = app
        .monitor_from_point(cursor.x, cursor.y)
        .map_err(err)?
        .or(app.primary_monitor().map_err(err)?)
        .ok_or("Display unavailable")?;
    let bounds = Rect {
        x: monitor.position().x,
        y: monitor.position().y,
        width: monitor.size().width,
        height: monitor.size().height,
    };
    Ok(Frame {
        info: FrameInfo {
            bounds,
            monitors: vec![bounds],
            #[cfg(windows)]
            monitor_scales: vec![monitor.scale_factor()],
            #[cfg(windows)]
            frame_id: next_frame_id(),
            #[cfg(windows)]
            window_regions: vec![],
            windows: vec![],
            cursor: (cursor.x as i32, cursor.y as i32),
            include_cursor: false,
            image_size: Some(image.dimensions()),
        },
        pixels: Some(image.into_raw()),
    })
}

#[cfg(windows)]
fn position(window: &WebviewWindow, info: &FrameInfo) -> Result<(), String> {
    desktop::position_overlay(window.hwnd().map_err(err)?.0, info.bounds)
}

#[cfg(not(windows))]
fn position(window: &WebviewWindow, info: &FrameInfo) -> Result<(), String> {
    use tauri::{PhysicalPosition, PhysicalSize};
    let bounds = info.bounds;
    #[cfg(target_os = "macos")]
    if info.image_size.is_none() {
        // macOS stitches displays on the primary monitor's coordinate grid, not
        // the scale of the monitor the new webview happens to be created on.
        let scale = desktop::coordinate_scale()?;
        let origin = PhysicalPosition::new(bounds.x, bounds.y).to_logical::<f64>(scale);
        let size = PhysicalSize::new(bounds.width, bounds.height).to_logical::<f64>(scale);
        window.set_position(origin).map_err(err)?;
        return window.set_size(size).map_err(err);
    }
    window
        .set_position(PhysicalPosition::new(bounds.x, bounds.y))
        .map_err(err)?;
    window
        .set_size(PhysicalSize::new(bounds.width, bounds.height))
        .map_err(err)
}

async fn open(app: AppHandle, image: Option<String>, started: Instant) -> Result<(), String> {
    let session = app.state::<Session>();
    if session.opening.swap(true, Ordering::AcqRel) {
        host::trace(started, "launch already in progress");
        return Ok(());
    }
    #[cfg(windows)]
    let startup = image.is_none().then(host::activation::Startup::listen);
    let handle = app.clone();
    let panel_visible = handle
        .get_webview_window("main")
        .is_some_and(|panel| panel.is_visible().unwrap_or(false))
        || is_native_main_panel_visible(&handle);
    let result = tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        handle.state::<Session>().wait_for_handoff(&handle)?;
        if handle.state::<Session>().active() {
            host::trace(started, "existing session");
            if let Some(existing) = handle.get_webview_window(LABEL) {
                if existing.is_visible().unwrap_or(false) {
                    let _ = existing.set_focus();
                }
            }
            return Ok(None);
        }
        remember_target_app_for_paste(&handle);
        if panel_visible {
            hide_main_window(&handle)?;
        }
        let frame = if let Some(data) = image {
            history_frame(&handle, &data)?
        } else {
            // Allow the compositor to retire the app center before freezing the screen.
            if panel_visible {
                std::thread::sleep(Duration::from_millis(55));
            }
            #[cfg(windows)]
            if startup.as_ref().is_some_and(|s| s.cancelled()) {
                host::trace(started, "cancelled before grab");
                return Ok(None);
            }
            host::trace(started, "reading desktop");
            grab(false)?
        };
        #[cfg(windows)]
        if startup.as_ref().is_some_and(|s| s.cancelled()) {
            host::trace(started, "cancelled during grab");
            return Ok(None);
        }
        host::publish(
            &handle,
            frame,
            started,
            #[cfg(windows)]
            startup,
        )
        .map(Some)
    })
    .await;
    let result = match result.map_err(err).and_then(|opened| opened) {
        Ok(Some(pending)) => pending.wait().await,
        Ok(None) => Ok(()),
        Err(error) => Err(error),
    };
    session.opening.store(false, Ordering::Release);
    if result.is_err() && panel_visible {
        let _ = show_main_window(&app, MainWindowActivation::Activate);
    }
    result
}

pub(crate) fn launch(app: AppHandle) {
    let started = Instant::now();
    host::trace(started, "launch received");
    tauri::async_runtime::spawn(async move {
        if let Err(error) = open(app, None, started).await {
            rfd::AsyncMessageDialog::new()
                .set_title("iPaste")
                .set_description(error)
                .set_level(rfd::MessageLevel::Error)
                .show()
                .await;
        }
    });
}

#[tauri::command]
pub(crate) async fn start_capture(app: AppHandle) -> Result<(), String> {
    open(app, None, Instant::now()).await
}

#[tauri::command]
pub(crate) async fn edit_capture_image(app: AppHandle, data_url: String) -> Result<(), String> {
    open(app, Some(data_url), Instant::now()).await
}

fn require_host(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == LABEL {
        Ok(())
    } else {
        Err("Not the active capture window".into())
    }
}

// The prewarmed page may check for work but cannot record or edit until
// an explicit capture has populated its slot.
fn require_editor(window: &WebviewWindow) -> Result<(), String> {
    require_host(window)?;
    if !window.state::<Session>().active() {
        return Err("No active capture".into());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn restore_capture(
    window: WebviewWindow,
    session: State<'_, Session>,
) -> Result<(), String> {
    require_editor(&window)?;
    let info = session.info()?;
    window.hide().map_err(err)?;
    if let Err(error) = position(&window, &info) {
        let _ = window.show();
        return Err(error);
    }
    // The editor will show the window once the stitched bitmap is mounted.
    Ok(())
}

#[tauri::command]
pub(crate) async fn retake_capture(
    window: WebviewWindow,
    session: State<'_, Session>,
    ticket: u32,
    delay: u32,
    cursor: bool,
) -> Result<FrameInfo, String> {
    require_editor(&window)?;
    session.check(ticket)?;
    window.hide().map_err(err)?;
    tokio::time::sleep(Duration::from_millis(u64::from(delay.min(10)) * 1000 + 75)).await;
    session.check(ticket)?;
    if window.app_handle().get_webview_window(LABEL).is_none() {
        return Err("Capture cancelled".into());
    }
    let frame = tauri::async_runtime::spawn_blocking(move || grab(cursor))
        .await
        .map_err(err)??;
    session.check(ticket)?;
    let info = frame.info.clone();
    position(&window, &info)?;
    session.replace(ticket, frame)?;
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_or_unrenderable_sizes_before_capturing() {
        assert!(check_size(0, 120).is_err());
        assert!(check_size(40000, 50).is_err());
        assert!(check_size(u32::MAX, u32::MAX).is_err());
        assert!(check_size(7680, 4320).is_ok());
    }
}
