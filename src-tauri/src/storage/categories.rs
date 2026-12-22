use super::{collect_rows, err, Store};
use crate::{
    models::{CapturedClipboardItem, Category, CategoryItem, CategoryWithItem},
    support::{new_id, now},
};
use rusqlite::{params, Connection, OptionalExtension};

enum Snapshot<'a> {
    History(&'a str),
    Category(&'a str),
    Image(CapturedClipboardItem),
}

impl<'a> Snapshot<'a> {
    fn existing(id: &'a str, from_category: bool) -> Self {
        if from_category {
            Self::Category(id)
        } else {
            Self::History(id)
        }
    }
}

impl Store {
    pub(crate) fn list_categories(&self) -> Result<Vec<Category>, String> {
        let conn = self.connect()?;
        self.list_categories_with_conn(&conn)
    }

    pub(crate) fn list_categories_with_conn(
        &self,
        conn: &Connection,
    ) -> Result<Vec<Category>, String> {
        let mut stmt = conn
            .prepare(
                "SELECT id, name, color, sort_order, created_at, updated_at
                 FROM categories ORDER BY sort_order ASC, datetime(created_at) ASC",
            )
            .map_err(err)?;

        let rows = stmt.query_map([], map_category).map_err(err)?;
        collect_rows(rows)
    }

    pub(crate) fn list_category_items(&self) -> Result<Vec<CategoryItem>, String> {
        let conn = self.connect()?;
        self.list_category_items_with_conn(&conn)
    }

    pub(crate) fn list_category_items_with_conn(
        &self,
        conn: &Connection,
    ) -> Result<Vec<CategoryItem>, String> {
        let mut stmt = conn
            .prepare(
                "SELECT id, category_id, clip_snapshot_id, clip_type, content_hash, display_name, preview_text, text, sort_order, created_at, updated_at, sync_state, is_pinned, pin_order
                 FROM category_items ORDER BY category_id ASC, is_pinned DESC, pin_order DESC, sort_order ASC, julianday(created_at) DESC, id ASC",
            )
            .map_err(err)?;

        let rows = stmt.query_map([], map_category_item).map_err(err)?;
        collect_rows(rows)
    }

    pub(crate) fn create_category(&self, name: String, color: String) -> Result<Category, String> {
        let name = clean_category_name(name)?;
        let color = clean_color(color);
        let conn = self.connect()?;
        insert_category(&conn, name, color)
    }

    #[cfg(test)]
    pub(crate) fn create_category_with_clip(
        &self,
        name: String,
        color: String,
        clip_id: String,
    ) -> Result<CategoryWithItem, String> {
        self.create_category_from(name, color, clip_id, false)
    }

    pub(crate) fn create_category_from(
        &self,
        name: String,
        color: String,
        clip_id: String,
        from_category: bool,
    ) -> Result<CategoryWithItem, String> {
        let name = clean_category_name(name)?;
        let color = clean_color(color);
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(err)?;
        let category = insert_category(&tx, name, color)?;
        let source = Snapshot::existing(&clip_id, from_category);
        let item = self.add_snapshot(&tx, &category.id, source)?;
        tx.commit().map_err(err)?;

        Ok(CategoryWithItem { category, item })
    }

    pub(crate) fn update_category(
        &self,
        id: String,
        name: String,
        color: String,
    ) -> Result<Category, String> {
        let name = clean_category_name(name)?;
        let color = clean_color(color);
        let updated_at = now();
        let conn = self.connect()?;

        conn.execute(
            "UPDATE categories SET name = ?1, color = ?2, updated_at = ?3 WHERE id = ?4",
            params![name, color, updated_at, id],
        )
        .map_err(err)?;

        conn.query_row(
            "SELECT id, name, color, sort_order, created_at, updated_at FROM categories WHERE id = ?1",
            params![id],
            map_category,
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "未找到分类".to_string())
    }

    pub(crate) fn delete_category(&self, id: String) -> Result<(), String> {
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM categories WHERE id = ?1", params![id])
            .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn add_clip_to_category(
        &self,
        clip_id: String,
        category_id: String,
    ) -> Result<CategoryItem, String> {
        self.add_to_category_from(clip_id, category_id, false)
    }

    pub(crate) fn add_to_category_from(
        &self,
        clip_id: String,
        category_id: String,
        from_category: bool,
    ) -> Result<CategoryItem, String> {
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(err)?;
        let source = Snapshot::existing(&clip_id, from_category);
        let item = self.add_snapshot(&tx, &category_id, source)?;
        tx.commit().map_err(err)?;
        Ok(item)
    }

    // Keep the asset and its category reference under the same writer lock as GC.
    // A direct save must never create a synthetic clipboard history row.
    pub(crate) fn save_category_image(
        &self,
        category_id: &str,
        new_name: Option<String>,
        image: CapturedClipboardItem,
    ) -> Result<CategoryItem, String> {
        let mut db = self.connect()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let category = new_name
            .map(|name| insert_category(&tx, clean_category_name(name)?, "#3B82F6".into()))
            .transpose()?;
        let id = category.as_ref().map_or(category_id, |c| &c.id);
        let item = self.add_snapshot(&tx, id, Snapshot::Image(image))?;
        tx.commit().map_err(err)?;
        Ok(item)
    }

    fn add_snapshot(
        &self,
        conn: &Connection,
        category_id: &str,
        source: Snapshot<'_>,
    ) -> Result<CategoryItem, String> {
        ensure_category_exists(conn, category_id)?;
        // A saved snapshot outlives its history row and may come from another device.
        let (snapshot_id, clip_type, content_hash, display_name, preview_text, text) = match source
        {
            Snapshot::Category(id) => {
                let item = self.get_category_item_with_conn(conn, id)?;
                (
                    item.clip_snapshot_id,
                    item.clip_type,
                    item.content_hash,
                    item.display_name,
                    item.preview_text,
                    item.text,
                )
            }
            Snapshot::History(id) => {
                let clip = self.get_clip_with_conn(conn, id)?;
                (
                    clip.id,
                    clip.clip_type,
                    clip.content_hash,
                    clip.display_name,
                    clip.preview_text,
                    clip.text,
                )
            }
            Snapshot::Image(image) => {
                let bytes = image.image_bytes.as_deref().ok_or("Invalid image")?;
                let path = self.save_image_bytes(&image.content_hash, bytes)?;
                let clip =
                    self.get_clip_by_content_hash_with_conn(conn, &image.content_hash, None)?;
                let (id, name) = clip
                    .map(|c| (c.id, c.display_name))
                    .unwrap_or_else(|| (new_id(), None));
                (
                    id,
                    image.clip_type,
                    image.content_hash,
                    name,
                    image.preview_text,
                    path,
                )
            }
        };
        if let Some(existing) = self.get_category_item_by_content_hash_with_conn(
            conn,
            category_id,
            &content_hash,
            None,
        )? {
            return Ok(existing);
        }

        let sort_order: i64 = conn
            .query_row(
                "SELECT COALESCE(MIN(sort_order), 0) - 1 FROM category_items WHERE category_id = ?1",
                params![category_id],
                |row| row.get(0),
            )
            .map_err(err)?;
        let now = now();
        let item = CategoryItem {
            id: new_id(),
            category_id: category_id.to_string(),
            clip_snapshot_id: snapshot_id,
            clip_type,
            content_hash,
            display_name,
            preview_text,
            text,
            sort_order,
            created_at: now.clone(),
            updated_at: now,
            sync_state: "local".to_string(),
            is_pinned: false,
            pin_order: None,
        };

        conn.execute(
            "INSERT INTO category_items (id, category_id, clip_snapshot_id, clip_type, content_hash, display_name, preview_text, text, sort_order, created_at, updated_at, sync_state, is_pinned)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                item.id,
                item.category_id,
                item.clip_snapshot_id,
                item.clip_type,
                item.content_hash,
                item.display_name,
                item.preview_text,
                item.text,
                item.sort_order,
                item.created_at,
                item.updated_at,
                item.sync_state,
                item.is_pinned
            ],
        )
        .map_err(err)?;

        conn.execute(
            "UPDATE clips SET favorite_count = favorite_count + 1 WHERE id = ?1",
            params![item.clip_snapshot_id],
        )
        .map_err(err)?;

        Ok(item)
    }

    pub(crate) fn remove_category_item(&self, id: String) -> Result<(), String> {
        let mut conn = self.connect()?;
        let tx = conn.transaction().map_err(err)?;
        tx.execute("DELETE FROM category_items WHERE id = ?1", params![id])
            .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(())
    }

    pub(crate) fn get_category_item_with_conn(
        &self,
        conn: &Connection,
        id: &str,
    ) -> Result<CategoryItem, String> {
        conn.query_row(
            "SELECT id, category_id, clip_snapshot_id, clip_type, content_hash, display_name, preview_text, text, sort_order, created_at, updated_at, sync_state, is_pinned, pin_order
             FROM category_items WHERE id = ?1",
            params![id],
            map_category_item,
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "未找到分类条目".to_string())
    }

    pub(crate) fn get_category_item_by_content_hash_with_conn(
        &self,
        conn: &Connection,
        category_id: &str,
        content_hash: &str,
        exclude_id: Option<&str>,
    ) -> Result<Option<CategoryItem>, String> {
        conn.query_row(
            "SELECT id, category_id, clip_snapshot_id, clip_type, content_hash, display_name, preview_text, text, sort_order, created_at, updated_at, sync_state, is_pinned, pin_order
             FROM category_items
             WHERE category_id = ?1 AND content_hash = ?2 AND (?3 IS NULL OR id != ?3)",
            params![category_id, content_hash, exclude_id],
            map_category_item,
        )
        .optional()
        .map_err(err)
    }
}

fn insert_category(conn: &Connection, name: String, color: String) -> Result<Category, String> {
    let sort_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM categories",
            [],
            |row| row.get(0),
        )
        .map_err(err)?;
    let now = now();
    let category = Category {
        id: new_id(),
        name,
        color,
        sort_order,
        created_at: now.clone(),
        updated_at: now,
    };

    conn.execute(
        "INSERT INTO categories (id, name, color, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            category.id,
            category.name,
            category.color,
            category.sort_order,
            category.created_at,
            category.updated_at
        ],
    )
    .map_err(err)?;

    Ok(category)
}

fn clean_category_name(name: String) -> Result<String, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        Err("请输入分类名称".to_string())
    } else if name.chars().count() > 40 {
        Err("分类名称不能超过 40 个字符".to_string())
    } else {
        Ok(name)
    }
}

fn clean_color(color: String) -> String {
    let color = color.trim();
    if color.starts_with('#')
        && (color.len() == 7 || color.len() == 4)
        && color[1..].chars().all(|char| char.is_ascii_hexdigit())
    {
        color.to_string()
    } else {
        "#0D9488".to_string()
    }
}

pub(super) fn ensure_category_exists(conn: &Connection, category_id: &str) -> Result<(), String> {
    conn.query_row(
        "SELECT id FROM categories WHERE id = ?1",
        params![category_id],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map_err(err)?
    .map(|_| ())
    .ok_or_else(|| "未找到分类".to_string())
}

pub(crate) fn map_category(row: &rusqlite::Row<'_>) -> rusqlite::Result<Category> {
    Ok(Category {
        id: row.get(0)?,
        name: row.get(1)?,
        color: row.get(2)?,
        sort_order: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

fn map_category_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<CategoryItem> {
    Ok(CategoryItem {
        id: row.get(0)?,
        category_id: row.get(1)?,
        clip_snapshot_id: row.get(2)?,
        clip_type: row.get(3)?,
        content_hash: row.get(4)?,
        display_name: row.get(5)?,
        preview_text: row.get(6)?,
        text: row.get(7)?,
        sort_order: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        sync_state: row.get(11)?,
        is_pinned: row.get(12)?,
        pin_order: row.get(13)?,
    })
}

#[cfg(test)]
mod tests {
    use super::Store;

    #[test]
    fn category_creation_rolls_back_if_its_first_snapshot_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("categories.sqlite")).unwrap();
        let existing = store
            .create_category("Saved".into(), "#123456".into())
            .unwrap();
        for from_category in [false, true] {
            let result = store.create_category_from(
                "Work".into(),
                "#123456".into(),
                "missing".into(),
                from_category,
            );
            assert!(result.is_err());
            let categories = store.list_categories().unwrap();
            assert_eq!(categories.len(), 1);
            assert_eq!(categories[0].id, existing.id);
        }
    }
}
