//! v1 is a wire contract, not a serialization of AppSnapshot or local sync flags.
use super::{repository::Pending, Outcome};
use crate::{
    models::{is_syncable_clip_type, Category, CategoryItem},
    storage::map_category,
    Store,
};
use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

pub(super) const CATEGORY: &str = "category";
pub(super) const ITEM: &str = "categoryItem";
pub(super) const UPSERT: &str = "upsert";
pub(super) const DELETE: &str = "delete";
const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

// The same allowlist guards both directions. Adding a field to a local model
// must not silently start uploading it to third-party servers.
fn wire_fields(entity: &str) -> &'static [&'static str] {
    match entity {
        CATEGORY => &["name", "color", "sortOrder", "createdAt", "updatedAt"],
        ITEM => &[
            "categoryId",
            "clipSnapshotId",
            "clipType",
            "contentHash",
            "displayName",
            "previewText",
            "text",
            "sortOrder",
            "createdAt",
            "updatedAt",
            "isPinned",
            "pinOrder",
        ],
        _ => &[],
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Request {
    pub workspace_id: String,
    pub device_id: String,
    pub cursor: i64,
    pub changes: Vec<Operation>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Operation {
    pub operation_id: String,
    pub base_revision: i64,
    #[serde(flatten)]
    pub record: Record,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Record {
    pub entity: String,
    pub action: String,
    pub id: String,
    #[serde(
        default,
        deserialize_with = "present_data",
        skip_serializing_if = "Option::is_none"
    )]
    pub data: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Response {
    pub workspace_id: String,
    pub cursor: i64,
    pub acknowledged: Vec<Ack>,
    pub changes: Vec<Change>,
    pub conflicts: Vec<Conflict>,
    pub has_more: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ack {
    pub operation_id: String,
    pub revision: i64,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Conflict {
    pub operation_id: String,
    pub current: Change,
}
#[derive(Debug, Deserialize)]
pub(super) struct Change {
    pub revision: i64,
    #[serde(flatten)]
    pub record: Record,
}

// An omitted data property is a tombstone. Explicit null is not a valid record.
fn present_data<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

pub(super) enum Data {
    Category(Category),
    Item(CategoryItem),
    Delete,
}

pub(super) fn local_data(
    store: &Store,
    db: &Connection,
    entity: &str,
    id: &str,
) -> Outcome<Option<Value>> {
    let mut value = match entity {
        CATEGORY => {
            let category = db
                .query_row(
                    "SELECT id,name,color,sort_order,created_at,updated_at FROM categories
                 WHERE id=?1 AND local_only=0",
                    [id],
                    map_category,
                )
                .optional()?;
            let Some(c) = category else { return Ok(None) };
            serde_json::to_value(c)?
        }
        ITEM => {
            let eligible = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM category_items i JOIN categories c ON i.category_id=c.id
                 WHERE i.id=?1 AND c.local_only=0 AND i.clip_type IN ('text','link','color','html'))",
                [id], |r|r.get::<_,bool>(0),
            )?;
            if !eligible {
                return Ok(None);
            }
            serde_json::to_value(store.get_category_item_with_conn(db, id)?)?
        }
        _ => return Err("PROTOCOL".into()),
    };
    if let Some(obj) = value.as_object_mut() {
        let fields = wire_fields(entity);
        obj.retain(|key, _| fields.contains(&key.as_str()));
        // Older SQLite rows used second precision or an explicit offset.
        for field in ["createdAt", "updatedAt"] {
            let timestamp = obj[field]
                .as_str()
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .ok_or("PROTOCOL")?;
            obj.insert(
                field.into(),
                Value::String(
                    timestamp
                        .with_timezone(&Utc)
                        .to_rfc3339_opts(SecondsFormat::Millis, true),
                ),
            );
        }
    }
    Ok(Some(value))
}

impl Operation {
    pub fn from_pending(store: &Store, db: &Connection, row: Pending) -> Outcome<Option<Self>> {
        let data = if row.action == DELETE {
            None
        } else {
            let Some(data) = local_data(store, db, &row.entity, &row.id)? else {
                return Ok(None);
            };
            Some(data)
        };
        Ok(Some(Self {
            operation_id: row.op,
            base_revision: row.base,
            record: Record {
                entity: row.entity,
                action: row.action,
                id: row.id,
                data,
            },
        }))
    }
}

fn valid_id(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}

impl Record {
    pub fn decode(&self) -> Outcome<Data> {
        if !valid_id(&self.id) || !matches!(self.entity.as_str(), CATEGORY | ITEM) {
            return Err("PROTOCOL".into());
        }
        if self.action == DELETE && self.data.is_none() {
            return Ok(Data::Delete);
        }
        let Some(Value::Object(mut obj)) = self.data.clone() else {
            return Err("PROTOCOL".into());
        };
        let fields = wire_fields(&self.entity);
        if self.action != UPSERT
            || obj.len() != fields.len()
            || fields.iter().any(|key| !obj.contains_key(*key))
        {
            return Err("PROTOCOL".into());
        }
        obj.insert("id".into(), Value::String(self.id.clone()));
        for field in ["createdAt", "updatedAt"] {
            let timestamp = obj.get(field).and_then(Value::as_str).ok_or("PROTOCOL")?;
            let date = DateTime::parse_from_rfc3339(timestamp).map_err(|_| "PROTOCOL")?;
            if date.offset().local_minus_utc() != 0
                || (timestamp != date.to_rfc3339_opts(SecondsFormat::Millis, true)
                    && timestamp != date.to_rfc3339_opts(SecondsFormat::Millis, false))
            {
                return Err("PROTOCOL".into());
            }
        }
        if !obj
            .get("sortOrder")
            .and_then(Value::as_i64)
            .is_some_and(|n| (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&n))
        {
            return Err("PROTOCOL".into());
        }
        if self.entity == CATEGORY {
            let category: Category = serde_json::from_value(Value::Object(obj))?;
            if category.name.trim().is_empty() {
                return Err("PROTOCOL".into());
            }
            return Ok(Data::Category(category));
        }
        obj.insert("syncState".into(), Value::String("synced".into()));
        let item: CategoryItem = serde_json::from_value(Value::Object(obj))?;
        if !is_syncable_clip_type(&item.clip_type)
            || !valid_id(&item.category_id)
            || !valid_id(&item.clip_snapshot_id)
            || item.content_hash.trim().is_empty()
            || item
                .pin_order
                .is_some_and(|n| !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&n))
        {
            return Err("PROTOCOL".into());
        }
        Ok(Data::Item(item))
    }
}

impl Request {
    pub fn record(&self, op: &str) -> Outcome<&Record> {
        self.changes
            .iter()
            .find(|c| c.operation_id == op)
            .map(|c| &c.record)
            .ok_or_else(|| "PROTOCOL".into())
    }
    pub fn validate(&self, page: &Response) -> Outcome<()> {
        if self.workspace_id != page.workspace_id {
            return Err("WORKSPACE_MISMATCH".into());
        }
        if page.changes.len() > 200 || (page.has_more && page.changes.is_empty()) {
            return Err("PROTOCOL".into());
        }
        let mut cursor = self.cursor;
        for change in &page.changes {
            if change.revision <= cursor || change.revision > MAX_SAFE_INTEGER {
                return Err("PROTOCOL".into());
            }
            change.record.decode()?;
            cursor = change.revision;
        }
        if cursor != page.cursor {
            return Err("PROTOCOL".into());
        }
        let mut seen = HashSet::new();
        let mut revisions = HashSet::new();
        for ack in &page.acknowledged {
            let sent = self.record(&ack.operation_id)?;
            // Never acknowledge an unrelated record or a write omitted from
            // a supposedly complete feed. Already delivered retries are valid.
            if !(1..=MAX_SAFE_INTEGER).contains(&ack.revision)
                || !seen.insert(&ack.operation_id)
                || !revisions.insert(ack.revision)
                || (ack.revision > page.cursor && !page.has_more)
                || (self.cursor < ack.revision
                    && ack.revision <= page.cursor
                    && !page
                        .changes
                        .iter()
                        .any(|c| c.revision == ack.revision && c.record == *sent))
            {
                return Err("PROTOCOL".into());
            }
        }
        for conflict in &page.conflicts {
            let local = self.record(&conflict.operation_id)?;
            let current = &conflict.current.record;
            if local.action == DELETE
                || !seen.insert(&conflict.operation_id)
                || !(1..=MAX_SAFE_INTEGER).contains(&conflict.current.revision)
            {
                return Err("PROTOCOL".into());
            }
            current.decode()?;
            if local.id == current.id && local.entity == current.entity {
                continue;
            }
            // The only legitimate cross-ID resolutions are a canonical duplicate
            // in the same category, or a parent category tombstone.
            let Some(data) = local.data.as_ref().filter(|_| local.entity == ITEM) else {
                return Err("PROTOCOL".into());
            };
            let parent_deleted = current.entity == CATEGORY
                && current.action == DELETE
                && data["categoryId"] == current.id;
            let duplicate = current.entity == ITEM
                && current.data.as_ref().is_some_and(|v| {
                    v["categoryId"] == data["categoryId"] && v["contentHash"] == data["contentHash"]
                });
            if !parent_deleted && !duplicate {
                return Err("PROTOCOL".into());
            }
        }
        if seen.len() != self.changes.len() {
            return Err("PROTOCOL".into());
        }
        Ok(())
    }
}
