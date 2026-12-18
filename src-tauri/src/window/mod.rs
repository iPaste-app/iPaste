pub(crate) mod geometry;
mod panel;

use crate::{
    app_locale::{localized_text, DEFAULT_LANGUAGE},
    tray::tray_icon,
    AppState,
};
use geometry::{
    position_clip_viewer_window, position_window_centered_on_monitor, CLIP_VIEWER_WINDOW_GEOMETRY,
    SETTINGS_WINDOW_GEOMETRY,
};
use panel::current_main_window_activation;
pub(crate) use panel::{hide_main_window, show_main_window};
use std::{thread, time::Duration};
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const MAIN_WINDOW: &str = "main";
pub(crate) const SETTINGS_WINDOW: &str = "settings";
pub(crate) const CLIP_VIEWER_WINDOW_PREFIX: &str = "clip-viewer-";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MainWindowActivation {
    Activate,
    PreserveCurrentApp,
}

pub(crate) fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    #[cfg(target_os = "windows")]
    if window.label() == SETTINGS_WINDOW {
        if let WindowEvent::Focused(focused) = event {
            // Elevate only while focused; do not change the viewer's pin preference.
            let _ = window
                .set_always_on_top(*focused && settings_has_pinned_viewer(window.app_handle()));
        }
    }
    if window.label() == MAIN_WINDOW {
        if let WindowEvent::Focused(false) = event {
            if current_main_window_activation(window.app_handle())
                == MainWindowActivation::PreserveCurrentApp
            {
                return;
            }

            let window = window.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(180));
                let app = window.app_handle();
                let is_dragging = app
                    .try_state::<AppState>()
                    .and_then(|state| {
                        state
                            .is_dragging_main_window
                            .lock()
                            .ok()
                            .map(|value| *value)
                    })
                    .unwrap_or(false);

                if is_dragging || window.is_focused().unwrap_or(false) {
                    return;
                }

                let _ = hide_main_window(app);
            });
        }
    }
}

#[cfg(target_os = "windows")]
fn settings_has_pinned_viewer(app: &tauri::AppHandle) -> bool {
    app.webview_windows().values().any(|window| {
        window.label().starts_with(CLIP_VIEWER_WINDOW_PREFIX)
            && window.is_visible().unwrap_or(false)
            && window.is_always_on_top().unwrap_or(false)
    })
}

pub(crate) fn show_settings_window(
    app: &tauri::AppHandle,
    tab: Option<&str>,
) -> Result<(), String> {
    let tab = tab.filter(|tab| *tab != "ocr" || cfg!(target_os = "windows"));
    if let Some(tab) = tab {
        *app.state::<AppState>()
            .settings_target
            .lock()
            .map_err(|error| error.to_string())? = Some(tab.to_string());
    }
    let language = app
        .try_state::<AppState>()
        .and_then(|state| state.store.settings().ok())
        .map(|settings| settings.language)
        .unwrap_or_else(|| DEFAULT_LANGUAGE.to_string());
    let main_monitor = app.get_webview_window(MAIN_WINDOW).and_then(|window| {
        window
            .current_monitor()
            .ok()
            .flatten()
            .or_else(|| window.primary_monitor().ok().flatten())
    });
    let _ = hide_main_window(app);
    let window = if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        window
    } else {
        WebviewWindowBuilder::new(
            app,
            SETTINGS_WINDOW,
            WebviewUrl::App(match tab {
                Some("ocr") => "index.html?window=settings&tab=ocr".into(),
                Some("shortcuts" | "document-shortcut") => {
                    "index.html?window=settings&tab=shortcuts".into()
                }
                _ => "index.html?window=settings".into(),
            }),
        )
        .title(localized_text(&language, "settings_title"))
        .inner_size(
            SETTINGS_WINDOW_GEOMETRY.width,
            SETTINGS_WINDOW_GEOMETRY.height,
        )
        .min_inner_size(
            SETTINGS_WINDOW_GEOMETRY.min_width,
            SETTINGS_WINDOW_GEOMETRY.min_height,
        )
        .resizable(true)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())?
    };

    if let Some(icon) = tray_icon() {
        window.set_icon(icon).map_err(|error| error.to_string())?;
    }

    if let Some(monitor) = &main_monitor {
        position_window_centered_on_monitor(&window, monitor, SETTINGS_WINDOW_GEOMETRY)?;
    } else {
        window.center().map_err(|error| error.to_string())?;
    }
    #[cfg(target_os = "windows")]
    window
        .set_always_on_top(settings_has_pinned_viewer(app))
        .map_err(|error| error.to_string())?;
    window.show().map_err(|error| error.to_string())?;
    if let Some(monitor) = &main_monitor {
        position_window_centered_on_monitor(&window, monitor, SETTINGS_WINDOW_GEOMETRY)?;
    }
    window.set_focus().map_err(|error| error.to_string())?;
    if tab.is_some() {
        // The pending target also covers an existing window whose listener is still starting.
        let _ = window.emit("ipaste://settings-navigation", ());
    }
    Ok(())
}

pub(crate) fn show_clip_viewer_window(
    app: &tauri::AppHandle,
    label: String,
    title: String,
) -> Result<(), String> {
    if !label.starts_with(CLIP_VIEWER_WINDOW_PREFIX) {
        return Err("无效的放大窗口标签".to_string());
    }

    let url = format!("index.html?window=clip-viewer&label={label}");
    let window = if let Some(window) = app.get_webview_window(&label) {
        window
    } else {
        WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
            .title(title)
            .inner_size(
                CLIP_VIEWER_WINDOW_GEOMETRY.width,
                CLIP_VIEWER_WINDOW_GEOMETRY.height,
            )
            .min_inner_size(
                CLIP_VIEWER_WINDOW_GEOMETRY.min_width,
                CLIP_VIEWER_WINDOW_GEOMETRY.min_height,
            )
            .decorations(false)
            .resizable(true)
            .always_on_top(true)
            .visible(false)
            .build()
            .map_err(|error| error.to_string())?
    };

    position_clip_viewer_window(app, &window)?;
    window
        .set_always_on_top(true)
        .map_err(|error| error.to_string())?;
    window.show().map_err(|error| error.to_string())?;
    position_clip_viewer_window(app, &window)?;
    window.set_focus().map_err(|error| error.to_string())?;
    Ok(())
}
