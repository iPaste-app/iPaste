//! Single-writer sync service. The WebView receives status and categories, never stored secrets.
mod client;
mod credentials;
mod engine;
mod merge;
mod protocol;
mod repository;
mod scheduler;
#[cfg(test)]
mod tests;

use crate::{
    models::{AppSettings, Category, CategoryItem},
    AppState, Store,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

pub(super) use repository::migrate;
pub(super) use scheduler::start;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CloudSettings {
    enabled: bool,
    api_address: String,
    has_api_key: bool,
    workspace_id: Option<String>,
    last_synced_at: Option<String>,
    pending_count: usize,
    status: String,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Probe {
    workspace_id: String,
    local_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Categories {
    categories: Vec<Category>,
    category_items: Vec<CategoryItem>,
}

// Do not pass database errors, URLs, response bodies or user content to the renderer or logs.
#[derive(Debug)]
struct Failure(String);
type Outcome<T> = Result<T, Failure>;
impl From<&str> for Failure {
    fn from(code: &str) -> Self {
        Self(code.into())
    }
}
impl From<String> for Failure {
    fn from(code: String) -> Self {
        if code.len() <= 60 && code.bytes().all(|b| b.is_ascii_uppercase() || b == b'_') {
            Self(code)
        } else {
            Self("SYNC_FAILED".into())
        }
    }
}
impl From<rusqlite::Error> for Failure {
    fn from(_: rusqlite::Error) -> Self {
        Self("DATABASE".into())
    }
}
impl From<serde_json::Error> for Failure {
    fn from(_: serde_json::Error) -> Self {
        Self("INVALID_RESPONSE".into())
    }
}

#[tauri::command]
pub(super) async fn get_cloud_categories(state: State<'_, AppState>) -> Result<Categories, String> {
    let store = state.store.clone();
    tokio::task::spawn_blocking(move || {
        let db = store.connect()?;
        let tx = db.unchecked_transaction().map_err(|_| "DATABASE")?;
        Ok(Categories {
            categories: store.list_categories_with_conn(&tx)?,
            category_items: store.list_category_items_with_conn(&tx)?,
        })
    })
    .await
    .map_err(|_| "SYNC_FAILED")?
}

#[tauri::command]
pub(super) async fn test_cloud_settings(
    state: State<'_, AppState>,
    api_address: String,
    api_key: String,
) -> Result<Probe, String> {
    let store = state.store.clone();
    tokio::task::spawn_blocking(move || {
        let (probe, _, _) = engine::probe(&store, &api_address, &api_key).map_err(|e| e.0)?;
        Ok(probe)
    })
    .await
    .map_err(|_| "SYNC_FAILED")?
}

#[tauri::command]
pub(super) async fn update_cloud_settings(
    app: AppHandle,
    api_address: String,
    api_key: String,
    workspace_id: String,
    confirm_merge: bool,
) -> Result<AppSettings, String> {
    if !confirm_merge {
        return Err("CONFIRM_MERGE".into());
    }
    app.state::<scheduler::Service>()
        .change(scheduler::Setting::Configure(engine::Configuration {
            address: api_address,
            key: api_key,
            workspace: workspace_id,
        }))
        .await
}

#[tauri::command]
pub(super) async fn set_cloud_sync_enabled(
    app: AppHandle,
    enabled: bool,
) -> Result<AppSettings, String> {
    app.state::<scheduler::Service>()
        .change(scheduler::Setting::SetEnabled(enabled))
        .await
}

#[tauri::command]
pub(super) async fn disconnect_cloud_sync(app: AppHandle) -> Result<AppSettings, String> {
    app.state::<scheduler::Service>()
        .change(scheduler::Setting::Disconnect)
        .await
}

#[tauri::command]
pub(super) async fn sync_cloud_now(app: AppHandle) -> Result<CloudSettings, String> {
    app.state::<scheduler::Service>().sync().await
}

#[tauri::command]
pub(super) fn sync_cloud_in_background(app: AppHandle) -> Result<(), String> {
    app.state::<scheduler::Service>().wake()
}
