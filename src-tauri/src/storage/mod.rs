use crate::{AppState, Store, IMAGE_DIR, RETENTION_OPTIONS};
use chrono::Utc;
use rusqlite::{Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path, time::Duration};
use tauri::{Emitter, State};
use tauri_plugin_opener::OpenerExt;

mod database;
mod files;
#[cfg(test)]
mod tests;

// Serialize maintenance tasks, not normal clipboard reads or captures.
static MAINTENANCE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn root(store: &Store) -> Result<&Path, String> {
    store
        .db_path
        .parent()
        .ok_or_else(|| "STORAGE_DIRECTORY".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StorageUsage {
    images: u64,
    cache: u64,
    database: u64,
    ocr: u64,
    orphan_images: u64,
    database_free: u64,
    history: HistoryPreview,
    expiring: BTreeMap<i64, usize>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CleanupTarget {
    Cache,
    OrphanImages,
    Database,
    History,
    SafeAll,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct HistoryPreview {
    count: usize,
    revision: String,
}

// One pass for every retention option. A re-copy or replacement must invalidate
// a pending clear even if the number of unpinned records hasn't changed.
fn history_preview(conn: &Connection) -> Result<(HistoryPreview, BTreeMap<i64, usize>), String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, last_captured_at, unixepoch(last_captured_at)
         FROM clips WHERE is_pinned = 0 ORDER BY rowid",
        )
        .map_err(err)?;
    let mut rows = stmt.query([]).map_err(err)?;
    let now = Utc::now().timestamp();
    let mut counts = [0; RETENTION_OPTIONS.len()];
    let mut revision = Sha256::new();
    let mut count = 0;
    while let Some(row) = rows.next().map_err(err)? {
        for index in [0, 1] {
            let value = row.get_ref(index).map_err(err)?.as_str().map_err(err)?;
            revision.update(value.as_bytes());
            revision.update([0]);
        }
        count += 1;
        if let Some(captured) = row.get::<_, Option<i64>>(2).map_err(err)? {
            for (idx, days) in RETENTION_OPTIONS.iter().enumerate() {
                if captured < now - days * 86_400 {
                    counts[idx] += 1;
                }
            }
        }
    }
    let history = HistoryPreview {
        count,
        revision: format!("{:x}", revision.finalize()),
    };
    Ok((history, RETENTION_OPTIONS.into_iter().zip(counts).collect()))
}

fn usage(store: &Store) -> Result<StorageUsage, String> {
    let data = root(store)?;
    let dir = data.join(IMAGE_DIR);
    let conn = store.connect()?;
    let images = files::images(&dir)?;
    let references = files::references(&conn)?;
    let cache = files::cache(&dir)?;
    let (history, expiring) = history_preview(&conn)?;
    Ok(StorageUsage {
        images: images.iter().map(|f| f.size).sum(),
        orphan_images: images
            .iter()
            .filter(|f| !f.referenced(&references))
            .map(|f| f.size)
            .sum(),
        cache: cache.iter().map(|f| f.size).sum(),
        database: database::size(&store.db_path)?,
        database_free: database::free(&conn)?,
        #[cfg(windows)]
        ocr: files::directory_size(&data.join(crate::OCR_DIR))?,
        #[cfg(not(windows))]
        ocr: 0,
        history,
        expiring,
    })
}

fn clear_history(conn: &mut Connection, confirmed: Option<HistoryPreview>) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    if confirmed != Some(history_preview(&tx)?.0) {
        return Err("STORAGE_HISTORY_CHANGED".into());
    }
    tx.execute("DELETE FROM clips WHERE is_pinned = 0", [])
        .map_err(err)?;
    tx.commit().map_err(err)
}

fn cleanup(
    store: &Store,
    target: CleanupTarget,
    confirmed: Option<HistoryPreview>,
) -> Result<(), String> {
    use CleanupTarget::*;
    let dir = root(store)?.join(IMAGE_DIR);
    let mut conn = store.connect()?;
    if target == History {
        return clear_history(&mut conn, confirmed);
    }
    if matches!(target, Cache | SafeAll) {
        files::clear_cache(&dir)?;
    }
    if matches!(target, OrphanImages | SafeAll) {
        files::collect_images(&dir, &mut conn)?;
    }
    if matches!(target, Database | SafeAll) {
        database::compact(&conn, &store.db_path)?;
    }
    Ok(())
}

async fn run<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(move || {
        let _lock = MAINTENANCE.lock().map_err(err)?;
        job()
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub(crate) async fn get_storage_usage(state: State<'_, AppState>) -> Result<StorageUsage, String> {
    let store = state.store.clone();
    run(move || usage(&store)).await
}

#[tauri::command]
pub(crate) async fn cleanup_storage(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    target: CleanupTarget,
    confirmed: Option<HistoryPreview>,
) -> Result<(), String> {
    let store = state.store.clone();
    let result = run(move || cleanup(&store, target, confirmed)).await;
    if matches!(target, CleanupTarget::Cache | CleanupTarget::SafeAll) {
        let _ = app.emit("ipaste://preview-cache-cleared", ());
    }
    result?;
    if target == CleanupTarget::History {
        let _ = app.emit("ipaste://history-pruned", ());
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn open_storage_directory(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    app.opener()
        .open_path(
            root(&state.store)?.to_string_lossy().into_owned(),
            None::<&str>,
        )
        .map_err(err)
}

fn daily_gc(store: &Store) -> Result<(), String> {
    let mut conn = store.connect()?;
    let now = Utc::now().timestamp();
    let last: i64 = conn.query_row(
        "SELECT COALESCE(MAX(CAST(value AS INTEGER)),0) FROM settings WHERE key='last_image_gc'",
        [], |r| r.get(0),
    ).map_err(err)?;
    if (0..86400).contains(&now.saturating_sub(last)) {
        return Ok(());
    }
    files::collect_images(&root(store)?.join(IMAGE_DIR), &mut conn)?;
    conn.execute(
        "INSERT OR REPLACE INTO settings(key,value) VALUES ('last_image_gc',?1)",
        [now.to_string()],
    )
    .map_err(err)?;
    Ok(())
}

pub(super) fn schedule_maintenance(store: Store) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        loop {
            let db = store.clone();
            if let Err(error) = run(move || daily_gc(&db)).await {
                eprintln!("Image maintenance: {error}");
            }
            tokio::time::sleep(Duration::from_secs(86400)).await;
        }
    });
}
