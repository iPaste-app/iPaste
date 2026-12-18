use super::*;
use chrono::Duration as Days;
use rusqlite::params;
use std::fs;
use tempfile::{tempdir, TempDir};

fn fixture() -> (TempDir, Store) {
    let dir = tempdir().unwrap();
    let store = Store {
        db_path: dir.path().join("ipaste.sqlite3"),
    };
    store.migrate(&store.connect().unwrap()).unwrap();
    (dir, store)
}

fn image(store: &Store, id: &str, pinned: bool) -> std::path::PathBuf {
    let hash = crate::support::hash_bytes(id.as_bytes());
    let path = store.image_dir().unwrap().join(format!("{hash}.png"));
    fs::write(&path, b"image").unwrap();
    store.connect().unwrap().execute(
        "INSERT INTO clips (id,clip_type,content_hash,preview_text,text,last_captured_at,is_pinned)
         VALUES (?1,'image',?2,'',?3,?4,?5)",
        params![id, hash, path.to_str(), (Utc::now()-Days::days(20)).to_rfc3339(), pinned],
    ).unwrap();
    path
}

#[test]
fn safe_all_only_removes_owned_unused_files() {
    let (_dir, store) = fixture();
    let live = image(&store, "live", false);
    let saved = image(&store, "saved", false);
    store
        .create_category_with_clip("keep".into(), "#123456".into(), "saved".into())
        .unwrap();
    let orphan = image(&store, "orphan", false);
    store
        .connect()
        .unwrap()
        .execute("DELETE FROM clips WHERE id != 'live'", [])
        .unwrap();
    let dir = store.image_dir().unwrap();
    let unrelated = dir.join("personal.png");
    fs::write(&unrelated, b"keep").unwrap();
    fs::create_dir(dir.join("thumbnails")).unwrap();
    let thumb = dir.join("thumbnails").join(format!(
        "{}.png",
        live.file_name().unwrap().to_str().unwrap()
    ));
    fs::write(&thumb, b"thumb").unwrap();
    fs::create_dir(dir.join("file-previews")).unwrap();
    let preview =
        dir.join("file-previews")
            .join(format!("v1-{}-{}.failed", "b".repeat(64), "0".repeat(32)));
    fs::write(&preview, b"fail").unwrap();
    let before = usage(&store).unwrap();
    assert_eq!(
        (before.images, before.orphan_images, before.cache),
        (15, 5, 9)
    );
    cleanup(&store, CleanupTarget::SafeAll, None).unwrap();
    assert!(live.exists() && saved.exists() && unrelated.exists());
    assert!(!orphan.exists() && !thumb.exists() && !preview.exists());
    let after = usage(&store).unwrap();
    assert_eq!(
        (after.history.count, after.orphan_images, after.cache),
        (1, 0, 0)
    );
}

#[test]
fn confirmation_is_atomic_and_protects_pins() {
    let (_dir, store) = fixture();
    image(&store, "pin", true);
    image(&store, "old", false);
    assert_eq!(usage(&store).unwrap().expiring[&14], 1);
    assert!(store.update_settings(14, 0).is_err());
    assert_eq!(store.settings().unwrap().retention_days, 30);
    assert!(cleanup(&store, CleanupTarget::History, None).is_err());
    let stale = usage(&store).unwrap().history;
    store
        .connect()
        .unwrap()
        .execute(
            "UPDATE clips SET last_captured_at = datetime('now', '-21 days') WHERE id='old'",
            [],
        )
        .unwrap();
    assert!(cleanup(&store, CleanupTarget::History, Some(stale)).is_err());
    assert_eq!(usage(&store).unwrap().history.count, 1);
    store.update_settings(14, 1).unwrap();
    assert_eq!(usage(&store).unwrap().history.count, 0);
    let old = image(&store, "another", false);
    cleanup(
        &store,
        CleanupTarget::History,
        Some(usage(&store).unwrap().history),
    )
    .unwrap();
    daily_gc(&store).unwrap();
    assert!(!old.exists());
    assert_eq!(store.snapshot().unwrap().0.clips[0].id, "pin");
    assert_eq!(usage(&store).unwrap().images, 5);
    let next = image(&store, "next", false);
    cleanup(
        &store,
        CleanupTarget::History,
        Some(usage(&store).unwrap().history),
    )
    .unwrap();
    daily_gc(&store).unwrap();
    assert!(next.exists());
}

#[test]
fn compaction_preserves_live_rows_and_reclaims_free_pages() {
    let (_dir, store) = fixture();
    let db = store.connect().unwrap();
    db.execute_batch(
        "INSERT INTO doc_images VALUES ('keep','image/png',zeroblob(1024));
        INSERT INTO doc_images VALUES ('drop','image/png',zeroblob(1048576));
        DELETE FROM doc_images WHERE id='drop';",
    )
    .unwrap();
    assert!(database::free(&db).unwrap() > 0);
    cleanup(&store, CleanupTarget::Database, None).unwrap();
    assert_eq!(database::free(&db).unwrap(), 0);
    assert_eq!(
        db.query_row(
            "SELECT length(bytes) FROM doc_images WHERE id='keep'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1024
    );
}

#[test]
fn linked_cache_directories_are_not_traversed() {
    let (dir, store) = fixture();
    let cache = store.image_dir().unwrap().join("thumbnails");
    let external = dir.path().join(format!("{}.png.png", "a".repeat(64)));
    fs::write(&external, b"keep").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), cache).unwrap();
    #[cfg(windows)]
    if std::os::windows::fs::symlink_dir(dir.path(), cache).is_err() {
        return;
    }
    assert_eq!(usage(&store).unwrap().cache, 0);
    cleanup(&store, CleanupTarget::Cache, None).unwrap();
    assert!(external.exists());
}
