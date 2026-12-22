use super::require_editor;
use crate::{storage::CLIPBOARD_TOO_LARGE, AppState};
use tauri::{ipc::Response, Manager, WebviewWindow};
use tokio::sync::Semaphore;

#[tauri::command]
pub(crate) async fn capture_clipboard_images(
    window: WebviewWindow,
    limit: u32,
) -> Result<Vec<String>, String> {
    require_editor(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        require_editor(&window)?;
        let ids = window
            .state::<AppState>()
            .store
            .capture_clipboard_images(limit)
            .map_err(|_| "Clipboard history unavailable")?;
        require_editor(&window)?;
        Ok(ids)
    })
    .await
    .map_err(|_| "Clipboard history unavailable")?
}

#[tauri::command]
pub(crate) async fn capture_clipboard_image(
    window: WebviewWindow,
    limit: u32,
    id: String,
    thumbnail: bool,
    max_bytes: Option<u64>,
) -> Result<Response, String> {
    // Also bound native work across popover close/reopen and range changes.
    static WORKERS: Semaphore = Semaphore::const_new(2);
    require_editor(&window)?;
    let permit = WORKERS.acquire().await.map_err(|_| "Capture cancelled")?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        require_editor(&window)?;
        let bytes = window
            .state::<AppState>()
            .store
            .capture_clipboard_image(limit, &id, thumbnail, max_bytes.unwrap_or_default())
            .map_err(|error| {
                if error == CLIPBOARD_TOO_LARGE {
                    CLIPBOARD_TOO_LARGE
                } else {
                    "Clipboard image unavailable"
                }
            })?;
        require_editor(&window)?;
        Ok(Response::new(bytes))
    })
    .await
    .map_err(|_| "Clipboard image unavailable")?
}
