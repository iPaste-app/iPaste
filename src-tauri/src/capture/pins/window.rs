use super::{remove_pin, PREFIX};
use crate::capture::{err, host::local_navigation};
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
#[cfg(windows)]
use {super::Pins, tauri::Manager};

fn build(app: AppHandle) -> Result<WebviewWindow, String> {
    let label = format!("{PREFIX}{}", uuid::Uuid::new_v4());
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
    .on_navigation(local_navigation(&app))
    .build()
    .map_err(err)?;
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        crate::capture::desktop::configure_overlay(hwnd.0);
    }
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            remove_pin(&app, &label);
        }
    });
    Ok(window)
}

async fn create(app: &AppHandle) -> Result<WebviewWindow, String> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || build(app))
        .await
        .map_err(err)?
}

// Prepare at most one empty renderer, only once there is a selection. No
// pixels, tray entry or interaction state exist until the user actually pins.
#[cfg(windows)]
#[tauri::command]
pub(crate) async fn prepare_capture_pin(window: WebviewWindow) -> Result<(), String> {
    crate::capture::require_editor(&window)?;
    let app = window.app_handle().clone();
    let label = {
        let pins = app.state::<Pins>();
        let mut spare = pins.spare.lock().await;
        if spare
            .as_deref()
            .is_some_and(|label| app.get_webview_window(label).is_some())
        {
            return Ok(());
        }
        let label = create(&app).await?.label().to_owned();
        *spare = Some(label.clone());
        label
    };
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(90)).await;
        {
            let pins = app.state::<Pins>();
            let mut spare = pins.spare.lock().await;
            if spare.as_ref() != Some(&label) {
                return;
            }
            *spare = None;
        }
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.destroy();
        }
    });
    Ok(())
}

pub(super) async fn acquire(app: &AppHandle) -> Result<(WebviewWindow, bool), String> {
    #[cfg(windows)]
    if let Some(label) = app.state::<Pins>().spare.lock().await.take() {
        if let Some(window) = app.get_webview_window(&label) {
            return Ok((window, true));
        }
    }
    Ok((create(app).await?, false))
}
