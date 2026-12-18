use super::{CloudSettings, Outcome, Store};
use crate::{
    storage::add_column_if_missing,
    support::{hash_text, new_id},
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

pub(crate) fn migrate(db: &Connection) -> Result<(), String> {
    add_column_if_missing(db, "categories", "local_only", "INTEGER NOT NULL DEFAULT 0")?;
    db.execute_batch(include_str!("schema.sql"))
        .map_err(|e| e.to_string())?;
    add_column_if_missing(db, "cloud_binding", "enabled", "INTEGER NOT NULL DEFAULT 0")
}

impl Store {
    pub(crate) fn cloud_settings_with_conn(
        &self,
        db: &Connection,
    ) -> Result<CloudSettings, String> {
        db.query_row(
            "SELECT b.enabled,b.address,b.workspace,b.account IS NOT NULL,s.last_synced_at,
                    (SELECT count(*) FROM cloud_pending WHERE scope=b.scope),b.status,b.error
             FROM cloud_binding b LEFT JOIN cloud_spaces s USING(scope)",
            [],
            |r| {
                Ok(CloudSettings {
                    enabled: r.get(0)?,
                    has_api_key: r.get(3)?,
                    api_address: r.get(1)?,
                    workspace_id: r.get(2)?,
                    last_synced_at: r.get(4)?,
                    pending_count: r.get(5)?,
                    status: r.get(6)?,
                    error: r.get(7)?,
                })
            },
        )
        .map_err(|e| e.to_string())
    }
}

pub(super) struct Binding {
    pub scope: String,
    pub address: String,
    pub account: String,
    pub workspace: String,
}

impl Binding {
    pub fn new(address: String, workspace: String) -> Self {
        let scope = hash_text(&format!("1\n{address}\n{workspace}"));
        Self {
            scope,
            address,
            account: new_id(),
            workspace,
        }
    }
    pub fn read(db: &Connection) -> Outcome<Option<Self>> {
        Ok(db.query_row(
            "SELECT scope,address,account,workspace FROM cloud_binding WHERE enabled=1 AND account IS NOT NULL",
            [], |r| Ok(Self {
                scope:r.get(0)?, address:r.get(1)?, account:r.get(2)?, workspace:r.get(3)?,
            }),
        ).optional()?)
    }

    pub fn bind(&self, db: &mut Connection) -> Outcome<()> {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_enabled(&tx)?;
        let same = Self::read(&tx)?.is_some_and(|old| old.scope == self.scope);
        retire_key(&tx)?;
        tx.execute(
            "DELETE FROM cloud_retired_keys WHERE account=?1",
            [&self.account],
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO cloud_spaces(scope,device_id) VALUES(?1,?2)",
            params![self.scope, new_id()],
        )?;
        tx.execute(
            "UPDATE cloud_binding SET scope=?1,address=?2,account=?3,workspace=?4,
                   status='syncing',error=NULL WHERE singleton=1",
            params![self.scope, self.address, self.account, self.workspace],
        )?;
        if !same {
            // A new binding is always confirmed by the user. Never carry a previous
            // workspace's cursor or deletions over to the new one.
            tx.execute("INSERT INTO cloud_pending SELECT ?1,'category',id,lower(hex(randomblob(16))),'upsert'
                        FROM categories WHERE local_only=0 ON CONFLICT DO NOTHING", [&self.scope])?;
            tx.execute("INSERT INTO cloud_pending SELECT ?1,'categoryItem',i.id,lower(hex(randomblob(16))),'upsert'
                        FROM category_items i JOIN categories c ON c.id=i.category_id
                        WHERE c.local_only=0 AND i.clip_type IN ('text','link','color','html') ON CONFLICT DO NOTHING", [&self.scope])?;
            tx.execute(
                "UPDATE cloud_spaces SET cursor=0,pull_first=1 WHERE scope=?1",
                [&self.scope],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn begin_merge<'a>(&self, db: &'a mut Connection) -> Outcome<Transaction<'a>> {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx.execute(
            "UPDATE cloud_binding SET applying=1 WHERE enabled=1 AND scope=?1 AND account=?2",
            params![self.scope, self.account],
        )? != 1
        {
            return Err("WORKSPACE_MISMATCH".into());
        }
        Ok(tx)
    }
}

pub(super) fn require_enabled(db: &Connection) -> Outcome<()> {
    if !db.query_row("SELECT enabled FROM cloud_binding", [], |row| {
        row.get::<_, bool>(0)
    })? {
        return Err("DISCONNECTED".into());
    }
    Ok(())
}

// The switch controls transport, not the user's credentials or change log.
// Preserve a workspace mismatch across pauses; only a new probe clears it.
pub(super) fn set_enabled(db: &Connection, enabled: bool) -> Outcome<()> {
    db.execute(
        "UPDATE cloud_binding SET enabled=?1,
            status=CASE WHEN NOT ?1 OR account IS NULL THEN 'disconnected'
                        WHEN error='WORKSPACE_MISMATCH' THEN 'error' ELSE 'syncing' END,
            error=CASE WHEN error='WORKSPACE_MISMATCH' THEN error END",
        [enabled],
    )?;
    Ok(())
}

fn retire_key(db: &Connection) -> Outcome<()> {
    db.execute("INSERT OR IGNORE INTO cloud_retired_keys SELECT account FROM cloud_binding WHERE account IS NOT NULL",[])?;
    Ok(())
}

pub(super) fn disconnect(db: &mut Connection) -> Outcome<()> {
    let tx = db.transaction()?;
    retire_key(&tx)?;
    tx.execute("UPDATE cloud_binding SET scope=NULL,address='',account=NULL,workspace=NULL,enabled=0,status='disconnected',error=NULL", [])?;
    tx.commit()?;
    Ok(())
}

pub(super) fn local_count(db: &Connection) -> Outcome<usize> {
    Ok(db.query_row(
        "SELECT (SELECT COUNT(*) FROM categories WHERE local_only=0) +
        (SELECT COUNT(*) FROM category_items i JOIN categories c ON c.id=i.category_id
          WHERE c.local_only=0 AND i.clip_type IN ('text','link','color','html'))",
        [],
        |r| r.get(0),
    )?)
}

pub(super) fn set_status(db: &Connection, status: &str, error: Option<&str>) -> Outcome<()> {
    db.execute(
        "UPDATE cloud_binding SET status=?1,error=?2",
        params![status, error],
    )?;
    Ok(())
}

pub(super) fn finish_merge(tx: Transaction<'_>) -> Outcome<()> {
    tx.execute("UPDATE cloud_binding SET applying=0", [])?;
    tx.commit()?;
    Ok(())
}

pub(super) struct Pending {
    pub op: String,
    pub entity: String,
    pub id: String,
    pub action: String,
    pub base: i64,
}

pub(super) fn pending(db: &Connection, scope: &str, limit: i64) -> Outcome<Vec<Pending>> {
    let mut q=db.prepare("SELECT p.op,p.entity,p.id,p.action,coalesce(v.revision,0) FROM cloud_pending p
        LEFT JOIN cloud_versions v USING(scope,entity,id) WHERE p.scope=?1
        ORDER BY CASE WHEN p.action='delete' THEN 0 WHEN p.entity='category' THEN 1 ELSE 2 END, p.rowid LIMIT ?2")?;
    let rows = q.query_map(params![scope, limit], |r| {
        Ok(Pending {
            op: r.get(0)?,
            entity: r.get(1)?,
            id: r.get(2)?,
            action: r.get(3)?,
            base: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn pending_action(
    db: &Connection,
    scope: &str,
    entity: &str,
    id: &str,
) -> Outcome<Option<String>> {
    Ok(db
        .query_row(
            "SELECT action FROM cloud_pending WHERE scope=?1 AND entity=?2 AND id=?3",
            params![scope, entity, id],
            |r| r.get(0),
        )
        .optional()?)
}

pub(super) fn acknowledge(db: &Connection, scope: &str, op: &str) -> Outcome<bool> {
    Ok(db.execute(
        "DELETE FROM cloud_pending WHERE scope=?1 AND op=?2",
        params![scope, op],
    )? == 1)
}

pub(super) fn version(
    db: &Connection,
    scope: &str,
    entity: &str,
    id: &str,
) -> Outcome<(i64, bool)> {
    Ok(db
        .query_row(
            "SELECT revision,deleted FROM cloud_versions WHERE scope=?1 AND entity=?2 AND id=?3",
            params![scope, entity, id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or_default())
}

pub(super) fn record_version(
    db: &Connection,
    scope: &str,
    entity: &str,
    id: &str,
    revision: i64,
    deleted: bool,
) -> Outcome<()> {
    db.execute("INSERT INTO cloud_versions VALUES (?1,?2,?3,?4,?5) ON CONFLICT(scope,entity,id) DO UPDATE
        SET revision=excluded.revision,deleted=excluded.deleted WHERE excluded.revision>=cloud_versions.revision",
        params![scope,entity,id,revision,deleted])?;
    Ok(())
}
