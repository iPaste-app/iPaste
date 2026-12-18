use crate::{file_clipboard, file_preview, AppState};

#[tauri::command]
pub(crate) async fn file_reference_size(path: String) -> Result<u64, String> {
    tokio::task::spawn_blocking(move || file_clipboard::file_size(&path))
        .await
        .map_err(|_| file_clipboard::FILE_UNAVAILABLE.to_string())?
}

#[tauri::command]
pub(crate) async fn file_reference_preview(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<file_preview::FilePreview, String> {
    static WORKERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let store = state.store.clone();
    let permit = WORKERS.acquire().await.map_err(|error| error.to_string())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        store.file_reference_preview(&path)
    })
    .await
    .map_err(|_| file_clipboard::FILE_UNAVAILABLE.to_string())?
}

#[tauri::command]
pub(crate) async fn image_thumbnail(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<String, String> {
    // Bound decoding memory even when many cards become visible together.
    static WORKERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let store = state.store.clone();
    let permit = WORKERS.acquire().await.map_err(|error| error.to_string())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        store.image_thumbnail(&path)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) fn read_clip_image_data_url(
    state: tauri::State<'_, AppState>,
    image_path: String,
) -> Result<String, String> {
    state.store.read_clip_image_data_url(image_path)
}
