use crate::{
    window::geometry::{monitor_for_point, position_window_near_cursor, WindowGeometry},
    AppState,
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[cfg(target_os = "windows")]
mod dock;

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
pub(crate) struct Launcher {
    pending: Mutex<Option<OpenRequest>>,
    library_creation: Mutex<()>,
}

fn library_window(app: &tauri::AppHandle) -> Result<tauri::WebviewWindow, String> {
    let launcher = app.state::<Launcher>();
    let _creating = launcher.library_creation.lock().map_err(super::err)?;
    if let Some(window) = app.get_webview_window(LIBRARY) {
        return Ok(window);
    }
    WebviewWindowBuilder::new(
        app,
        LIBRARY,
        WebviewUrl::App("index.html?window=doc-library".into()),
    )
    .title("iPaste · Documents")
    .inner_size(840., 560.)
    .min_inner_size(540., 320.)
    .visible(false)
    .focused(false)
    .disable_drag_drop_handler()
    .build()
    .map_err(super::err)
}

#[tauri::command]
pub(crate) fn doc_set_docked(window: tauri::WebviewWindow, docked: bool) -> Result<(), String> {
    if window.label() != EDITOR {
        return Err("Only the document editor can dock".into());
    }

    // Tao rebuilds the extended styles when resizability changes. Apply the tool
    // style last on collapse, and remove it before restoring the editor frame.
    #[cfg(target_os = "windows")]
    if !docked {
        dock::set_tool_window(&window, false)?;
    }
    window.set_resizable(!docked).map_err(super::err)?;
    #[cfg(target_os = "windows")]
    if docked {
        dock::set_tool_window(&window, true)?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn doc_prepare_library(app: tauri::AppHandle) -> Result<(), String> {
    library_window(&app).map(|_| ())
}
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
    if library {
        let window = library_window(app)?;
        window.unminimize().map_err(super::err)?;
        window.show().map_err(super::err)?;
        return window.set_focus().map_err(super::err);
    }
    let launcher = app.state::<Launcher>();
    let mut pending = launcher.pending.lock().map_err(super::err)?;
    let label = EDITOR;
    let opening_existing = request.as_ref().is_some_and(|r| r.id.is_some());
    if request.is_some() {
        *pending = request;
    }
    let w = if let Some(w) = app.get_webview_window(label) {
        w
    } else {
        WebviewWindowBuilder::new(
            app,
            label,
            WebviewUrl::App(format!("index.html?window={label}").into()),
        )
        .title("iPaste · Note")
        .inner_size(GEOMETRY.width, GEOMETRY.height)
        .min_inner_size(GEOMETRY.min_width, GEOMETRY.min_height)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .visible(false)
        .disable_drag_drop_handler()
        .build()
        .map_err(super::err)?
    };
    drop(pending);
    let cursor_on_other_screen = app
        .cursor_position()
        .ok()
        .and_then(|p| {
            let target = monitor_for_point(&w, p.x as i32, p.y as i32).ok()?;
            Some(w.current_monitor().ok()??.position() != target.position())
        })
        .unwrap_or(false);
    if opening_existing || cursor_on_other_screen || !w.is_visible().map_err(super::err)? {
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
    let _ = w.emit("doc-open-request", ());
    Ok(())
}
#[tauri::command]
pub(crate) async fn doc_take_request(
    state: State<'_, Launcher>,
) -> Result<Option<OpenRequest>, String> {
    Ok(state.pending.lock().map_err(super::err)?.take())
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
