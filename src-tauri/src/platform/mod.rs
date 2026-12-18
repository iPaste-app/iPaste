use crate::AppState;
use std::{thread, time::Duration};
use tauri::Manager;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::panel;
#[cfg(not(target_os = "macos"))]
#[path = "fallback.rs"]
pub(crate) mod panel;

#[cfg(target_os = "linux")]
pub(crate) use crate::linux::is_wayland_session;

#[cfg(not(target_os = "linux"))]
pub(crate) fn is_wayland_session() -> bool {
    false
}

#[cfg(target_os = "macos")]
use macos::{activate_app_for_paste, frontmost_external_app_bundle_id};

#[cfg(not(target_os = "macos"))]
fn frontmost_external_app_bundle_id(_app: &tauri::AppHandle) -> Option<String> {
    None
}

pub(crate) fn remember_target_app_for_paste(app: &tauri::AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };

    if let Some(bundle_id) = frontmost_external_app_bundle_id(app) {
        if let Ok(mut target) = state.target_app_bundle_id.lock() {
            *target = Some(bundle_id);
        }
    }
}

pub(crate) fn prepare_target_for_paste(
    _app: &tauri::AppHandle,
    _target_app_bundle_id: Option<String>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if let Some(bundle_id) = _target_app_bundle_id {
            activate_app_for_paste(_app, &bundle_id)?;
            return Ok(());
        }
    }

    thread::sleep(Duration::from_millis(180));
    Ok(())
}
