use super::{collect_rows, err, Store};
use crate::{
    clipboard::capture::{image_bytes_from_data_url, preview},
    models::{CapturedClipboardItem, ClipItem, ClipPage, ClipboardCaptured},
    support::{hash_text, new_id, now},
};
use chrono::{Duration as ChronoDuration, Utc};
use rusqlite::{params, Connection, OptionalExtension};

impl Store {
    pub(crate) fn insert_captured_item(
        &self,
        item: CapturedClipboardItem,
    ) -> Result<ClipboardCaptured, String> {
        // Publish the image file and its reference under the same writer lock as GC.
        let mut db = self.connect()?;
        let conn = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        if let Some(clip) =
            self.get_clip_by_content_hash_with_conn(&conn, &item.content_hash, None)?
        {
            touch_clip_with_conn(&conn, &clip.id)?;
            let clip = self.get_clip_with_conn(&conn, &clip.id)?;
            let count = self.clip_total_count_with_conn(&conn)?;
            conn.commit().map_err(err)?;
            return Ok(ClipboardCaptured {
                clip,
                clip_total_count: count,
                was_inserted: false,
            });
        }

        let text = if item.clip_type == "image" {
            match item.image_bytes.as_deref() {
                Some(bytes) => self.save_image_bytes(&item.content_hash, bytes)?,
                None if item.text.starts_with("data:image/") => {
                    let bytes = image_bytes_from_data_url(&item.text)?;
                    self.save_image_bytes(&item.content_hash, &bytes)?
                }
                None => item.text,
            }
        } else {
            item.text
        };

        let last_captured_at = now();
        let clip = ClipItem {
            id: new_id(),
            clip_type: item.clip_type,
            content_hash: item.content_hash,
            display_name: None,
            preview_text: item.preview_text,
            text,
            source_app: None,
            last_captured_at,
            favorite_count: 0,
            is_pinned: false,
            pin_order: None,
        };

        insert_clip(&conn, &clip)?;

        let count = self.clip_total_count_with_conn(&conn)?;
        conn.commit().map_err(err)?;
        Ok(ClipboardCaptured {
            clip,
            clip_total_count: count,
            was_inserted: true,
        })
    }

    pub(crate) fn upsert_append_copy_item(
        &self,
        clip_id: Option<String>,
        session_id: &str,
        text: String,
    ) -> Result<ClipboardCaptured, String> {
        let conn = self.connect()?;
        let content_hash = hash_text(&format!("ipaste-append-copy:{session_id}:{text}"));
        let preview_text = preview(&text);
        let captured_at = now();

        if let Some(id) = clip_id.as_deref() {
            let active_exists = conn
                .query_row("SELECT id FROM clips WHERE id = ?1", params![id], |row| {
                    row.get::<_, String>(0)
                })
                .optional()
                .map_err(err)?
                .is_some();

            if active_exists {
                conn.execute(
                    "UPDATE clips
                     SET clip_type = 'text',
                         content_hash = ?1,
                         preview_text = ?2,
                         text = ?3,
                         last_captured_at = ?4
                     WHERE id = ?5",
                    params![content_hash, preview_text, text, captured_at, id],
                )
                .map_err(err)?;
                let clip = self.get_clip_with_conn(&conn, id)?;
                return Ok(ClipboardCaptured {
                    clip,
                    clip_total_count: self.clip_total_count_with_conn(&conn)?,
                    was_inserted: false,
                });
            }
        }

        let clip = ClipItem {
            id: new_id(),
            clip_type: "text".to_string(),
            content_hash,
            display_name: Some("追加复制".to_string()),
            preview_text,
            text,
            source_app: None,
            last_captured_at: captured_at,
            favorite_count: 0,
            is_pinned: false,
            pin_order: None,
        };

        insert_clip(&conn, &clip)?;

        Ok(ClipboardCaptured {
            clip,
            clip_total_count: self.clip_total_count_with_conn(&conn)?,
            was_inserted: true,
        })
    }

    pub(crate) fn prune_expired(&self) -> Result<(), String> {
        let conn = self.connect()?;
        let settings = self.settings_with_conn(&conn)?;
        self.prune_expired_with_conn(&conn, settings.retention_days)
            .map(|_| ())
    }

    pub(crate) fn prune_expired_with_conn(
        &self,
        conn: &Connection,
        retention_days: i64,
    ) -> Result<usize, String> {
        let cutoff = (Utc::now() - ChronoDuration::days(retention_days)).to_rfc3339();
        conn.execute(
            "DELETE FROM clips WHERE is_pinned = 0 AND datetime(last_captured_at) < datetime(?1)",
            params![cutoff],
        )
        .map_err(err)
    }

    pub(crate) fn list_clips(
        &self,
        offset: usize,
        limit: usize,
        search: String,
    ) -> Result<ClipPage, String> {
        let conn = self.connect()?;
        self.list_clips_page_with_conn(&conn, offset, limit, &search)
    }

    pub(super) fn list_clips_page_with_conn(
        &self,
        conn: &Connection,
        offset: usize,
        limit: usize,
        search: &str,
    ) -> Result<ClipPage, String> {
        let limit = limit.clamp(1, 100);
        let query = search.trim().to_lowercase();
        let pattern = format!("%{query}%");
        let total_count = conn
            .query_row(
                "SELECT COUNT(*)
                 FROM clips
                 WHERE ?1 = ''
                    OR lower(COALESCE(display_name, '')) LIKE ?2
                    OR lower(preview_text) LIKE ?2
                    OR lower(clip_type) LIKE ?2
                    OR (clip_type != 'image' AND lower(text) LIKE ?2)
                    OR (clip_type = 'image' AND '图片 image' LIKE ?2)",
                params![query.as_str(), pattern.as_str()],
                |row| row.get::<_, i64>(0),
            )
            .map_err(err)? as usize;
        let all_count = self.clip_total_count_with_conn(conn)?;
        let mut stmt = conn
            .prepare(
                "SELECT id, clip_type, content_hash, display_name, preview_text, text, source_app, last_captured_at, favorite_count, is_pinned, pin_order
                 FROM clips
                 WHERE ?3 = ''
                    OR lower(COALESCE(display_name, '')) LIKE ?4
                    OR lower(preview_text) LIKE ?4
                    OR lower(clip_type) LIKE ?4
                    OR (clip_type != 'image' AND lower(text) LIKE ?4)
                    OR (clip_type = 'image' AND '图片 image' LIKE ?4)
                 ORDER BY is_pinned DESC, pin_order DESC, julianday(last_captured_at) DESC, id ASC LIMIT ?1 OFFSET ?2",
            )
            .map_err(err)?;

        let rows = stmt
            .query_map(
                params![
                    (limit + 1) as i64,
                    offset as i64,
                    query.as_str(),
                    pattern.as_str()
                ],
                map_clip,
            )
            .map_err(err)?;

        let mut clips = collect_rows(rows)?;
        let has_more = clips.len() > limit;
        if has_more {
            clips.truncate(limit);
        }

        Ok(ClipPage {
            clips,
            has_more,
            total_count,
            all_count,
        })
    }

    pub(crate) fn clip_total_count_with_conn(&self, conn: &Connection) -> Result<usize, String> {
        conn.query_row("SELECT COUNT(*) FROM clips", [], |row| row.get::<_, i64>(0))
            .map(|count| count as usize)
            .map_err(err)
    }

    pub(crate) fn delete_clip(&self, id: String) -> Result<(), String> {
        let conn = self.connect()?;
        conn.execute("DELETE FROM clips WHERE id = ?1", params![id])
            .map_err(err)?;
        Ok(())
    }

    pub(crate) fn touch_clip(&self, id: &str) -> Result<(), String> {
        let conn = self.connect()?;
        touch_clip_with_conn(&conn, id)
    }

    pub(crate) fn get_clip_with_conn(
        &self,
        conn: &Connection,
        id: &str,
    ) -> Result<ClipItem, String> {
        conn.query_row(
            "SELECT id, clip_type, content_hash, display_name, preview_text, text, source_app, last_captured_at, favorite_count, is_pinned, pin_order
             FROM clips WHERE id = ?1",
            params![id],
            map_clip,
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| "未找到剪贴板记录".to_string())
    }

    pub(super) fn get_clip_by_content_hash_with_conn(
        &self,
        conn: &Connection,
        content_hash: &str,
        exclude_id: Option<&str>,
    ) -> Result<Option<ClipItem>, String> {
        conn.query_row(
            "SELECT id, clip_type, content_hash, display_name, preview_text, text, source_app, last_captured_at, favorite_count, is_pinned, pin_order
             FROM clips
             WHERE content_hash = ?1 AND (?2 IS NULL OR id != ?2)",
            params![content_hash, exclude_id],
            map_clip,
        )
        .optional()
        .map_err(err)
    }
}

fn touch_clip_with_conn(conn: &Connection, id: &str) -> Result<(), String> {
    let updated = conn
        .execute(
            "UPDATE clips SET last_captured_at = ?1 WHERE id = ?2",
            params![now(), id],
        )
        .map_err(err)?;
    if updated == 0 {
        return Err("未找到剪贴板记录".to_string());
    }
    Ok(())
}

fn insert_clip(conn: &Connection, clip: &ClipItem) -> Result<(), String> {
    conn.execute(
        "INSERT INTO clips (id, clip_type, content_hash, display_name, preview_text, text,
                            source_app, last_captured_at, favorite_count, is_pinned)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            clip.id,
            clip.clip_type,
            clip.content_hash,
            clip.display_name,
            clip.preview_text,
            clip.text,
            clip.source_app,
            clip.last_captured_at,
            clip.favorite_count,
            clip.is_pinned
        ],
    )
    .map_err(err)?;
    Ok(())
}

fn map_clip(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClipItem> {
    Ok(ClipItem {
        id: row.get(0)?,
        clip_type: row.get(1)?,
        content_hash: row.get(2)?,
        display_name: row.get(3)?,
        preview_text: row.get(4)?,
        text: row.get(5)?,
        source_app: row.get(6)?,
        last_captured_at: row.get(7)?,
        favorite_count: row.get(8)?,
        is_pinned: row.get(9)?,
        pin_order: row.get(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::Store;

    #[test]
    fn append_copy_updates_only_its_own_session_and_recovers_after_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("history.sqlite")).unwrap();
        let first = store
            .upsert_append_copy_item(None, "session", "first".into())
            .unwrap();
        assert!(first.was_inserted);
        let updated = store
            .upsert_append_copy_item(
                Some(first.clip.id.clone()),
                "session",
                "first\nsecond".into(),
            )
            .unwrap();
        assert!(!updated.was_inserted);
        assert_eq!(updated.clip.text, "first\nsecond");
        assert_eq!(updated.clip.id, first.clip.id);
        assert_eq!(updated.clip_total_count, first.clip_total_count);
        let other = store
            .upsert_append_copy_item(None, "other", updated.clip.text.clone())
            .unwrap();
        assert_ne!(other.clip.content_hash, updated.clip.content_hash);
        assert_eq!(other.clip_total_count, updated.clip_total_count + 1);
        store.delete_clip(first.clip.id.clone()).unwrap();
        assert!(store.touch_clip(&first.clip.id).is_err());
        let restored = store
            .upsert_append_copy_item(Some(first.clip.id.clone()), "session", updated.clip.text)
            .unwrap();
        assert!(restored.was_inserted);
        assert_ne!(restored.clip.id, first.clip.id);
        assert_eq!(restored.clip_total_count, other.clip_total_count);
    }
}
