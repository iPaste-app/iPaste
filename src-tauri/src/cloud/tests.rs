use super::{
    repository::{self, Binding},
    Store,
};
use crate::models::CategoryWithItem;
use rusqlite::{params, Connection};

pub(super) struct Fixture {
    pub store: Store,
    pub db: Connection,
    pub binding: Binding,
    pub dir: tempfile::TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("local.sqlite")).unwrap();
        let mut db = store.connect().unwrap();
        db.execute("DELETE FROM clips", []).unwrap();
        let binding = Binding::new("https://sync.example.com".into(), "ws-notes".into());
        repository::set_enabled(&db, true).unwrap();
        binding.bind(&mut db).unwrap();
        Self {
            store,
            db,
            binding,
            dir,
        }
    }
    pub fn save(&self) -> CategoryWithItem {
        self.clip("saved", "text");
        self.store
            .create_category_with_clip("Notes".into(), "#0D9488".into(), "saved".into())
            .unwrap()
    }
    pub fn clip(&self, id: &str, kind: &str) {
        self.db
            .execute(
                "INSERT INTO clips (id,clip_type,content_hash,preview_text,text,last_captured_at)
          VALUES(?1,?2,?1,?1,?1,'2026-01-01T01:00:00.000Z')",
                params![id, kind],
            )
            .unwrap();
    }
    pub fn count(&self) -> usize {
        self.store
            .cloud_settings_with_conn(&self.db)
            .unwrap()
            .pending_count
    }
}

#[test]
fn snapshots_do_not_depend_on_history_or_share_unsaved_content() {
    let f = Fixture::new();
    let saved = f.save();
    f.store.delete_clip("saved".into()).unwrap();
    let copy = f
        .store
        .create_category_from(
            "Shared".into(),
            "#445566".into(),
            saved.item.id.clone(),
            true,
        )
        .unwrap();
    assert_eq!(copy.item.text, "saved");
    assert_ne!(saved.item.id, copy.item.id);
    let category = f
        .store
        .create_category("New".into(), "#445566".into())
        .unwrap();
    let copied = f
        .store
        .add_to_category_from(saved.item.id, category.id, true)
        .unwrap();
    assert_eq!(copied.clip_snapshot_id, "saved");
    f.clip("history-only", "text");
    f.store
        .set_clip_pinned("history-only".into(), "history".into(), true)
        .unwrap();
    assert_eq!(f.count(), 6);
}

#[test]
fn local_writes_and_the_outbox_rollback_together() {
    let mut f = Fixture::new();
    let saved = f.save();
    assert_eq!(f.count(), 2);
    let tx = f.db.transaction().unwrap();
    tx.execute("DELETE FROM categories WHERE id=?1", [saved.category.id])
        .unwrap();
    let rows = repository::pending(&tx, &f.binding.scope, -1).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].action, "delete");
    tx.rollback().unwrap();
    assert_eq!(f.count(), 2);
    assert_eq!(f.store.list_category_items().unwrap().len(), 1);
}

#[test]
fn sync_defaults_to_off_and_inactive_bindings_cannot_probe_or_merge() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().join("local.sqlite")).unwrap();
    let mut db = store.connect().unwrap();
    let binding = Binding::new("https://sync.example.com".into(), "ws-notes".into());
    let settings = store.settings().unwrap().cloud;
    assert!(!settings.enabled && !settings.has_api_key);
    assert!(binding.bind(&mut db).is_err());
    // Invalid credentials ensure a regression cannot make a network request.
    assert!(
        matches!(super::engine::probe(&store, &binding.address, "invalid key"), Err(e) if e.0 == "DISCONNECTED")
    );
    repository::set_enabled(&db, true).unwrap();
    let settings = store.settings().unwrap().cloud;
    assert!(settings.enabled && !settings.has_api_key);
    assert!(Binding::read(&db).unwrap().is_none());
    binding.bind(&mut db).unwrap();
    repository::set_enabled(&db, false).unwrap();
    assert!(binding.begin_merge(&mut db).is_err());
    assert!(Binding::read(&db).unwrap().is_none());
    let settings = store.settings().unwrap().cloud;
    assert!(!settings.enabled && settings.has_api_key);
    assert_eq!(settings.api_address, binding.address);
    assert_eq!(settings.status, "disconnected");
}

#[test]
fn pausing_does_not_clear_a_workspace_mismatch() {
    let f = Fixture::new();
    repository::set_status(&f.db, "error", Some("WORKSPACE_MISMATCH")).unwrap();
    repository::set_enabled(&f.db, false).unwrap();
    repository::set_enabled(&f.db, true).unwrap();
    let settings = f.store.settings().unwrap().cloud;
    assert_eq!(settings.status, "error");
    assert_eq!(settings.error.as_deref(), Some("WORKSPACE_MISMATCH"));
}

#[test]
fn credentials_stay_private_and_pending_deletes_stay_in_their_workspace() {
    let mut f = Fixture::new();
    let settings = serde_json::to_string(&f.store.settings().unwrap()).unwrap();
    assert!(!settings.contains(&f.binding.account) && !settings.contains("\"apiKey\""));
    let saved = f.save();
    f.store.delete_category(saved.category.id.clone()).unwrap();
    assert_eq!(f.count(), 1);
    let other = Binding::new(
        "https://other.example.com".into(),
        f.binding.workspace.clone(),
    );
    other.bind(&mut f.db).unwrap();
    assert_eq!(f.count(), 0);
    assert!(f.binding.begin_merge(&mut f.db).is_err());
    assert_eq!(
        repository::pending(&f.db, &f.binding.scope, -1).unwrap()[0].id,
        saved.category.id
    );
    repository::disconnect(&mut f.db).unwrap();
    let settings = f.store.settings().unwrap().cloud;
    assert!(!settings.enabled && !settings.has_api_key);
    assert!(settings.api_address.is_empty());
}
