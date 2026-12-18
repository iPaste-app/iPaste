//! Platforms without an NSPanel use the regular Tauri window.
use crate::window::MainWindowActivation;

pub(crate) fn start_native_main_panel_drag(_app: &tauri::AppHandle) -> Result<bool, String> {
    Ok(false)
}

pub(crate) fn show_main_window_with_native_panel(
    _app: &tauri::AppHandle,
    _window: &tauri::WebviewWindow,
) -> Result<bool, String> {
    Ok(false)
}

pub(crate) fn restore_main_webview_to_host_window(
    _app: &tauri::AppHandle,
    _window: &tauri::WebviewWindow,
) -> Result<(), String> {
    Ok(())
}

pub(crate) fn hide_native_main_panel(_app: &tauri::AppHandle) -> Result<bool, String> {
    Ok(false)
}

pub(crate) fn is_native_main_panel_visible(_app: &tauri::AppHandle) -> bool {
    false
}

pub(crate) fn hide_main_window_preserving_current_app(
    window: &tauri::WebviewWindow,
) -> Result<(), String> {
    window.hide().map_err(|error| error.to_string())
}

pub(crate) fn configure_main_window_activation(
    _window: &tauri::WebviewWindow,
    _activation: MainWindowActivation,
) {
}
