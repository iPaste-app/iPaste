#[cfg(target_os = "macos")]
use crate::ocr::{emit_ocr_install_progress, macos_ocr_install_status, recognize_image_text_macos};
use crate::{
    models::AppSettings,
    ocr::{ImageOcrError, ImageOcrResult, OcrInstallStatus},
    settings::emit_settings_changed,
    AppState,
};
#[cfg(target_os = "windows")]
use crate::{
    ocr::{
        install_assets, lock_assets, ocr_install_status, recognize_image_text_inner, remove_assets,
    },
    settings::clean_ocr_mode,
};
use tauri::Manager;

#[tauri::command]
pub(crate) async fn update_ocr_mode(
    app: tauri::AppHandle,
    mode: String,
) -> Result<AppSettings, String> {
    tokio::task::spawn_blocking(move || {
        let state = app.state::<AppState>();
        #[cfg(target_os = "windows")]
        let _guard = lock_assets(&state)?;
        #[cfg(target_os = "windows")]
        if !ocr_install_status(&app, &mode)?.installed {
            return Err("请先下载完整的 OCR 模型".to_string());
        }
        let settings = state.store.update_ocr_mode(mode)?;
        #[cfg(target_os = "windows")]
        state.ocr_service.invalidate()?;
        emit_settings_changed(&app, &settings);
        Ok(settings)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn get_ocr_install_status(
    _app: tauri::AppHandle,
    mode: Option<String>,
) -> Result<OcrInstallStatus, String> {
    #[cfg(not(target_os = "windows"))]
    let _ = mode;
    #[cfg(target_os = "macos")]
    {
        return macos_ocr_install_status();
    }

    #[cfg(target_os = "windows")]
    {
        tokio::task::spawn_blocking(move || {
            let mode = match mode {
                Some(mode) => clean_ocr_mode(mode)?,
                None => _app.state::<AppState>().store.settings()?.ocr_mode,
            };
            ocr_install_status(&_app, &mode)
        })
        .await
        .map_err(|error| error.to_string())?
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Err("当前平台暂不支持图片 OCR".to_string())
}

#[tauri::command]
pub(crate) async fn install_ocr_assets(
    _app: tauri::AppHandle,
    _state: tauri::State<'_, AppState>,
    mode: Option<String>,
    activate: Option<bool>,
) -> Result<OcrInstallStatus, String> {
    #[cfg(not(target_os = "windows"))]
    let _ = (mode, activate);
    #[cfg(target_os = "macos")]
    {
        emit_ocr_install_progress(&_app, "fast", "completed", None, 0, 0, 0);
        return macos_ocr_install_status();
    }

    #[cfg(target_os = "windows")]
    {
        let mode = clean_ocr_mode(mode.unwrap_or(_state.store.settings()?.ocr_mode))?;
        tokio::task::spawn_blocking(move || install_assets(&_app, mode, activate.unwrap_or(false)))
            .await
            .map_err(|error| error.to_string())?
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Err("当前平台暂不支持图片 OCR".to_string())
}

#[tauri::command]
pub(crate) async fn remove_ocr_assets(_app: tauri::AppHandle) -> Result<OcrInstallStatus, String> {
    #[cfg(target_os = "macos")]
    {
        return macos_ocr_install_status();
    }

    #[cfg(target_os = "windows")]
    {
        tokio::task::spawn_blocking(move || remove_assets(&_app))
            .await
            .map_err(|error| error.to_string())?
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    Err("当前平台暂不支持图片 OCR".to_string())
}

#[tauri::command]
pub(crate) async fn recognize_image_text(
    _app: tauri::AppHandle,
    _state: tauri::State<'_, AppState>,
    image_path: String,
) -> Result<ImageOcrResult, ImageOcrError> {
    #[cfg(target_os = "macos")]
    {
        return tokio::task::spawn_blocking(move || recognize_image_text_macos(image_path))
            .await
            .map_err(|error| error.to_string())?
            .map_err(ImageOcrError::from);
    }

    #[cfg(target_os = "windows")]
    {
        let mode = _state.store.settings()?.ocr_mode;
        let ocr_service = _state.ocr_service.clone();
        tokio::task::spawn_blocking(move || {
            recognize_image_text_inner(&_app, &ocr_service, &mode, image_path)
        })
        .await
        .map_err(|error| error.to_string())?
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = image_path;
        Err("当前平台暂不支持图片 OCR".to_string().into())
    }
}
