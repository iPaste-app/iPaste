use super::{captured_item_from_encoded_image, document};
use crate::{clipboard::capture::image_png_bytes, documents, Store};

fn png(color: u8) -> Vec<u8> {
    image_png_bytes(2, 1, vec![color; 8]).unwrap()
}

#[test]
fn category_is_deduplicated_without_creating_history() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().join("db")).unwrap();
    let before = store.snapshot().unwrap().0.all_count;
    let image = || captured_item_from_encoded_image(png(42)).unwrap();
    assert!(store.save_category_image("missing", None, image()).is_err());
    let first = store
        .save_category_image("new", Some("截图".into()), image())
        .unwrap();
    let second = store
        .save_category_image(&first.category_id, None, image())
        .unwrap();
    assert_eq!(first.id, second.id);
    assert_eq!(std::fs::read(&first.text).unwrap(), png(42));
    assert_eq!(store.snapshot().unwrap().0.all_count, before);
}

#[test]
fn document_insertion_keeps_other_blocks_and_never_orphans_an_image() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().join("db")).unwrap();
    let first = document::insert(&store, "new", &png(80)).unwrap();
    let mut note = documents::load(&store, &first.id).unwrap();
    note.plain = "Retain this text".into();
    note.body["content"][1]["content"] = serde_json::json!([{"type":"text", "text":note.plain}]);
    documents::save(&store, &note, false).unwrap();
    let second = document::insert(&store, &first.id, &png(80)).unwrap();
    assert_eq!(second.occurrences, 2);
    let saved = documents::load(&store, &first.id).unwrap();
    assert_eq!(saved.body["content"][1], note.body["content"][1]);
    assert_eq!(saved.body["content"][2]["attrs"]["src"], first.src);
    assert_eq!(saved.plain, note.plain);
    let conn = store.connect().unwrap();
    conn.execute("UPDATE documents SET deleted=1 WHERE id=?1", [&first.id])
        .unwrap();
    assert!(document::insert(&store, &first.id, &png(88)).is_err());
    let images: usize = conn
        .query_row("SELECT count(*) FROM doc_images", [], |r| r.get(0))
        .unwrap();
    assert_eq!(images, 1);
}
