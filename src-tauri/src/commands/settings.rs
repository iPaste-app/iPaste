use crate::{
    app_locale::localized_text,
    app_shortcuts,
    models::AppSettings,
    settings::emit_settings_changed,
    window::{
        geometry::{apply_main_window_layout_geometry, MainWindowSize},
        SETTINGS_WINDOW,
    },
    AppState,
};
use tauri::{Emitter, Manager};

#[tauri::command]
pub(crate) async fn get_app_settings(
    state: tauri::State<'_, AppState>,
) -> Result<AppSettings, String> {
    let store = state.store.clone();
    tokio::task::spawn_blocking(move || store.settings())
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) async fn update_settings(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    retention_days: i64,
    confirmed_count: usize,
) -> Result<AppSettings, String> {
    let store = state.store.clone();
    let settings =
        tokio::task::spawn_blocking(move || store.update_settings(retention_days, confirmed_count))
            .await
            .map_err(|error| error.to_string())??;
    let _ = app.emit("ipaste://history-pruned", ());
    emit_settings_changed(&app, &settings);
    Ok(settings)
}

#[tauri::command]
pub(crate) fn update_append_copy_timeout(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    minutes: i64,
) -> Result<AppSettings, String> {
    let settings = state.store.update_append_copy_timeout_minutes(minutes)?;
    emit_settings_changed(&app, &settings);
    Ok(settings)
}

#[tauri::command]
pub(crate) async fn update_shortcut(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    shortcut: String,
) -> Result<AppSettings, String> {
    app_shortcuts::update(&app, &state, app_shortcuts::ShortcutTarget::Panel, shortcut)
}

#[tauri::command]
pub(crate) async fn update_app_center_shortcut(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    shortcut: String,
) -> Result<AppSettings, String> {
    app_shortcuts::update(
        &app,
        &state,
        app_shortcuts::ShortcutTarget::AppCenter,
        shortcut,
    )
}

#[tauri::command]
pub(crate) async fn update_authenticator_shortcut(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    shortcut: String,
) -> Result<AppSettings, String> {
    app_shortcuts::update(
        &app,
        &state,
        app_shortcuts::ShortcutTarget::Authenticator,
        shortcut,
    )
}

#[tauri::command]
pub(crate) async fn update_capture_shortcut(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    shortcut: String,
) -> Result<AppSettings, String> {
    app_shortcuts::update(
        &app,
        &state,
        app_shortcuts::ShortcutTarget::Capture,
        shortcut,
    )
}

#[tauri::command]
pub(crate) async fn set_app_shortcut_enabled(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    enabled: bool,
) -> Result<AppSettings, String> {
    app_shortcuts::set_enabled(&app, &state, enabled)
}

#[tauri::command]
pub(crate) fn update_panel_open_behavior(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    behavior: String,
) -> Result<AppSettings, String> {
    let settings = state.store.update_panel_open_behavior(behavior)?;
    emit_settings_changed(&app, &settings);
    Ok(settings)
}

#[tauri::command]
pub(crate) fn save_main_window_size(
    state: tauri::State<'_, AppState>,
    size: MainWindowSize,
) -> Result<(), String> {
    state.store.save_main_window_size(size)
}

#[tauri::command]
pub(crate) fn update_panel_layout(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    layout: String,
) -> Result<AppSettings, String> {
    let settings = state.store.update_panel_layout(layout)?;
    apply_main_window_layout_geometry(&app)?;
    emit_settings_changed(&app, &settings);
    Ok(settings)
}

#[tauri::command]
pub(crate) fn update_language(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    language: String,
) -> Result<AppSettings, String> {
    let settings = state.store.update_language(language)?;
    state
        .tray
        .apply_language(&state.clipboard, &settings.language);
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.set_title(localized_text(&settings.language, "settings_title"));
    }
    emit_settings_changed(&app, &settings);
    Ok(settings)
}
