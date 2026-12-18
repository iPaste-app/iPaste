use crate::{
    platform::panel::start_native_main_panel_drag,
    window::{
        hide_main_window, show_clip_viewer_window, show_main_window, show_settings_window,
        MainWindowActivation, CLIP_VIEWER_WINDOW_PREFIX, SETTINGS_WINDOW,
    },
    AppState,
};
#[cfg(target_os = "macos")]
use std::process::Command;
use tauri::Manager;

#[tauri::command]
pub(crate) fn show_panel(app: tauri::AppHandle) -> Result<(), String> {
    show_main_window(&app, MainWindowActivation::Activate)
}

#[tauri::command]
pub(crate) async fn show_settings(
    app: tauri::AppHandle,
    tab: Option<String>,
) -> Result<(), String> {
    if tab
        .as_deref()
        .is_some_and(|tab| !matches!(tab, "ocr" | "shortcuts" | "document-shortcut"))
    {
        return Err("不支持的设置页面".to_string());
    }
    show_settings_window(&app, tab.as_deref())
}

#[tauri::command]
pub(crate) fn take_settings_target(
    state: tauri::State<'_, AppState>,
) -> Result<Option<String>, String> {
    Ok(state
        .settings_target
        .lock()
        .map_err(|error| error.to_string())?
        .take())
}

#[tauri::command]
pub(crate) async fn open_clip_viewer(
    app: tauri::AppHandle,
    label: String,
    title: String,
) -> Result<(), String> {
    show_clip_viewer_window(&app, label, title)
}

#[tauri::command]
pub(crate) fn close_clip_viewer(app: tauri::AppHandle, label: String) -> Result<(), String> {
    if !label.starts_with(CLIP_VIEWER_WINDOW_PREFIX) {
        return Err("无效的放大窗口标签".to_string());
    }

    let window = app
        .get_webview_window(&label)
        .ok_or_else(|| "未找到放大窗口".to_string())?;
    window.destroy().map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn hide_panel(app: tauri::AppHandle) -> Result<(), String> {
    hide_main_window(&app)
}

#[tauri::command]
pub(crate) fn hide_settings(app: tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(SETTINGS_WINDOW)
        .ok_or_else(|| "未找到设置窗口".to_string())?;
    window.hide().map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn set_main_window_dragging(
    state: tauri::State<'_, AppState>,
    dragging: bool,
) -> Result<(), String> {
    let mut is_dragging = state
        .is_dragging_main_window
        .lock()
        .map_err(|error| error.to_string())?;
    *is_dragging = dragging;
    Ok(())
}

#[tauri::command]
pub(crate) fn start_main_window_drag(app: tauri::AppHandle) -> Result<bool, String> {
    start_native_main_panel_drag(&app)
}

#[tauri::command]
pub(crate) fn open_accessibility_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
            .spawn()
            .map_err(|error| error.to_string())?;
    }

    Ok(())
}
