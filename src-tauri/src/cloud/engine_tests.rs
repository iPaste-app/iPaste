use super::*;
use crate::cloud::{
    protocol::{Ack, Change, Conflict, Record, Response, CATEGORY},
    tests::Fixture,
};
use serde_json::json;

impl Fixture {
    fn next(&mut self) -> Request {
        prepare(&self.store, &mut self.db, &self.binding).unwrap()
    }
    fn receive(&mut self, request: &Request, response: &Response) -> Outcome<bool> {
        commit(&self.store, &mut self.db, &self.binding, request, response)
    }
    fn start_v1() -> Self {
        let mut f = Self::new();
        let initial = f.next();
        let empty = accepted(&initial);
        f.receive(&initial, &empty).unwrap();
        f
    }
}
fn accepted(request: &Request) -> Response {
    let mut changes = vec![];
    let mut acknowledged = vec![];
    let mut cursor = request.cursor;
    for op in &request.changes {
        cursor += 1;
        acknowledged.push(Ack {
            operation_id: op.operation_id.clone(),
            revision: cursor,
        });
        changes.push(Change {
            revision: cursor,
            record: op.record.clone(),
        });
    }
    Response {
        workspace_id: request.workspace_id.clone(),
        cursor,
        acknowledged,
        changes,
        conflicts: vec![],
        has_more: false,
    }
}

#[test]
fn actual_documentation_examples_are_valid_wire_messages() {
    for pair in [
        "01-create",
        "02-pull",
        "03-merge",
        "04-stale",
        "05-delete",
        "06-orphan",
        "07-replay",
    ] {
        let read = |suffix: &str| {
            std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../docs/sync/examples/{pair}.{suffix}.json")),
            )
            .unwrap()
        };
        let request: Request = serde_json::from_str(&read("request")).unwrap();
        for op in &request.changes {
            op.record.decode().unwrap();
        }
        let response: Response = serde_json::from_str(&read("response")).unwrap();
        request.validate(&response).unwrap();
    }
}

#[test]
fn a_lost_response_replays_the_same_operation_even_after_edits_and_restart() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    let first = f.next();
    assert_eq!(first.changes.len(), 2);
    let serialized = serde_json::to_value(&first).unwrap();
    assert!(!serialized.to_string().contains("syncState"));
    f.store
        .update_clip_content(
            saved.item.id.clone(),
            "category".into(),
            "newer text".into(),
        )
        .unwrap();
    let retry = prepare(&f.store, &mut f.store.connect().unwrap(), &f.binding).unwrap();
    assert_eq!(serialized, serde_json::to_value(&retry).unwrap());
    assert!(f.receive(&first, &accepted(&first)).unwrap());
    let next = f.next();
    assert_eq!(next.changes.len(), 1);
    assert_eq!(next.changes[0].base_revision, 2);
    assert_eq!(
        next.changes[0].record.data.as_ref().unwrap()["text"],
        "newer text"
    );
    assert_ne!(next.changes[0].operation_id, first.changes[1].operation_id);
    assert!(!f.receive(&next, &accepted(&next)).unwrap());
    assert!(f.next().changes.is_empty());
}

#[test]
fn pagination_does_not_advance_to_the_largest_ack_and_deletes_survive() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    let upload = f.next();
    f.store.remove_category_item(saved.item.id.clone()).unwrap();
    let mut page = accepted(&upload);
    let last = page.changes.pop().unwrap();
    page.cursor = 1;
    page.has_more = true;
    assert!(f.receive(&upload, &page).unwrap());
    let continuation = f.next();
    assert!(continuation.changes.is_empty());
    assert_eq!(continuation.cursor, 1);
    let second = Response {
        cursor: 2,
        changes: vec![last],
        ..accepted(&continuation)
    };
    f.receive(&continuation, &second).unwrap();
    let delete = f.next();
    assert_eq!(delete.changes[0].record.action, "delete");
    assert_eq!(delete.changes[0].record.id, saved.item.id);
    assert_eq!(delete.changes[0].base_revision, 2);
    assert!(f.store.list_category_items().unwrap().is_empty());
}

#[test]
fn bad_receipts_and_invalid_remote_records_do_not_advance_the_cursor() {
    let mut f = Fixture::start_v1();
    f.save();
    let request = f.next();
    let mut wrong = accepted(&request);
    wrong.acknowledged.pop();
    assert!(f.receive(&request, &wrong).is_err());
    let mut wrong = accepted(&request);
    wrong.workspace_id = "someone-else".into();
    assert_eq!(
        f.receive(&request, &wrong).unwrap_err().0,
        "WORKSPACE_MISMATCH"
    );
    let mut wrong = accepted(&request);
    wrong.changes[1].record.data.as_mut().unwrap()["clipType"] = json!("file");
    assert!(f.receive(&request, &wrong).is_err());
    let mut broken = accepted(&request);
    let mut orphan = broken.changes[1].record.clone();
    orphan.id = "orphan".into();
    orphan.data.as_mut().unwrap()["categoryId"] = json!("unknown");
    broken.changes.push(Change {
        record: orphan,
        revision: 3,
    });
    broken.cursor = 3;
    assert!(f.receive(&request, &broken).is_err());
    assert_eq!(f.count(), 2);
    assert_eq!(f.next().cursor, 0);
}

#[test]
fn remote_delete_retains_an_unsent_local_edit_and_never_uploads_it() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    let first = f.next();
    f.receive(&first, &accepted(&first)).unwrap();
    let pull = f.next();
    f.store
        .update_clip_content(saved.item.id, "category".into(), "offline edit".into())
        .unwrap();
    let tombstone = Record {
        entity: CATEGORY.into(),
        action: DELETE.into(),
        id: saved.category.id,
        data: None,
    };
    let page = Response {
        cursor: 3,
        changes: vec![Change {
            revision: 3,
            record: tombstone,
        }],
        ..accepted(&pull)
    };
    f.receive(&pull, &page).unwrap();
    assert_eq!(
        f.store.list_category_items().unwrap()[0].text,
        "offline edit"
    );
    assert_eq!(repository::local_count(&f.db).unwrap(), 0);
    assert!(f.next().changes.is_empty());
}

#[test]
fn competing_edits_keep_a_local_copy_and_apply_server_version_not_clock_time() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    let first = f.next();
    f.receive(&first, &accepted(&first)).unwrap();
    f.store
        .update_clip_content(
            saved.item.id.clone(),
            "category".into(),
            "offline edit".into(),
        )
        .unwrap();
    let edit = f.next();
    let mut remote = first.changes[1].record.clone();
    remote.data.as_mut().unwrap()["updatedAt"] = json!("2000-01-01T00:00:00.000Z");
    let page = Response {
        cursor: 3,
        workspace_id: edit.workspace_id.clone(),
        acknowledged: vec![],
        has_more: false,
        conflicts: vec![Conflict {
            operation_id: edit.changes[0].operation_id.clone(),
            current: Change {
                revision: 3,
                record: remote.clone(),
            },
        }],
        changes: vec![Change {
            revision: 3,
            record: remote,
        }],
    };
    f.receive(&edit, &page).unwrap();
    assert_eq!(
        f.store
            .get_category_item_with_conn(&f.db, &saved.item.id)
            .unwrap()
            .text,
        "saved"
    );
    assert!(f
        .store
        .list_category_items()
        .unwrap()
        .iter()
        .any(|i| i.text == "offline edit"));
    assert_eq!(repository::local_count(&f.db).unwrap(), 2);
    assert_eq!(f.count(), 0);
}

#[test]
fn expired_cursor_replays_without_forgetting_unsent_ops_or_reapplying_old_versions() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    let first = f.next();
    f.receive(&first, &accepted(&first)).unwrap();
    f.store.remove_category_item(saved.item.id).unwrap();
    let delete = f.next();
    reset_cursor(&f.db, &f.binding).unwrap();
    let replay = f.next();
    assert_eq!(replay.cursor, 0);
    assert!(replay.changes.is_empty());
    let mut page = accepted(&first);
    page.acknowledged.clear();
    f.receive(&replay, &page).unwrap();
    assert!(f.store.list_category_items().unwrap().is_empty());
    assert_eq!(
        f.next().changes[0].operation_id,
        delete.changes[0].operation_id
    );
}

#[test]
fn two_offline_devices_converge_on_the_same_content_id_and_reconnect_without_reuploading() {
    let mut a = Fixture::start_v1();
    let mut b = Fixture::new();
    let parent = a
        .store
        .create_category("Notes".into(), "#0D9488".into())
        .unwrap();
    let insert = a.next();
    let mut page = accepted(&insert);
    a.receive(&insert, &page).unwrap();
    page.acknowledged.clear();
    let pull = b.next();
    b.receive(&pull, &page).unwrap();
    assert_eq!(b.count(), 0);
    for device in [&a, &b] {
        device.clip("same-hash", "text");
        device
            .store
            .add_clip_to_category("same-hash".into(), parent.id.clone())
            .unwrap();
    }
    let a_write = a.next();
    let b_write = b.next();
    assert_ne!(a_write.changes[0].record.id, b_write.changes[0].record.id);
    let mut second = accepted(&a_write);
    a.receive(&a_write, &second).unwrap();
    second.acknowledged.clear();
    second.conflicts.push(Conflict {
        operation_id: b_write.changes[0].operation_id.clone(),
        current: Change {
            revision: 2,
            record: a_write.changes[0].record.clone(),
        },
    });
    b.receive(&b_write, &second).unwrap();
    assert_eq!(b.count(), 0);
    assert_eq!(
        b.store.list_category_items().unwrap()[0].id,
        a_write.changes[0].record.id
    );

    // Disconnection is not a destructive remote operation. If a local copy
    // vanished while offline, the next confirmed merge can download it again.
    repository::disconnect(&mut b.db).unwrap();
    b.store
        .remove_category_item(a_write.changes[0].record.id.clone())
        .unwrap();
    repository::set_enabled(&b.db, true).unwrap();
    b.binding.bind(&mut b.db).unwrap();
    let replay = b.next();
    assert_eq!(replay.cursor, 0);
    page.changes.extend(second.changes);
    page.cursor = 2;
    assert!(!b.receive(&replay, &page).unwrap());
    assert_eq!(b.store.list_category_items().unwrap().len(), 1);
    assert!(b.next().changes.is_empty());
}

#[test]
fn hostile_or_malformed_feeds_do_not_acknowledge_pending_data() {
    let mut f = Fixture::start_v1();
    f.save();
    let upload = f.next();
    let mut page = accepted(&upload);
    page.acknowledged[1].revision = 1;
    assert!(upload.validate(&page).is_err());
    let mut page = accepted(&upload);
    page.changes[0].record.id = "different".into();
    assert!(upload.validate(&page).is_err());
    let mut page = accepted(&upload);
    page.changes[1]
        .record
        .data
        .as_mut()
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("pinOrder");
    assert!(upload.validate(&page).is_err());
    let invalid: Record = serde_json::from_value(
        json!({"entity":"category","id":"id","action":"delete","data":null}),
    )
    .unwrap();
    assert!(invalid.decode().is_err());
    assert_eq!(f.count(), 2);
}

#[test]
fn large_initial_uploads_are_bounded_and_old_timestamp_precision_is_normalized() {
    let mut f = Fixture::start_v1();
    f.db.execute_batch("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<103)
        INSERT INTO categories(id,name,color,sort_order,created_at,updated_at)
        SELECT 'id-'||x,'cat-'||x,'#123456',x,'2025-01-01T03:00:00+03:00','2025-01-01T00:00:00Z' FROM n").unwrap();
    let batch = f.next();
    assert_eq!(batch.changes.len(), 100);
    assert_eq!(
        batch.changes[0].record.data.as_ref().unwrap()["createdAt"],
        "2025-01-01T00:00:00.000Z"
    );
    assert!(f.receive(&batch, &accepted(&batch)).unwrap());
    let rest = f.next();
    assert_eq!(rest.changes.len(), 3);
    assert!(!f.receive(&rest, &accepted(&rest)).unwrap());
    assert_eq!(f.count(), 0);
}

#[test]
fn pausing_and_resuming_keeps_the_cursor_and_edits_made_while_paused() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    let initial = f.next();
    f.receive(&initial, &accepted(&initial)).unwrap();
    repository::set_enabled(&f.db, false).unwrap();
    f.store.remove_category_item(saved.item.id.clone()).unwrap();
    assert_eq!(f.count(), 1);
    let reopened = Store::new(f.dir.path().join("local.sqlite")).unwrap();
    let db = reopened.connect().unwrap();
    assert!(!reopened.settings().unwrap().cloud.enabled);
    assert!(Binding::read(&db).unwrap().is_none());
    repository::set_enabled(&db, true).unwrap();
    assert_eq!(
        Binding::read(&db).unwrap().unwrap().account,
        f.binding.account
    );
    let resumed = f.next();
    assert_eq!(resumed.cursor, 2);
    assert_eq!(resumed.device_id, initial.device_id);
    assert_eq!(resumed.changes[0].record.id, saved.item.id);
    assert_eq!(resumed.changes[0].record.action, DELETE);
    assert!(!f.receive(&resumed, &accepted(&resumed)).unwrap());
}

#[test]
fn in_flight_uploads_survive_pause_and_late_acknowledgments_are_ignored() {
    let mut f = Fixture::start_v1();
    f.save();
    let initial = f.next();
    repository::set_enabled(&f.db, false).unwrap();
    assert!(f.receive(&initial, &accepted(&initial)).is_err());
    assert_eq!(f.count(), 2);
    repository::set_enabled(&f.db, true).unwrap();
    assert_eq!(
        serde_json::to_value(&initial).unwrap(),
        serde_json::to_value(f.next()).unwrap()
    );
}

#[test]
fn remote_category_deletion_preserves_local_attachments() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    for kind in ["file", "image"] {
        f.clip(kind, kind);
        f.store
            .add_clip_to_category(kind.into(), saved.category.id.clone())
            .unwrap();
    }
    let upload = f.next();
    assert_eq!(upload.changes.len(), 2);
    f.receive(&upload, &accepted(&upload)).unwrap();
    let pull = f.next();
    let page = Response {
        cursor: 3,
        changes: vec![Change {
            revision: 3,
            record: Record {
                entity: CATEGORY.into(),
                action: DELETE.into(),
                id: saved.category.id,
                data: None,
            },
        }],
        ..accepted(&pull)
    };
    assert!(!f.receive(&pull, &page).unwrap());
    assert_eq!(f.store.list_category_items().unwrap().len(), 2);
    assert_eq!(repository::local_count(&f.db).unwrap(), 0);
    assert!(f.next().changes.is_empty());
}

#[test]
fn pins_survive_delayed_echoes_and_round_trip_with_their_order() {
    let mut f = Fixture::start_v1();
    let saved = f.save();
    let initial = f.next();
    f.store
        .set_clip_pinned(saved.item.id.clone(), "category".into(), true)
        .unwrap();
    assert!(f.receive(&initial, &accepted(&initial)).unwrap());
    let pinned = f.next();
    let mut record = pinned.changes[0].record.clone();
    let data = record.data.as_ref().unwrap();
    assert_eq!(data["isPinned"], true);
    assert!(data["pinOrder"].is_number());
    f.receive(&pinned, &accepted(&pinned)).unwrap();
    for (is_pinned, order) in [(true, Some(42)), (false, None)] {
        let data = record.data.as_mut().unwrap();
        data["isPinned"] = json!(is_pinned);
        data["pinOrder"] = json!(order);
        let pull = f.next();
        let revision = pull.cursor + 1;
        let page = Response {
            cursor: revision,
            changes: vec![Change {
                revision,
                record: record.clone(),
            }],
            ..accepted(&pull)
        };
        assert!(!f.receive(&pull, &page).unwrap());
        let local = f
            .store
            .get_category_item_with_conn(&f.db, &saved.item.id)
            .unwrap();
        assert_eq!(local.pin_order, order);
        assert_eq!(local.is_pinned, is_pinned);
    }
}
