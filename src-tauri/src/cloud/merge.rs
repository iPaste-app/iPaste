//! A remote delete must never cascade
//! through local-only attachments, or erase a concurrent unsent edit.
use super::protocol::{local_data, Change, Data, Record, CATEGORY, DELETE, ITEM, UPSERT};
use super::repository::{pending_action, record_version, version};
use super::Outcome;
use crate::{
    models::{is_syncable_clip_type, Category, CategoryItem},
    support::{new_id, now},
    Store,
};
use rusqlite::{params, Connection, OptionalExtension};

pub(super) struct Merge<'a> {
    pub store: &'a Store,
    pub db: &'a Connection,
    pub scope: &'a str,
}

impl Merge<'_> {
    pub fn apply(&self, change: &Change) -> Outcome<()> {
        let record = &change.record;
        let (entity, id) = (record.entity.as_str(), record.id.as_str());
        let (known, deleted) = version(self.db, self.scope, entity, id)?;
        if known > change.revision || (deleted && record.action != DELETE) {
            return Ok(());
        }
        let pending = pending_action(self.db, self.scope, entity, id)?;
        if known == change.revision {
            // On reconnect a full replay can encounter records that disappeared
            // locally while disconnected. Restore missing rows, but never replace
            // a newer local edit with an echo of its own base revision.
            let local = local_data(self.store, self.db, entity, id)?;
            if deleted {
                if local.is_some() {
                    self.delete(entity, id)?;
                }
                return Ok(());
            }
            if local.is_some() || pending.as_deref() == Some(DELETE) {
                if local == record.data && pending.as_deref() == Some(UPSERT) {
                    self.clear_pending(entity, id)?;
                }
                return Ok(());
            }
        }
        let data = record.decode()?;
        record_version(
            self.db,
            self.scope,
            entity,
            id,
            change.revision,
            record.action == DELETE,
        )?;
        if record.action == DELETE {
            self.delete(entity, id)?;
            return Ok(());
        }
        if pending.as_deref() == Some(DELETE) {
            return Ok(());
        }
        if pending.as_deref() == Some(UPSERT) {
            let local = local_data(self.store, self.db, entity, id)?;
            if local != record.data {
                self.retain(entity, id)?;
            }
            self.clear_pending(entity, id)?;
        }
        match data {
            Data::Category(c) => self.category(&c),
            Data::Item(i) => self.item(&i),
            Data::Delete => unreachable!(),
        }
    }

    pub fn resolve(&self, sent: &Record, current: &Change) -> Outcome<()> {
        self.apply(current)?;
        if sent.entity == ITEM && current.record.entity == ITEM && sent.id != current.record.id {
            // A canonical duplicate may already be behind the cursor. Never
            // discard a subsequent edit to the other local ID.
            let local = local_data(self.store, self.db, ITEM, &sent.id)?;
            if local.is_some() && local == sent.data {
                self.retain(ITEM, &sent.id)?;
                self.clear_pending(ITEM, &sent.id)?;
                self.db
                    .execute("DELETE FROM category_items WHERE id=?1", [&sent.id])?;
            }
        }
        Ok(())
    }

    fn clear_pending(&self, entity: &str, id: &str) -> Outcome<()> {
        self.db.execute(
            "DELETE FROM cloud_pending WHERE scope=?1 AND entity=?2 AND id=?3",
            params![self.scope, entity, id],
        )?;
        Ok(())
    }

    fn local_category(&self, id: &str) -> Outcome<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM categories WHERE id=?1 AND local_only=1)",
            [id],
            |r| r.get(0),
        )?)
    }
    fn local_item(&self, id: &str) -> Outcome<bool> {
        Ok(self.db.query_row("SELECT EXISTS(SELECT 1 FROM category_items i JOIN categories c ON c.id=i.category_id
            WHERE i.id=?1 AND (c.local_only=1 OR i.clip_type NOT IN ('text','link','color','html')))",[id],|r|r.get(0))?)
    }

    fn delete(&self, entity: &str, id: &str) -> Outcome<()> {
        if pending_action(self.db, self.scope, entity, id)?.as_deref() == Some(UPSERT) {
            self.retain(entity, id)?;
        }
        self.clear_pending(entity, id)?;
        if entity == ITEM {
            if !self.local_item(id)? {
                self.db
                    .execute("DELETE FROM category_items WHERE id=?1", [id])?;
            }
        } else if !self.local_category(id)? {
            let mut q=self.db.prepare("SELECT id FROM category_items WHERE category_id=?1 AND
                (clip_type NOT IN ('text','link','color','html') OR id IN
                (SELECT id FROM cloud_pending WHERE scope=?2 AND entity='categoryItem' AND action='upsert'))")?;
            let ids = q
                .query_map(params![id, self.scope], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for child in ids {
                self.retain(ITEM, &child)?;
                self.clear_pending(ITEM, &child)?;
            }
            self.db
                .execute("DELETE FROM categories WHERE id=?1", [id])?;
        }
        Ok(())
    }

    // Use a fresh ID for the local copy so a later remote tombstone cannot match it.
    fn retain(&self, entity: &str, id: &str) -> Outcome<()> {
        if entity == CATEGORY {
            self.db.execute("INSERT INTO categories(id,name,color,sort_order,created_at,updated_at,local_only)
               SELECT ?1,name || ' · ' || ?2,color,sort_order,created_at,updated_at,1 FROM categories WHERE id=?3 AND local_only=0",
               params![new_id(),self.retained_label()?,id])?;
            return Ok(());
        }
        let source: Option<(String, String)> = self
            .db
            .query_row(
                "SELECT category_id,content_hash FROM category_items WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((category, hash)) = source else {
            return Ok(());
        };
        if self.local_category(&category)? {
            return Ok(());
        }
        let label = self.retained_label()?;
        let target:Option<String>=self.db.query_row("SELECT id FROM categories WHERE local_only=1 AND name=?1
            AND NOT EXISTS(SELECT 1 FROM category_items WHERE category_id=categories.id AND content_hash=?2) LIMIT 1",
            params![label,hash],|r|r.get(0)).optional()?;
        let target = match target {
            Some(id) => id,
            None => {
                let retained = new_id();
                self.db.execute("INSERT INTO categories(id,name,color,sort_order,created_at,updated_at,local_only)
                    VALUES(?1,?2,'#64748B',(SELECT coalesce(max(sort_order),0)+1 FROM categories),?3,?3,1)",params![retained,label,now()])?;
                retained
            }
        };
        self.db.execute("INSERT INTO category_items(id,category_id,clip_snapshot_id,clip_type,content_hash,display_name,preview_text,text,sort_order,created_at,updated_at,sync_state,is_pinned,pin_order)
           SELECT ?1,?2,clip_snapshot_id,clip_type,content_hash,display_name,preview_text,text,sort_order,created_at,updated_at,'local',is_pinned,pin_order
           FROM category_items WHERE id=?3",params![new_id(),target,id])?;
        Ok(())
    }

    fn retained_label(&self) -> Outcome<&'static str> {
        let language = self.store.setting_value_with_conn(self.db, "language")?;
        Ok(match language.as_deref() {
            Some("zh-CN") => "本地保留",
            Some("zh-TW") => "本機保留",
            Some("ja") => "ローカルに保持",
            Some("ko") => "로컬 보관",
            Some("es") => "Solo local",
            Some("fr") => "Conservé localement",
            Some("de") => "Lokal gesichert",
            Some("it") => "Solo locale",
            Some("pt-BR") => "Mantido localmente",
            Some("ru") => "Локальные копии",
            Some("nl") => "Lokaal bewaard",
            Some("tr") => "Yerel kopyalar",
            Some("pl") => "Kopie lokalne",
            Some("th") => "เก็บไว้ในเครื่อง",
            Some("id") => "Salinan lokal",
            Some("vi") => "Bản sao cục bộ",
            _ => "Kept locally",
        })
    }

    fn category(&self, c: &Category) -> Outcome<()> {
        self.db.execute("INSERT INTO categories(id,name,color,sort_order,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6)
          ON CONFLICT(id) DO UPDATE SET name=excluded.name,color=excluded.color,sort_order=excluded.sort_order,updated_at=excluded.updated_at
          WHERE categories.local_only=0",
          params![c.id,c.name,c.color,c.sort_order,c.created_at,c.updated_at])?;
        Ok(())
    }

    fn item(&self, i: &CategoryItem) -> Outcome<()> {
        if self.local_item(&i.id)? || self.local_category(&i.category_id)? {
            return Ok(());
        }
        if pending_action(self.db, self.scope, CATEGORY, &i.category_id)?.as_deref() == Some(DELETE)
            || version(self.db, self.scope, CATEGORY, &i.category_id)?.1
        {
            return Ok(());
        }
        if !self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM categories WHERE id=?1)",
            [&i.category_id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err("PROTOCOL".into());
        }
        if let Some(other) = self.store.get_category_item_by_content_hash_with_conn(
            self.db,
            &i.category_id,
            &i.content_hash,
            Some(&i.id),
        )? {
            // A duplicate from two offline devices has different UUIDs. Converge
            // on the server ID without losing a local variant or breaking UNIQUE.
            if !is_syncable_clip_type(&other.clip_type)
                || other.text != i.text
                || other.display_name != i.display_name
                || other.is_pinned != i.is_pinned
            {
                self.retain(ITEM, &other.id)?;
            }
            self.clear_pending(ITEM, &other.id)?;
            self.db
                .execute("DELETE FROM category_items WHERE id=?1", [&other.id])?;
        }
        self.db.execute("INSERT INTO category_items(id,category_id,clip_snapshot_id,clip_type,content_hash,display_name,preview_text,text,sort_order,created_at,updated_at,sync_state,is_pinned,pin_order)
          VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,'synced',?12,?13)
          ON CONFLICT(id) DO UPDATE SET category_id=excluded.category_id,clip_snapshot_id=excluded.clip_snapshot_id,
          clip_type=excluded.clip_type,content_hash=excluded.content_hash,display_name=excluded.display_name,preview_text=excluded.preview_text,
          text=excluded.text,sort_order=excluded.sort_order,updated_at=excluded.updated_at,sync_state='synced',is_pinned=excluded.is_pinned,
          pin_order=CASE WHEN excluded.is_pinned=0 THEN NULL ELSE excluded.pin_order END",
          params![i.id,i.category_id,i.clip_snapshot_id,i.clip_type,i.content_hash,i.display_name,i.preview_text,i.text,i.sort_order,i.created_at,i.updated_at,i.is_pinned,i.pin_order])?;
        Ok(())
    }
}
