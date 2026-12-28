use crate::{
    app_locale::localized_text,
    app_shortcuts,
    clipboard::privacy::PrivacyRules,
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
pub(crate) fn get_privacy_rules(state: tauri::State<'_, AppState>) -> Result<PrivacyRules, String> {
    state
        .clipboard
        .privacy
        .read()
        .map(|rules| rules.clone())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn update_privacy_rules(
    state: tauri::State<'_, AppState>,
    rules: PrivacyRules,
) -> Result<PrivacyRules, String> {
    let rules = rules.validated()?;
    let store = state.store.clone();
    let clipboard = state.clipboard.clone();
    tokio::task::spawn_blocking(move || {
        let mut current = clipboard.privacy.write().map_err(|e| e.to_string())?;
        store.save_privacy_rules(&rules)?;
        *current = rules.clone();
        Ok(rules)
    })
    .await
    .map_err(|e| e.to_string())?
}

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

#[cfg(target_os = "macos")]
#[tauri::command]
pub(crate) fn update_dock_icon(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    visible: bool,
) -> Result<AppSettings, String> {
    let previous = state.store.settings()?;
    if previous.show_dock_icon == visible {
        return Ok(previous);
    }

    let settings = state.store.update_dock_icon(visible)?;
    let policy = if visible {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    };
    let focused_settings = app
        .get_webview_window(SETTINGS_WINDOW)
        .filter(|window| !visible && window.is_focused().unwrap_or(false));
    if let Err(error) = app.set_activation_policy(policy) {
        state.store.update_dock_icon(previous.show_dock_icon)?;
        return Err(error.to_string());
    }
    if let Some(window) = focused_settings {
        tauri::async_runtime::spawn(restore_settings_focus(window));
    }
    emit_settings_changed(&app, &settings);
    Ok(settings)
}

#[cfg(target_os = "macos")]
async fn restore_settings_focus(window: tauri::WebviewWindow) {
    // AppKit deactivates the app when the Dock icon disappears and may ignore
    // the first focus request while that transition is still in progress.
    for delay_ms in [32, 80] {
        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
        if !window.is_visible().unwrap_or(false) || window.is_focused().unwrap_or(true) {
            break;
        }
        let _ = window.set_focus();
    }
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
