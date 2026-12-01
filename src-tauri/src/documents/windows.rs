use crate::{position_window_near_cursor, AppState, WindowGeometry};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
const EDITOR: &str = "doc-editor";
const LIBRARY: &str = "doc-library";
const GEOMETRY: WindowGeometry = WindowGeometry {
    width: 430.,
    height: 490.,
    min_width: 350.,
    min_height: 245.,
    max_width: None,
    max_height: None,
};
#[derive(Clone, Serialize, Deserialize, Default)]
pub(crate) struct OpenRequest {
    pub id: Option<String>,
    pub folder: Option<String>,
    pub fresh: bool,
    pub focus: Option<String>,
}
#[derive(Default)]
pub(crate) struct Launcher(Mutex<Option<OpenRequest>>);
#[tauri::command]
pub(crate) async fn doc_open(
    app: tauri::AppHandle,
    library: bool,
    request: Option<OpenRequest>,
) -> Result<(), String> {
    open(&app, library, request)
}
pub(crate) fn open(
    app: &tauri::AppHandle,
    library: bool,
    request: Option<OpenRequest>,
) -> Result<(), String> {
    let launcher = app.state::<Launcher>();
    let mut pending = launcher.0.lock().map_err(super::err)?;
    let label = if library { LIBRARY } else { EDITOR };
    let opening_existing = request.as_ref().is_some_and(|r| r.id.is_some());
    if request.is_some() {
        *pending = request;
    }
    let w = if let Some(w) = app.get_webview_window(label) {
        w
    } else {
        let (width, height) = if library {
            (840., 560.)
        } else {
            (GEOMETRY.width, GEOMETRY.height)
        };
        WebviewWindowBuilder::new(
            app,
            label,
            WebviewUrl::App(format!("index.html?window={label}").into()),
        )
        .title(if library {
            "iPaste · Documents"
        } else {
            "iPaste · Note"
        })
        .inner_size(width, height)
        .min_inner_size(
            if library { 540. } else { GEOMETRY.min_width },
            if library { 320. } else { GEOMETRY.min_height },
        )
        .decorations(library)
        .transparent(!library)
        .shadow(library)
        .always_on_top(!library)
        .visible(false)
        .disable_drag_drop_handler()
        .build()
        .map_err(super::err)?
    };
    drop(pending);
    let cursor_on_other_screen = !library
        && app
            .cursor_position()
            .ok()
            .and_then(|p| {
                let target = crate::monitor_for_point(app, p.x as i32, p.y as i32).ok()?;
                Some(w.current_monitor().ok()??.position() != target.position())
            })
            .unwrap_or(false);
    if !library
        && (opening_existing || cursor_on_other_screen || !w.is_visible().map_err(super::err)?)
    {
        let size = if opening_existing {
            WindowGeometry {
                width: 600.,
                height: 810.,
                ..GEOMETRY
            }
        } else {
            GEOMETRY
        };
        position_window_near_cursor(app, &w, size)?;
    }
    w.unminimize().map_err(super::err)?;
    w.show().map_err(super::err)?;
    w.set_focus().map_err(super::err)?;
    if !library {
        let _ = w.emit("doc-open-request", ());
    }
    Ok(())
}
#[tauri::command]
pub(crate) async fn doc_take_request(
    state: State<'_, Launcher>,
) -> Result<Option<OpenRequest>, String> {
    Ok(state.0.lock().map_err(super::err)?.take())
}
#[tauri::command]
pub(crate) async fn doc_shortcut(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    binding: Option<String>,
) -> Result<String, String> {
    let settings = if let Some(binding) = binding {
        crate::app_shortcuts::update(
            &app,
            &state,
            crate::app_shortcuts::ShortcutTarget::Document,
            binding,
        )?
    } else {
        state.store.settings()?
    };
    Ok(settings.document_shortcut)
}
