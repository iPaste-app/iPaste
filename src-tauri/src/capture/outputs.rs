//! Only final canvas PNGs cross this boundary. OCR and cancelled dialogs never publish an asset.
mod document;

use super::{check_size, err, require_editor};
use crate::{
    clipboard::capture::captured_item_from_encoded_image,
    image_assets,
    ocr::{ImageOcrError, ImageOcrResult},
    AppState,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use tauri::{
    ipc::{InvokeBody, Request},
    Emitter, Manager, WebviewWindow,
};

pub(super) fn png<'a>(
    window: &WebviewWindow,
    request: &'a Request<'_>,
) -> Result<&'a [u8], String> {
    if !super::pins::is_pin(window) {
        require_editor(window)?;
    }
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("Expected a PNG image".into());
    };
    let (format, width, height) = image_assets::encoded_image_info(bytes)?;
    if format != image::ImageFormat::Png {
        return Err("Expected a PNG image".into());
    }
    check_size(width, height)?;
    Ok(bytes)
}

fn target(request: &Request<'_>) -> Result<String, String> {
    request
        .headers()
        .get("x-ipaste-target")
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.is_empty() && v.len() <= 256)
        .map(str::to_owned)
        .ok_or_else(|| "Invalid destination".into())
}

#[tauri::command]
pub(crate) async fn save_capture_png(
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<bool, String> {
    let bytes = png(&window, &request)?;
    let name = chrono::Local::now().format("iPaste-%Y%m%d-%H%M%S.png");
    let file = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_file_name(name.to_string())
        .add_filter("PNG", &["png"])
        .save_file()
        .await;
    let Some(file) = file else { return Ok(false) };
    file.write(bytes).await.map_err(err)?;
    Ok(true)
}

#[tauri::command]
pub(crate) async fn recognize_capture_text(
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<ImageOcrResult, ImageOcrError> {
    let bytes = png(&window, &request)?;
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let app = window.app_handle().clone();
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || crate::ocr::recognize_image_bytes(&app, &bytes))
            .await
            .map_err(err)?
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = bytes;
        Err("OCR_UNSUPPORTED".to_string().into())
    }
}

#[tauri::command]
pub(crate) async fn save_capture_category(
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<(), String> {
    require_editor(&window)?;
    let bytes = png(&window, &request)?.to_vec();
    let id = target(&request)?;
    let name = if id == "new" {
        let encoded = request
            .headers()
            .get("x-ipaste-name")
            .filter(|value| value.len() <= 256)
            .ok_or("Invalid category name")?;
        let utf8 = STANDARD.decode(encoded.as_bytes()).map_err(err)?;
        Some(String::from_utf8(utf8).map_err(err)?)
    } else {
        None
    };
    let store = window.state::<AppState>().store.clone();
    tokio::task::spawn_blocking(move || {
        let image = captured_item_from_encoded_image(bytes)?;
        store.save_category_image(&id, name, image)
    })
    .await
    .map_err(err)??;
    let _ = window.app_handle().emit("ipaste://categories-changed", ());
    Ok(())
}

#[tauri::command]
pub(crate) async fn insert_capture_document(
    window: WebviewWindow,
    request: Request<'_>,
) -> Result<(), String> {
    require_editor(&window)?;
    let bytes = png(&window, &request)?;
    if bytes.len() > 12 * 1024 * 1024 {
        return Err("DOC_IMAGE_SIZE".into());
    }
    let id = target(&request)?;
    let store = window.state::<AppState>().store.clone();
    let bytes = bytes.to_vec();
    let change = tokio::task::spawn_blocking(move || document::insert(&store, &id, &bytes))
        .await
        .map_err(err)??;
    let _ = window.app_handle().emit("documents-changed", change);
    Ok(())
}

#[cfg(test)]
mod tests;
