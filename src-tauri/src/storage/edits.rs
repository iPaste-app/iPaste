use super::{err, Store};
use crate::{
    clipboard::capture::preview,
    file_clipboard,
    models::ClipUpdate,
    support::{hash_text, now},
};
use rusqlite::params;

impl Store {
    pub(crate) fn rename_clip(
        &self,
        id: String,
        collection: String,
        display_name: Option<String>,
    ) -> Result<ClipUpdate, String> {
        let display_name = clean_display_name(display_name)?;
        let conn = self.connect()?;
        match collection.as_str() {
            "history" => {
                conn.execute(
                    "UPDATE clips SET display_name = ?1 WHERE id = ?2",
                    params![display_name, id],
                )
                .map_err(err)?;
                self.get_clip_with_conn(&conn, &id).map(ClipUpdate::Clip)
            }
            "category" => {
                conn.execute(
                    "UPDATE category_items SET display_name = ?1, updated_at = ?2, sync_state = 'local' WHERE id = ?3",
                    params![display_name, now(), id],
                )
                .map_err(err)?;
                self.get_category_item_with_conn(&conn, &id)
                    .map(ClipUpdate::CategoryItem)
            }
            _ => Err("未知条目来源".to_string()),
        }
    }

    pub(crate) fn update_clip_content(
        &self,
        id: String,
        collection: String,
        text: String,
    ) -> Result<ClipUpdate, String> {
        match collection.as_str() {
            "history" => {
                let mut conn = self.connect()?;
                let tx = conn.transaction().map_err(err)?;
                let current = self.get_clip_with_conn(&tx, &id)?;
                if current.clip_type == "file" {
                    return Err(file_clipboard::FILE_READ_ONLY.to_string());
                }
                let preview_text = preview(&text);
                let content_hash = hash_text(&text);

                if let Some(existing) =
                    self.get_clip_by_content_hash_with_conn(&tx, &content_hash, Some(&id))?
                {
                    let existing_id = existing.id.clone();
                    let last_captured_at = now();
                    let display_name = existing.display_name.clone().or(current.display_name);
                    let is_pinned = existing.is_pinned || current.is_pinned;
                    let pin_order = existing.pin_order.max(current.pin_order);
                    let favorite_count = existing.favorite_count + current.favorite_count;
                    tx.execute(
                        "UPDATE clips
                         SET display_name = ?1, favorite_count = ?2, is_pinned = ?3, last_captured_at = ?4, pin_order = ?6
                         WHERE id = ?5",
                        params![display_name, favorite_count, is_pinned, last_captured_at, existing_id, pin_order],
                    )
                    .map_err(err)?;
                    tx.execute(
                        "UPDATE category_items SET clip_snapshot_id = ?1 WHERE clip_snapshot_id = ?2",
                        params![existing_id, id],
                    )
                    .map_err(err)?;
                    tx.execute("DELETE FROM clips WHERE id = ?1", params![id])
                        .map_err(err)?;
                    let clip = self.get_clip_with_conn(&tx, &existing_id)?;
                    tx.commit().map_err(err)?;
                    return Ok(ClipUpdate::Clip(clip));
                }

                tx.execute(
                    "UPDATE clips SET text = ?1, preview_text = ?2, content_hash = ?3 WHERE id = ?4",
                    params![text, preview_text, content_hash, id],
                )
                .map_err(err)?;
                let clip = self.get_clip_with_conn(&tx, &id)?;
                tx.commit().map_err(err)?;
                Ok(ClipUpdate::Clip(clip))
            }
            "category" => {
                let mut conn = self.connect()?;
                let tx = conn.transaction().map_err(err)?;
                let current = self.get_category_item_with_conn(&tx, &id)?;
                if current.clip_type == "file" {
                    return Err(file_clipboard::FILE_READ_ONLY.to_string());
                }
                let preview_text = preview(&text);
                let content_hash = hash_text(&text);

                if let Some(existing) = self.get_category_item_by_content_hash_with_conn(
                    &tx,
                    &current.category_id,
                    &content_hash,
                    Some(&id),
                )? {
                    tx.execute("DELETE FROM category_items WHERE id = ?1", params![id])
                        .map_err(err)?;
                    tx.commit().map_err(err)?;
                    return Ok(ClipUpdate::CategoryItem(existing));
                }

                tx.execute(
                    "UPDATE category_items SET text = ?1, preview_text = ?2, content_hash = ?3, sync_state = 'local', updated_at = ?4 WHERE id = ?5",
                    params![text, preview_text, content_hash, now(), id],
                )
                .map_err(err)?;
                let item = self.get_category_item_with_conn(&tx, &id)?;
                tx.commit().map_err(err)?;
                Ok(ClipUpdate::CategoryItem(item))
            }
            _ => Err("未知条目来源".to_string()),
        }
    }

    pub(crate) fn set_clip_pinned(
        &self,
        id: String,
        collection: String,
        is_pinned: bool,
    ) -> Result<ClipUpdate, String> {
        let conn = self.connect()?;
        match collection.as_str() {
            "history" => {
                conn.execute(
                    "UPDATE clips SET is_pinned = ?1,
                        pin_order = CASE WHEN ?1 = 0 THEN NULL
                            WHEN is_pinned = 1 AND pin_order IS NOT NULL THEN pin_order
                            ELSE (SELECT COALESCE(MAX(pin_order), 0) + 1 FROM clips WHERE is_pinned = 1) END
                     WHERE id = ?2",
                    params![is_pinned, id],
                )
                .map_err(err)?;
                self.get_clip_with_conn(&conn, &id).map(ClipUpdate::Clip)
            }
            "category" => {
                conn.execute(
                    "UPDATE category_items SET is_pinned = ?1, sync_state = 'local', updated_at = ?2,
                        pin_order = CASE WHEN ?1 = 0 THEN NULL
                            WHEN is_pinned = 1 AND pin_order IS NOT NULL THEN pin_order
                            ELSE (SELECT COALESCE(MAX(peer.pin_order), 0) + 1 FROM category_items peer
                                  WHERE peer.category_id = category_items.category_id AND peer.is_pinned = 1) END
                     WHERE id = ?3",
                    params![is_pinned, now(), id],
                )
                .map_err(err)?;
                self.get_category_item_with_conn(&conn, &id)
                    .map(ClipUpdate::CategoryItem)
            }
            _ => Err("未知条目来源".to_string()),
        }
    }
}

fn clean_display_name(name: Option<String>) -> Result<Option<String>, String> {
    let Some(name) = name else {
        return Ok(None);
    };
    let name = name.trim().to_string();
    if name.is_empty() {
        Ok(None)
    } else if name.chars().count() > 80 {
        Err("条目名称不能超过 80 个字符".to_string())
    } else {
        Ok(Some(name))
    }
}
