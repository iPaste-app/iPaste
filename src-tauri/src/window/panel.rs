use super::{
    geometry::{current_main_window_geometry, position_window_near_cursor},
    MainWindowActivation, MAIN_WINDOW,
};
use crate::{
    platform::{
        panel::{
            configure_main_window_activation, hide_main_window_preserving_current_app,
            hide_native_main_panel, is_native_main_panel_visible,
            restore_main_webview_to_host_window, show_main_window_with_native_panel,
        },
        remember_target_app_for_paste,
    },
    AppState,
};
use serde::Serialize;
use tauri::{utils::config::Color, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PanelVisibilityChanged {
    visible: bool,
    preserves_current_app: bool,
    native_panel: bool,
}

pub(crate) fn show_main_window(
    app: &tauri::AppHandle,
    activation: MainWindowActivation,
) -> Result<(), String> {
    remember_target_app_for_paste(app);

    let geometry = current_main_window_geometry(app);

    let window = if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        window
    } else {
        WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::App("index.html".into()))
            .title("iPaste")
            .inner_size(geometry.width, geometry.height)
            .min_inner_size(geometry.min_width, geometry.min_height)
            .max_inner_size(
                geometry.max_width.unwrap_or(10000.0),
                geometry.max_height.unwrap_or(10000.0),
            )
            .decorations(false)
            .transparent(true)
            .resizable(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .focusable(false)
            .focused(false)
            .visible(false)
            .build()
            .map_err(|error| error.to_string())?
    };

    let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
    let _ = window.set_shadow(false);
    let mut native_panel = false;
    if activation == MainWindowActivation::PreserveCurrentApp {
        remember_main_window_activation(app, activation)?;
        let _ = window.set_focusable(true);
        position_window_near_cursor(app, &window, geometry)?;
        match show_main_window_with_native_panel(app, &window) {
            Ok(shown) => native_panel = shown,
            Err(error) => {
                eprintln!("failed to show native main panel, falling back to activation: {error}")
            }
        }
    }

    if !native_panel {
        remember_main_window_activation(app, MainWindowActivation::Activate)?;
        restore_main_webview_to_host_window(app, &window)?;
        let _ = window.set_focusable(true);
        configure_main_window_activation(&window, MainWindowActivation::Activate);
        // The native-panel path already positioned the host before trying to show it.
        if activation == MainWindowActivation::Activate {
            position_window_near_cursor(app, &window, geometry)?;
        }
        window.show().map_err(|error| error.to_string())?;
        position_window_near_cursor(app, &window, geometry)?;
        window.set_focus().map_err(|error| error.to_string())?;
    }
    let _ = app.emit(
        "ipaste://panel-visibility-changed",
        PanelVisibilityChanged {
            visible: true,
            preserves_current_app: native_panel,
            native_panel,
        },
    );
    Ok(())
}

pub(crate) fn hide_main_window(app: &tauri::AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_WINDOW)
        .ok_or_else(|| "未找到主面板".to_string())?;
    let activation = current_main_window_activation(app);
    let native_panel =
        activation == MainWindowActivation::PreserveCurrentApp && is_native_main_panel_visible(app);
    let _ = app.emit(
        "ipaste://panel-visibility-changed",
        PanelVisibilityChanged {
            visible: false,
            preserves_current_app: activation == MainWindowActivation::PreserveCurrentApp,
            native_panel,
        },
    );

    let result = if native_panel {
        hide_native_main_panel(app).map(|_| ())
    } else if activation == MainWindowActivation::PreserveCurrentApp {
        hide_main_window_preserving_current_app(&window)
    } else {
        window.hide().map_err(|error| error.to_string())
    };

    let _ = remember_main_window_activation(app, MainWindowActivation::Activate);
    result
}

fn remember_main_window_activation(
    app: &tauri::AppHandle,
    activation: MainWindowActivation,
) -> Result<(), String> {
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };

    let mut current = state
        .main_window_activation
        .lock()
        .map_err(|error| error.to_string())?;
    *current = activation;
    Ok(())
}

pub(super) fn current_main_window_activation(app: &tauri::AppHandle) -> MainWindowActivation {
    app.try_state::<AppState>()
        .and_then(|state| {
            state
                .main_window_activation
                .lock()
                .ok()
                .map(|activation| *activation)
        })
        .unwrap_or(MainWindowActivation::Activate)
}
