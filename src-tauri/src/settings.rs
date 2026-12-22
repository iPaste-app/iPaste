use crate::models::AppSettings;
use serde::Serialize;
use tauri::Emitter;
use tauri_plugin_global_shortcut::Shortcut;

pub(crate) const DEFAULT_SHORTCUT: &str = "CommandOrControl+Shift+V";
pub(crate) const DEFAULT_DOCUMENT_SHORTCUT: &str = "CommandOrControl+Alt+N";
pub(crate) const DEFAULT_APP_CENTER_SHORTCUT: &str = "CommandOrControl+Shift+A";
pub(crate) const DEFAULT_AUTHENTICATOR_SHORTCUT: &str = "CommandOrControl+Alt+A";
pub(crate) const DEFAULT_CAPTURE_SHORTCUT: &str = "Alt+S";
pub(crate) const FALLBACK_APP_CENTER_SHORTCUT: &str = "CommandOrControl+Alt+Shift+A";
pub(crate) const DEFAULT_OCR_MODE: &str = "fast";
pub(crate) const DEFAULT_RETENTION_DAYS: i64 = 30;
pub(crate) const RETENTION_OPTIONS: [i64; 4] = [7, 14, 30, 90];
pub(crate) const DEFAULT_APPEND_COPY_TIMEOUT_MINUTES: i64 = 1;
pub(crate) const APPEND_COPY_TIMEOUT_OPTIONS: [i64; 4] = [1, 3, 5, 10];
pub(crate) const DEFAULT_PANEL_OPEN_BEHAVIOR: &str = "history";
pub(crate) const DEFAULT_PANEL_LAYOUT: &str = "top";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsChanged {
    settings: AppSettings,
}

pub(crate) fn emit_settings_changed(app: &tauri::AppHandle, settings: &AppSettings) {
    let _ = app.emit(
        "ipaste://settings-changed",
        SettingsChanged {
            settings: settings.clone(),
        },
    );
}

pub(crate) fn shortcut_matches(shortcut: &Shortcut, shortcut_spec: &str) -> bool {
    shortcut_spec
        .parse::<Shortcut>()
        .map(|expected| shortcut.id() == expected.id())
        .unwrap_or(false)
}

pub(crate) fn ensure_shortcuts_differ(
    panel_shortcut: &str,
    app_center_shortcut: &str,
) -> Result<(), String> {
    if panel_shortcut.is_empty() || app_center_shortcut.is_empty() {
        return Ok(());
    }
    let panel = panel_shortcut
        .parse::<Shortcut>()
        .map_err(|error| error.to_string())?;
    let app_center = app_center_shortcut
        .parse::<Shortcut>()
        .map_err(|error| error.to_string())?;
    if panel.id() == app_center.id() {
        return Err("主面板快捷键与应用中心快捷键不能相同。".to_string());
    }
    Ok(())
}

pub(crate) fn clean_shortcut(shortcut: String) -> Result<String, String> {
    let shortcut = shortcut.split_whitespace().collect::<String>();
    if shortcut.is_empty() {
        return Ok(shortcut);
    }

    let parsed = shortcut
        .parse::<Shortcut>()
        .map_err(|_| "快捷键格式无效，请同时按下修饰键和一个按键".to_string())?;
    if parsed.mods.is_empty() {
        return Err("快捷键需要包含 Ctrl、Cmd、Alt 或 Shift 等修饰键".to_string());
    }

    Ok(shortcut)
}

pub(crate) fn clean_retention_days(days: i64) -> Result<i64, String> {
    if RETENTION_OPTIONS.contains(&days) {
        Ok(days)
    } else {
        Err("请选择有效的数据保留时长".to_string())
    }
}

pub(crate) fn clean_append_copy_timeout_minutes(minutes: i64) -> Result<i64, String> {
    if APPEND_COPY_TIMEOUT_OPTIONS.contains(&minutes) {
        Ok(minutes)
    } else {
        Err("请选择有效的追加复制自动关闭时间".to_string())
    }
}

pub(crate) fn clean_panel_open_behavior(behavior: String) -> Result<String, String> {
    let behavior = behavior.trim();
    if behavior == "history" || behavior == "last_selected" {
        Ok(behavior.to_string())
    } else {
        Err("请选择有效的主窗口默认激活状态".to_string())
    }
}

pub(crate) fn clean_panel_layout(layout: String) -> Result<String, String> {
    let layout = layout.trim();
    if layout == "top" || layout == "side" {
        Ok(layout.to_string())
    } else {
        Err("请选择有效的主窗口布局".to_string())
    }
}

pub(crate) fn clean_ocr_mode(mode: String) -> Result<String, String> {
    let mode = mode.trim();
    if mode == "fast" || mode == "best" {
        Ok(mode.to_string())
    } else {
        Err("请选择有效的图片 OCR 模式".to_string())
    }
}
