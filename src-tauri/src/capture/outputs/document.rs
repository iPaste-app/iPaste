use super::err;
use crate::{
    support::{hash_bytes, new_id, now},
    Store,
};
use rusqlite::{params, TransactionBehavior};
use serde::Serialize;
use serde_json::json;

#[derive(Clone, Serialize)]
pub(super) struct ImageInserted {
    pub(super) id: String,
    pub(super) src: String,
    pub(super) occurrences: usize,
}

// Insert into the latest body, not a stale copy returned with the picker list. Image and
// reference commit together so a trashed or removed note can never leave an orphan PNG.
pub(super) fn insert(store: &Store, target: &str, png: &[u8]) -> Result<ImageInserted, String> {
    let src = hash_bytes(png);
    let node = json!({ "type": "image", "attrs": { "src": src, "alt": "" } });
    let mut db = store.connect()?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(err)?;
    let id = if target == "new" {
        new_id()
    } else {
        target.to_owned()
    };
    if target == "new" {
        let title = chrono::Local::now()
            .format("iPaste %Y-%m-%d %H:%M:%S")
            .to_string();
        let body = json!({ "type": "doc", "content": [node, { "type": "paragraph" }] });
        tx.execute(
            "INSERT INTO documents(id,title,body,plain,created,updated) VALUES(?1,?2,?3,'',?4,?4)",
            params![id, title, body.to_string(), now()],
        )
        .map_err(err)?;
    } else {
        let updated = tx
            .execute(
                "UPDATE documents SET body=json_insert(body, '$.content[#]', json(?2)), updated=?3
             WHERE id=?1 AND deleted=0 AND json_type(body, '$.content')='array'",
                params![id, node.to_string(), now()],
            )
            .map_err(err)?;
        if updated != 1 {
            return Err("DOC_UNAVAILABLE".into());
        }
    }
    tx.execute(
        "INSERT OR IGNORE INTO doc_images(id,mime,bytes) VALUES(?1,'image/png',?2)",
        params![src, png],
    )
    .map_err(err)?;
    // The editor may already have loaded the committed body before it receives the event.
    let occurrences = tx
        .query_row(
            "SELECT count(*) FROM documents d, json_each(d.body, '$.content') n
         WHERE d.id=?1 AND json_extract(n.value, '$.type')='image'
         AND json_extract(n.value, '$.attrs.src')=?2",
            params![id, src],
            |row| row.get(0),
        )
        .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(ImageInserted {
        id,
        src,
        occurrences,
    })
}
