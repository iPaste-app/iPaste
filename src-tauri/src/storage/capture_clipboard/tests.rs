use super::*;
use crate::{clipboard::capture::image_png_bytes, support::hash_bytes};
use rusqlite::StatementStatus;
use tempfile::{tempdir, TempDir};

fn fixture() -> (TempDir, Store, Connection) {
    let dir = tempdir().unwrap();
    let store = Store {
        db_path: dir.path().join("history.sqlite"),
    };
    let db = store.connect().unwrap();
    store.migrate(&db).unwrap();
    (dir, store, db)
}

fn history(db: &Connection, count: u32) {
    db.execute(
        "WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n < ?1)
         INSERT INTO clips (id, clip_type, content_hash, preview_text, text, last_captured_at)
         SELECT printf('%03d', n), CASE n%5 WHEN 1 THEN 'link' WHEN 2 THEN 'html'
            WHEN 3 THEN 'file' WHEN 4 THEN 'color' ELSE 'text' END,
            n, '', zeroblob(1024), datetime(1700000000 - n, 'unixepoch') FROM seq",
        [count],
    )
    .unwrap();
}

fn image(store: &Store, db: &Connection) -> Vec<u8> {
    let bytes = image_png_bytes(960, 80, vec![200; 960 * 80 * 4]).unwrap();
    let hash = hash_bytes(&bytes);
    let path = store.save_image_bytes(&hash, &bytes).unwrap();
    db.execute(
        "INSERT INTO clips (id, clip_type, content_hash, preview_text, text, last_captured_at)
         VALUES ('photo', 'image', ?1, '', ?2, '2020-01-01T00:00:00Z')",
        params![hash, path],
    )
    .unwrap();
    bytes
}

#[test]
fn mixed_history_counts_every_type_and_ignores_pin_order() {
    let (_dir, store, db) = fixture();
    history(&db, 101);
    db.execute(
        "UPDATE clips SET clip_type='image' WHERE id IN
        ('002','020','021','030','031','050','051','100','101')",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE clips SET is_pinned=1, pin_order=99 WHERE id IN ('020','101')",
        [],
    )
    .unwrap();
    let ids = ["002", "020", "021", "030", "031", "050", "051", "100"];
    for (limit, len) in [(20, 2), (30, 4), (50, 6), (100, 8)] {
        assert_eq!(store.capture_clipboard_images(limit).unwrap(), ids[..len]);
    }
    for limit in [0, 19, 21, 99, 101, u32::MAX] {
        assert!(store.capture_clipboard_images(limit).is_err());
        assert!(store
            .capture_clipboard_image(limit, "002", true, ORIGINAL_LIMIT)
            .is_err());
    }
}

#[test]
fn timestamps_are_chronological_with_stable_ties_across_the_boundary() {
    let (_dir, store, db) = fixture();
    history(&db, 19);
    for (id, time) in [
        ("b", "2020-01-01T01:00:00.500+01:00"),
        ("a", "2020-01-01T00:00:00.500Z"),
        ("c", "2020-01-01T02:00:00.499+02:00"),
    ] {
        db.execute(
            "INSERT INTO clips (id,clip_type,content_hash,preview_text,text,last_captured_at)
            VALUES (?1,'image',?1,'','',?2)",
            [id, time],
        )
        .unwrap();
    }
    assert_eq!(store.capture_clipboard_images(20).unwrap(), ["a"]);
    assert_eq!(store.capture_clipboard_images(30).unwrap(), ["a", "b", "c"]);
}

#[test]
fn empty_window_is_not_backfilled_and_reads_cannot_bypass_it() {
    let (_dir, store, db) = fixture();
    assert!(store.capture_clipboard_images(20).unwrap().is_empty());
    history(&db, 20);
    let bytes = image(&store, &db);
    assert!(store.capture_clipboard_images(20).unwrap().is_empty());
    assert_eq!(store.capture_clipboard_images(30).unwrap(), ["photo"]);
    assert!(!store.image_dir().unwrap().join("thumbnails").exists());
    for thumb in [false, true] {
        assert!(store
            .capture_clipboard_image(20, "photo", thumb, ORIGINAL_LIMIT)
            .is_err());
    }
    assert_eq!(
        store
            .capture_clipboard_image(30, "photo", false, ORIGINAL_LIMIT)
            .unwrap(),
        bytes
    );
    db.execute("UPDATE clips SET clip_type='file' WHERE id='photo'", [])
        .unwrap();
    assert!(store
        .capture_clipboard_image(30, "photo", false, ORIGINAL_LIMIT)
        .is_err());
}

#[test]
fn thumbnail_cache_does_not_authorize_deleted_images() {
    let (_dir, store, db) = fixture();
    image(&store, &db);
    let thumb = || {
        store
            .capture_clipboard_image(20, "photo", true, ORIGINAL_LIMIT)
            .unwrap()
    };
    let first = std::thread::scope(|scope| {
        let concurrent = scope.spawn(thumb);
        let bytes = thumb();
        assert_eq!(bytes, concurrent.join().unwrap());
        bytes
    });
    assert_eq!(
        image_assets::encoded_image_info(&first).unwrap(),
        (image::ImageFormat::Png, 480, 40)
    );
    assert_eq!(first, thumb());
    store.delete_clip("photo".into()).unwrap();
    assert!(store
        .capture_clipboard_image(20, "photo", true, ORIGINAL_LIMIT)
        .is_err());
    assert!(store
        .capture_clipboard_image(20, "photo", false, ORIGINAL_LIMIT)
        .is_err());
}

#[test]
fn rejects_foreign_paths_mismatched_assets_and_redirected_cache() {
    let (dir, store, db) = fixture();
    let bytes = image(&store, &db);
    let root = store.image_dir().unwrap();
    let name = format!("{}.png", hash_bytes(&bytes));
    let other = root.join(format!("{}.png", "a".repeat(64)));
    fs::write(&other, &bytes).unwrap();
    fs::write(dir.path().join(&name), &bytes).unwrap();
    for path in [other, dir.path().join(&name), root.join("..").join(&name)] {
        db.execute("UPDATE clips SET text=?1", [path.to_str()])
            .unwrap();
        for thumb in [true, false] {
            assert!(store
                .capture_clipboard_image(20, "photo", thumb, ORIGINAL_LIMIT)
                .is_err());
        }
    }
    db.execute("UPDATE clips SET text=?1", [root.join(&name).to_str()])
        .unwrap();
    let cache = root.join("thumbnails");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), &cache).unwrap();
    #[cfg(not(unix))]
    fs::write(&cache, b"not a cache directory").unwrap();
    assert!(store
        .capture_clipboard_image(20, "photo", true, ORIGINAL_LIMIT)
        .is_err());
    assert!(!dir.path().join(format!("{name}.png")).exists());
}

#[test]
fn scan_is_index_bounded_without_sorting_or_writing_history() {
    let (_dir, store, db) = fixture();
    history(&db, 4096);
    let read = store.capture_history(100).unwrap();
    assert!(read.execute("DELETE FROM clips", []).is_err());
    let mut stmt = read.prepare(RECENT).unwrap();
    let mut rows = stmt.query([100]).unwrap();
    let mut count = 0;
    while rows.next().unwrap().is_some() {
        count += 1;
    }
    drop(rows);
    assert_eq!(count, 100);
    assert_eq!(stmt.get_status(StatementStatus::Sort), 0);
    assert!(stmt.get_status(StatementStatus::FullscanStep) <= 100);
    assert!(stmt.get_status(StatementStatus::VmStep) < 2000);
}

#[test]
fn originals_obey_remaining_batch_budget_and_icons_become_png() {
    let (_dir, store, db) = fixture();
    let original = image(&store, &db);
    let fetch = |budget| store.capture_clipboard_image(20, "photo", false, budget);
    let len = original.len() as u64;
    assert_eq!(fetch(len).unwrap(), original);
    assert_eq!(fetch(len - 1).unwrap_err(), CLIPBOARD_TOO_LARGE);
    assert_eq!(fetch(0).unwrap_err(), CLIPBOARD_TOO_LARGE);

    let mut ico = Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(16, 16)
        .write_to(&mut ico, image::ImageFormat::Ico)
        .unwrap();
    let hash = hash_bytes(ico.get_ref());
    let path = store.save_image_bytes(&hash, ico.get_ref()).unwrap();
    db.execute(
        "UPDATE clips SET text=?1, content_hash=?2",
        params![path, hash],
    )
    .unwrap();
    assert_eq!(store.capture_clipboard_images(20).unwrap(), ["photo"]);
    assert_eq!(
        image_assets::encoded_image_info(&fetch(ORIGINAL_LIMIT).unwrap()).unwrap(),
        (image::ImageFormat::Png, 16, 16)
    );
    assert_eq!(fs::read(path).unwrap(), ico.into_inner());
}
