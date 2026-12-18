use crate::{
    clipboard::{access, append, paste_to_previous_app, record_capture, update_listening},
    platform::is_wayland_session,
    AppState,
};

#[tauri::command]
pub(crate) async fn copy_clip(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    clip_type: String,
    text: String,
) -> Result<(), String> {
    let _operation = access::lock_command().await;
    if let Some(item) = state.clipboard.write_clip(&clip_type, text).await? {
        record_capture(&app, &state.store, item)?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn apply_clip(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: String,
    clip_type: String,
    text: String,
) -> Result<(), String> {
    let target_app_bundle_id = state.paste_target()?;
    let _operation = access::lock_command().await;
    let captured = state.clipboard.write_clip(&clip_type, text).await?;
    // A failed paste must not refresh history or count towards the star prompt.
    paste_to_previous_app(&app, target_app_bundle_id)?;
    if let Some(item) = captured {
        record_capture(&app, &state.store, item)?;
    } else {
        state.store.touch_clip(&id)?;
    }
    if !is_wayland_session() {
        if let Err(error) = state.store.record_successful_paste() {
            eprintln!("failed to record Star prompt paste count: {error}");
        }
    }

    Ok(())
}

#[tauri::command]
pub(crate) async fn copy_text_ephemeral(
    state: tauri::State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let _operation = access::lock_command().await;
    state.clipboard.write_ephemeral(text)
}

#[tauri::command]
pub(crate) async fn apply_text_ephemeral(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    text: String,
) -> Result<(), String> {
    let _operation = access::lock_command().await;
    state.clipboard.write_ephemeral(text)?;
    paste_to_previous_app(&app, state.paste_target()?)
}

#[tauri::command]
pub(crate) fn set_listening(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    update_listening(&app, &state, |_| enabled)
}

#[tauri::command]
pub(crate) fn set_append_copy_enabled(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    enabled: bool,
) -> Result<bool, String> {
    append::set_enabled(&app, &state, enabled)
}
