//! Snapshot local changes under a short write lock, do all network I/O outside
//! SQLite, then apply exactly one validated page in a new transaction.
use super::client::{self, Client};
use super::merge::Merge;
use super::protocol::{Operation, Request, Response, DELETE, ITEM};
use super::repository::{self, Binding};
use super::{credentials, Outcome, Probe, Store};
use crate::support::new_id;
use rusqlite::{params, Connection, TransactionBehavior};

pub(super) fn probe(store: &Store, address: &str, key: &str) -> Outcome<(Probe, Binding, String)> {
    let address = client::normalize(address)?;
    let db = store.connect()?;
    repository::require_enabled(&db)?;
    let key = match key.trim() {
        "" => {
            // An edited endpoint must never receive credentials from the old one.
            let saved = Binding::read(&db)?
                .filter(|b| b.address == address)
                .ok_or("INVALID_KEY")?;
            credentials::load(&saved.account)?
        }
        value => value.to_string(),
    };
    let client = Client::new(&address, &key)?;
    let workspace = client.discover()?;
    // Probe the sync route with a read-only request before accepting a target.
    repository::require_enabled(&db)?;
    let request = Request {
        workspace_id: workspace.clone(),
        device_id: new_id(),
        cursor: 0,
        changes: vec![],
    };
    request.validate(&client.sync(&request)?)?;
    let probe = Probe {
        workspace_id: workspace.clone(),
        local_count: repository::local_count(&db)?,
    };
    Ok((probe, Binding::new(address, workspace), key))
}

pub(super) struct Configuration {
    pub address: String,
    pub key: String,
    pub workspace: String,
}

pub(super) fn configure(
    store: &Store,
    config: Configuration,
    cancelled: impl Fn() -> bool,
) -> Outcome<()> {
    let (_, binding, key) = probe(store, &config.address, &config.key)?;
    if cancelled() {
        return Err("CANCELLED".into());
    }
    if binding.workspace != config.workspace {
        return Err("WORKSPACE_MISMATCH".into());
    }
    let mut db = store.connect()?;
    save_binding(&mut db, &binding, &key)?;
    let _ = cleanup_credentials(&db);
    Ok(())
}

fn save_binding(db: &mut Connection, binding: &Binding, key: &str) -> Outcome<()> {
    // Stage the reference first so even a crash between a native keychain
    // write and the SQLite commit leaves a recoverable cleanup record.
    db.execute(
        "INSERT INTO cloud_retired_keys VALUES(?1)",
        [&binding.account],
    )?;
    credentials::save(&binding.account, key)?;
    binding.bind(db)
}

pub(super) fn disconnect(store: &Store) -> Outcome<()> {
    let mut db = store.connect()?;
    repository::disconnect(&mut db)?;
    cleanup_credentials(&db)
}

pub(super) fn cleanup_credentials(db: &Connection) -> Outcome<()> {
    let ids = db
        .prepare("SELECT account FROM cloud_retired_keys")?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for account in ids {
        credentials::remove(&account)?;
        db.execute(
            "DELETE FROM cloud_retired_keys WHERE account=?1",
            [&account],
        )?;
    }
    Ok(())
}

pub(super) fn run(
    store: &Store,
    binding: &Binding,
    cancelled: impl Fn() -> bool,
    mut notify: impl FnMut(),
) -> Outcome<()> {
    let key = credentials::load(&binding.account)?;
    let client = Client::new(&binding.address, &key)?;
    let mut db = store.connect()?;
    let mut recovered = false;
    loop {
        let request = prepare(store, &mut db, binding)?;
        if cancelled() {
            return Err("CANCELLED".into());
        }
        let response = match client.sync(&request) {
            Ok(page) => page,
            Err(code) if code == "CURSOR_EXPIRED" && request.cursor > 0 && !recovered => {
                recovered = true;
                reset_cursor(&db, binding)?;
                continue;
            }
            Err(code) => return Err(code.into()),
        };
        if cancelled() {
            return Err("CANCELLED".into());
        }
        let more = commit(store, &mut db, binding, &request, &response)?;
        if !response.changes.is_empty() || !request.changes.is_empty() {
            notify();
        }
        if !more {
            return Ok(());
        }
    }
}

fn reset_cursor(db: &Connection, binding: &Binding) -> Outcome<()> {
    // Do not discard versions or a frozen request. Operation IDs and payloads
    // survive a lost reply, even when the server also expires the old cursor.
    db.execute(
        "UPDATE cloud_spaces SET cursor=0,pull_first=1 WHERE scope=?1",
        [&binding.scope],
    )?;
    Ok(())
}

fn prepare(store: &Store, db: &mut Connection, binding: &Binding) -> Outcome<Request> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let scope = &binding.scope;
    let (device_id, cursor, pull_first, batch): (String, i64, bool, Option<String>) = tx
        .query_row(
            "SELECT device_id,cursor,pull_first,batch FROM cloud_spaces WHERE scope=?1",
            [scope],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
    let mut request = Request {
        workspace_id: binding.workspace.clone(),
        device_id,
        cursor,
        changes: vec![],
    };
    if !pull_first {
        if let Some(batch) = batch {
            request.changes = serde_json::from_str(&batch)?;
        } else {
            // Keep ordinary batches small even when many saved entries contain
            // long snippets. A single larger item is still sent on its own.
            const BATCH_TARGET_BYTES: usize = 1024 * 1024;
            let mut size = 0;
            for row in repository::pending(&tx, scope, 100)? {
                let op = row.op.clone();
                if let Some(operation) = Operation::from_pending(store, &tx, row)? {
                    size += serde_json::to_vec(&operation)?.len();
                    if !request.changes.is_empty() && size > BATCH_TARGET_BYTES {
                        break;
                    }
                    request.changes.push(operation);
                } else {
                    // The item is no longer eligible (e.g. its parent was removed).
                    repository::acknowledge(&tx, scope, &op)?;
                }
            }
            if !request.changes.is_empty() {
                tx.execute(
                    "UPDATE cloud_spaces SET batch=?2 WHERE scope=?1",
                    params![scope, serde_json::to_string(&request.changes)?],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(request)
}

fn commit(
    store: &Store,
    db: &mut Connection,
    binding: &Binding,
    request: &Request,
    page: &Response,
) -> Outcome<bool> {
    request.validate(page)?;
    let tx = binding.begin_merge(db)?;
    let scope = &binding.scope;
    let merge = Merge {
        store,
        db: &tx,
        scope,
    };
    for ack in &page.acknowledged {
        let record = request.record(&ack.operation_id)?;
        // Only remove the exact operation that was sent, never a newer local
        // edit to the same ID. Own echoed changes are skipped via revision.
        let current = repository::acknowledge(&tx, scope, &ack.operation_id)?;
        if current && record.entity == ITEM && record.action != DELETE {
            tx.execute(
                "UPDATE category_items SET sync_state='synced' WHERE id=?1",
                [&record.id],
            )?;
        }
        repository::record_version(
            &tx,
            scope,
            &record.entity,
            &record.id,
            ack.revision,
            record.action == DELETE,
        )?;
    }
    for change in &page.changes {
        merge.apply(change)?;
    }
    for conflict in &page.conflicts {
        merge.resolve(request.record(&conflict.operation_id)?, &conflict.current)?;
        repository::acknowledge(&tx, scope, &conflict.operation_id)?;
    }
    tx.execute("UPDATE cloud_spaces SET cursor=?2,pull_first=?3,batch=CASE WHEN ?4 THEN NULL ELSE batch END WHERE scope=?1",
        params![scope,page.cursor,page.has_more,!request.changes.is_empty()])?;
    let more = page.has_more
        || tx.query_row(
            "SELECT batch IS NOT NULL OR EXISTS(SELECT 1 FROM cloud_pending WHERE scope=?1)
         FROM cloud_spaces WHERE scope=?1",
            [scope],
            |r| r.get::<_, bool>(0),
        )?;
    repository::finish_merge(tx)?;
    Ok(more)
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
