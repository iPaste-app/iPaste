use crate::{
    models::{AppSettings, Category, CategoryItem, ClipItem},
    storage::StarPromptSnapshot,
    AppState,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppSnapshot {
    clips: Vec<ClipItem>,
    has_more_clips: bool,
    clip_total_count: usize,
    categories: Vec<Category>,
    category_items: Vec<CategoryItem>,
    shortcut: String,
    is_listening: bool,
    is_append_copy_enabled: bool,
    settings: AppSettings,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppInfo {
    version: String,
}

#[tauri::command]
pub(crate) fn get_snapshot(state: tauri::State<'_, AppState>) -> Result<AppSnapshot, String> {
    state.store.prune_expired()?;
    let (clip_page, categories, category_items) = state.store.snapshot()?;
    let settings = state.store.settings()?;
    Ok(AppSnapshot {
        clips: clip_page.clips,
        has_more_clips: clip_page.has_more,
        clip_total_count: clip_page.all_count,
        categories,
        category_items,
        shortcut: settings.shortcut.clone(),
        is_listening: state.clipboard.is_listening()?,
        is_append_copy_enabled: state.clipboard.append_copy_enabled()?,
        settings,
    })
}

#[tauri::command]
pub(crate) fn get_app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
pub(crate) fn get_star_prompt_state(
    state: tauri::State<'_, AppState>,
) -> Result<StarPromptSnapshot, String> {
    state.store.star_prompt_snapshot()
}

#[tauri::command]
pub(crate) fn snooze_star_prompt(
    state: tauri::State<'_, AppState>,
) -> Result<StarPromptSnapshot, String> {
    state.store.snooze_star_prompt()
}

#[tauri::command]
pub(crate) fn mark_star_prompt_starred(
    state: tauri::State<'_, AppState>,
) -> Result<StarPromptSnapshot, String> {
    state.store.mark_star_prompt_starred()
}
