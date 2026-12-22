mod capture_clipboard;
mod categories;
mod database;
mod edits;
mod files;
mod history;
pub(crate) mod maintenance;
mod media;
mod mfa;
mod migrations;
mod ordering;
mod settings;
mod star_prompt;

pub(crate) use capture_clipboard::CLIPBOARD_TOO_LARGE;
pub(crate) use categories::map_category;
pub(crate) use migrations::add_column_if_missing;
pub(crate) use star_prompt::StarPromptSnapshot;

use crate::models::{Category, CategoryItem, ClipPage};
use rusqlite::Connection;
use std::{fs, path::PathBuf};

pub(crate) const CLIP_PAGE_SIZE: usize = 20;
pub(crate) const IMAGE_DIR: &str = "clip-images";

#[derive(Clone)]
pub(crate) struct Store {
    pub(crate) db_path: PathBuf,
}

impl Store {
    pub(crate) fn new(db_path: PathBuf) -> Result<Self, String> {
        let is_first_launch = !db_path.exists();
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).map_err(err)?;
        }

        let store = Self { db_path };
        let conn = store.connect()?;
        store.migrate(&conn)?;
        if is_first_launch {
            store.seed_default_clips(&conn)?;
        }
        Ok(store)
    }

    pub(crate) fn connect(&self) -> Result<Connection, String> {
        let conn = Connection::open(&self.db_path).map_err(err)?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(err)?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(err)?;
        Ok(conn)
    }

    pub(crate) fn snapshot(&self) -> Result<(ClipPage, Vec<Category>, Vec<CategoryItem>), String> {
        let conn = self.connect()?;
        Ok((
            self.list_clips_page_with_conn(&conn, 0, CLIP_PAGE_SIZE, "")?,
            self.list_categories_with_conn(&conn)?,
            self.list_category_items_with_conn(&conn)?,
        ))
    }
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn collect_rows<T>(
    rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>>,
) -> Result<Vec<T>, String> {
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}
