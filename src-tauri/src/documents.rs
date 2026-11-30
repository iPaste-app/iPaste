use super::{AppState, Store};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{Emitter, State};
pub mod windows;

pub(super) fn migrate(c: &Connection) -> Result<(), String> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS doc_folders(id TEXT PRIMARY KEY,name TEXT NOT NULL UNIQUE COLLATE NOCASE);
 CREATE TABLE IF NOT EXISTS documents(id TEXT PRIMARY KEY,title TEXT NOT NULL, folder TEXT REFERENCES doc_folders(id) ON DELETE SET NULL,body TEXT NOT NULL,plain TEXT NOT NULL,created TEXT NOT NULL,updated TEXT NOT NULL,deleted INTEGER NOT NULL DEFAULT 0);
 CREATE INDEX IF NOT EXISTS documents_list ON documents(deleted,folder,updated);
 CREATE TABLE IF NOT EXISTS doc_images(id TEXT PRIMARY KEY,mime TEXT NOT NULL,bytes BLOB NOT NULL);").map_err(err)
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn changed(app: &tauri::AppHandle) {
    let _ = app.emit("documents-changed", ());
}
#[derive(Serialize)]
pub(crate) struct Folder {
    id: String,
    name: String,
}
#[derive(Serialize)]
pub(crate) struct Entry {
    id: String,
    title: String,
    folder: Option<String>,
    created: String,
    updated: String,
}
#[derive(Serialize, Deserialize)]
pub(crate) struct Note {
    id: String,
    pub(super) title: String,
    folder: Option<String>,
    pub(super) body: Value,
    pub(super) plain: String,
}
#[tauri::command]
pub(crate) async fn doc_folders(state: State<'_, AppState>) -> Result<Vec<Folder>, String> {
    let c = state.store.connect()?;
    let mut s = c
        .prepare("SELECT id,name FROM doc_folders ORDER BY name COLLATE NOCASE")
        .map_err(err)?;
    let rows = s
        .query_map([], |r| {
            Ok(Folder {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
#[tauri::command]
pub(crate) async fn doc_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    name: Option<String>,
) -> Result<(), String> {
    let c = state.store.connect()?;
    let name = name.map(|n| n.trim().to_string());
    if name
        .as_ref()
        .is_some_and(|n| n.is_empty() || n.chars().count() > 120)
    {
        return Err("Invalid folder name".into());
    }
    match (id, name) {
        (Some(i), Some(n)) => {
            c.execute("UPDATE doc_folders SET name=?2 WHERE id=?1", params![i, n])
        }
        (None, Some(n)) => c.execute(
            "INSERT INTO doc_folders VALUES(?1,?2)",
            params![super::new_id(), n],
        ),
        (Some(i), None) => c.execute("DELETE FROM doc_folders WHERE id=?1", [i]),
        _ => return Err("Invalid folder".into()),
    }
    .map_err(err)?;
    changed(&app);
    Ok(())
}
#[tauri::command]
pub(crate) async fn doc_list(
    state: State<'_, AppState>,
    query: String,
    deleted: bool,
) -> Result<Vec<Entry>, String> {
    let c = state.store.connect()?;
    let mut s=c.prepare("SELECT id,COALESCE(NULLIF(title,''),substr(plain,1,72)),folder,created,updated FROM documents WHERE deleted=?1 AND (instr(lower(title),lower(?2)) OR instr(lower(plain),lower(?2)) OR ?2='') ORDER BY updated DESC").map_err(err)?;
    let rows = s
        .query_map(params![deleted, query], |r| {
            Ok(Entry {
                id: r.get(0)?,
                title: r
                    .get::<_, String>(1)?
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                folder: r.get(2)?,
                created: r.get(3)?,
                updated: r.get(4)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
pub(super) fn load(store: &Store, id: &str) -> Result<Note, String> {
    let c = store.connect()?;
    let (title, folder, body, plain): (String, Option<String>, String, String) = c
        .query_row(
            "SELECT title,folder,body,plain FROM documents WHERE id=?1 AND deleted=0",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(err)?;
    Ok(Note {
        id: id.into(),
        title,
        folder,
        body: serde_json::from_str(&body).map_err(err)?,
        plain,
    })
}
#[tauri::command]
pub(crate) async fn doc_load(state: State<'_, AppState>, id: String) -> Result<Note, String> {
    load(&state.store, &id)
}
#[tauri::command]
pub(crate) async fn doc_save(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    note: Note,
) -> Result<(), String> {
    save(&state.store, &note)?;
    changed(&app);
    Ok(())
}
pub(super) fn save(store: &Store, note: &Note) -> Result<(), String> {
    let conn = store.connect()?;
    let written=conn.execute(
        "INSERT INTO documents(id,title,folder,body,plain,created,updated) VALUES(?1,?2,?3,?4,?5,?6,?6)
         ON CONFLICT(id) DO UPDATE SET title=excluded.title,folder=excluded.folder,
           body=excluded.body,plain=excluded.plain,updated=excluded.updated WHERE documents.deleted=0",
        params![note.id,note.title,note.folder,note.body.to_string(),note.plain,super::now()],
    ).map_err(err)?;
    if written == 0 {
        return Err("Document is in trash".into());
    }

    Ok(())
}
#[tauri::command]
pub(crate) async fn doc_trash(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    deleted: bool,
) -> Result<(), String> {
    state
        .store
        .connect()?
        .execute(
            "UPDATE documents SET deleted=?2 WHERE id=?1",
            params![id, deleted],
        )
        .map_err(err)?;
    if deleted {
        let _ = app.emit("document-trashed", id);
    }
    changed(&app);
    Ok(())
}
#[tauri::command]
pub(crate) async fn doc_add_image(
    state: State<'_, AppState>,
    data: String,
) -> Result<String, String> {
    if data.len() > 16 * 1024 * 1024 {
        return Err("Image exceeds 12 MB".into());
    }
    let bytes = STANDARD.decode(data).map_err(err)?;
    let format = image::guess_format(&bytes).map_err(err)?;
    if !matches!(
        format,
        image::ImageFormat::Jpeg
            | image::ImageFormat::Png
            | image::ImageFormat::WebP
            | image::ImageFormat::Gif
    ) {
        return Err("Unsupported image format".into());
    }
    let id = format!("{:x}", Sha256::digest(&bytes));
    state
        .store
        .connect()?
        .execute(
            "INSERT OR IGNORE INTO doc_images VALUES(?1,?2,?3)",
            params![id, format.to_mime_type(), bytes],
        )
        .map_err(err)?;
    Ok(id)
}
fn image_url(c: &Connection, id: &str) -> Result<String, String> {
    let (mime, bytes): (String, Vec<u8>) = c
        .query_row("SELECT mime,bytes FROM doc_images WHERE id=?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(err)?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}
#[tauri::command]
pub(crate) async fn doc_image(state: State<'_, AppState>, id: String) -> Result<String, String> {
    image_url(&state.store.connect()?, &id)
}
// Resolve only image nodes reachable from this document or selection, never arbitrary files.
pub(super) fn hydrate(c: &Connection, node: &mut Value) -> Result<(), String> {
    if node["type"] == "image" {
        let src = node["attrs"]["src"].as_str().ok_or("Invalid image")?;
        node["attrs"]["src"] = image_url(c, src)?.into();
    }
    if let Some(children) = node["content"].as_array_mut() {
        for child in children {
            hydrate(c, child)?;
        }
    }
    Ok(())
}
#[tauri::command]
pub(crate) async fn doc_export(
    window: tauri::WebviewWindow,
    name: String,
    extension: String,
    data: String,
) -> Result<(), String> {
    if !["html", "md", "zip"].contains(&extension.as_str()) {
        return Err("Invalid file format".into());
    }
    let bytes = STANDARD.decode(data).map_err(err)?;
    let name = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    let file = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_file_name(format!("{name}.{extension}"))
        .add_filter(&extension, &[&extension])
        .save_file()
        .await;
    if let Some(file) = file {
        file.write(&bytes).await.map_err(err)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_keep_creation_date_and_deleted_notes_cannot_be_resurrected_by_autosave() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("db")).unwrap();
        let c = store.connect().unwrap();
        c.execute("INSERT INTO doc_folders VALUES('f','Folder')", [])
            .unwrap();
        let mut note = Note {
            id: "one".into(),
            folder: Some("f".into()),
            title: "name".into(),
            plain: "abc".into(),
            body: serde_json::json!({"type":"doc"}),
        };
        save(&store, &note).unwrap();
        c.execute("UPDATE documents SET created='original'", [])
            .unwrap();
        note.title = "renamed".into();
        save(&store, &note).unwrap();
        let created: String = c
            .query_row("SELECT created FROM documents", [], |r| r.get(0))
            .unwrap();
        assert_eq!(created, "original");
        c.execute("DELETE FROM doc_folders", []).unwrap();
        assert!(load(&store, "one").unwrap().folder.is_none());
        note.folder = None;
        c.execute("UPDATE documents SET deleted=1", []).unwrap();
        assert!(load(&store, "one").is_err());
        assert!(save(&store, &note).is_err());
        c.execute("UPDATE documents SET deleted=0", []).unwrap();
        assert_eq!(load(&store, "one").unwrap().title, "renamed");
    }
}
