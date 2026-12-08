mod common;
use common::{doc, project};
use nfreevo_store::annotations::create_annotation;
use nfreevo_store::cases::{assign_document, create_case};
use nfreevo_store::codebook::{create_code, delete_code, rename_code};
use nfreevo_store::coding::{add_coding, uncode, CodingUndoManager};
use nfreevo_store::db::{connect_db, upgrade_project};
use nfreevo_store::documents::{add_document, delete_document, NewDocument};
use nfreevo_store::history::{list_events, HistoryFilter};
use nfreevo_store::memos::{create_memo, update_memo, MemoFields};
use nfreevo_store::rusqlite::Connection;
use nfreevo_store::view::*;
use serde_json::json;

fn kinds(c: &Connection) -> Vec<String> {
    let mut all = list_events(c, &HistoryFilter { limit: Some(500), ..Default::default() }).unwrap();
    all.reverse();
    all.into_iter().map(|e| e.kind).collect()
}

fn count(c: &Connection) -> usize {
    kinds(c).len()
}

#[test]
fn a_new_project_starts_with_a_history_marker() {
    let (_d, c) = project();
    assert_eq!(kinds(&c), ["history.start"]);
}

#[test]
fn entity_changes_are_recorded_in_order() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let k = create_code(&c, "kopi", None, "", "#8B7BA8").unwrap();
    rename_code(&c, k, "kopi hitam", None, None).unwrap();
    create_memo(&c, &MemoFields { title: "catatan", body: "isi", document_id: Some(d), code_id: None }).unwrap();
    create_annotation(&c, d, 0, 4, "rahasia").unwrap();
    let case = create_case(&c, "Informan A", "").unwrap();
    assign_document(&c, d, Some(case)).unwrap();
    assert_eq!(
        kinds(&c),
        ["history.start", "document.import", "code.create", "code.update", "memo.create", "annotation.create", "case.create", "case.assign"]
    );
}

#[test]
fn history_never_stores_memo_or_annotation_bodies() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    create_memo(&c, &MemoFields { title: "judul", body: "ISI-RAHASIA", document_id: None, code_id: None }).unwrap();
    create_annotation(&c, d, 0, 4, "ANOTASI-RAHASIA").unwrap();
    let dump: String = list_events(&c, &HistoryFilter::default())
        .unwrap()
        .into_iter()
        .map(|e| format!("{} {}", e.object_label, e.summary))
        .collect();
    assert!(!dump.contains("RAHASIA"));
}

#[test]
fn coding_and_uncoding_each_leave_one_event_with_the_range() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit kopi manis");
    let k = create_code(&c, "kopi", None, "", "#8B7BA8").unwrap();
    add_coding(&c, d, k, 0, 4).unwrap();
    add_coding(&c, d, k, 10, 14).unwrap();
    uncode(&c, d, k, 0, 2).unwrap();
    let events: Vec<_> = list_events(&c, &HistoryFilter { object_type: Some("coding".into()), ..Default::default() }).unwrap();
    assert_eq!(events.len(), 3);
    let newest = &events[0];
    assert_eq!((newest.kind.as_str(), newest.start_index, newest.end_index), ("coding.remove", Some(0), Some(2)));
    assert_eq!((newest.document_id, newest.code_id), (Some(d), Some(k)));
    assert!(newest.document_exists && newest.code_exists);
}

#[test]
fn coding_that_changes_nothing_leaves_no_event() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let k = create_code(&c, "kopi", None, "", "#8B7BA8").unwrap();
    add_coding(&c, d, k, 0, 9).unwrap();
    let before = count(&c);
    add_coding(&c, d, k, 2, 5).unwrap();
    uncode(&c, d, k, 9, 10).unwrap();
    assert_eq!(count(&c), before);
}

#[test]
fn a_failed_operation_leaves_no_event() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let k = create_code(&c, "kopi", None, "", "#8B7BA8").unwrap();
    let before = count(&c);
    assert!(add_coding(&c, d, k, 5, 5).is_err());
    assert!(add_coding(&c, d, k, 0, 999).is_err());
    assert!(add_coding(&c, d, i64::MAX, 0, 1).is_err());
    assert!(create_code(&c, "kopi", None, "", "#8B7BA8").is_err());
    assert!(create_memo(&c, &MemoFields { title: " ", body: "", document_id: None, code_id: None }).is_err());
    assert_eq!(count(&c), before);
}

#[test]
fn a_rolled_back_transaction_removes_its_events() {
    let (_d, c) = project();
    let before = count(&c);
    {
        let tx = c.unchecked_transaction().unwrap();
        create_code(&tx, "sementara", None, "", "#8B7BA8").unwrap();
        assert_eq!(count(&tx), before + 1);
        tx.rollback().unwrap();
    }
    assert_eq!(count(&c), before);
}

#[test]
fn undo_is_recorded_with_the_restored_document() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let k = nfreevo_store::view::new_code(&c, "kopi", None).unwrap();
    let mut undo = CodingUndoManager::default();
    code_selection(&c, &mut undo, d, k, 0, 4).unwrap();
    undo_last(&c, &mut undo).unwrap();
    let newest = &list_events(&c, &HistoryFilter::default()).unwrap()[0];
    assert_eq!((newest.kind.as_str(), newest.document_id), ("coding.undo", Some(d)));
}

#[test]
fn history_is_append_only() {
    let (_d, c) = project();
    assert!(c.execute("UPDATE history_event SET summary='x'", []).is_err());
    assert!(c.execute("DELETE FROM history_event", []).is_err());
    assert_eq!(count(&c), 1);
}

#[test]
fn deleted_objects_keep_their_events_but_lose_navigation() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let k = create_code(&c, "kopi", None, "", "#8B7BA8").unwrap();
    add_coding(&c, d, k, 0, 4).unwrap();
    create_annotation(&c, d, 0, 4, "x").unwrap();
    delete_code(&c, k, false).unwrap();
    delete_document(&c, d).unwrap();
    let all = list_events(&c, &HistoryFilter { limit: Some(500), ..Default::default() }).unwrap();
    let coding = all.iter().find(|e| e.kind == "coding.add").unwrap();
    assert!(!coding.document_exists && !coding.code_exists);
    assert!(all.iter().any(|e| e.kind == "code.delete"));
    assert!(all.iter().any(|e| e.kind == "document.delete"));
    // The annotation went with its document, so only the document event describes it.
    assert!(!all.iter().any(|e| e.kind == "annotation.delete"));
}

#[test]
fn filters_and_paging_work() {
    let (_d, c) = project();
    for i in 0..5 {
        create_code(&c, &format!("kode {i}"), None, "", "#8B7BA8").unwrap();
    }
    let d = doc(&c, "kopi");
    let page = history_list(&c, &json!({ "objectType": "code", "limit": 2 })).unwrap();
    assert_eq!(page["events"].as_array().unwrap().len(), 2);
    assert_eq!(page["hasMore"], true);
    let last = page["events"][1]["id"].as_i64().unwrap();
    let next = history_list(&c, &json!({ "objectType": "code", "limit": 10, "beforeId": last })).unwrap();
    assert_eq!(next["events"].as_array().unwrap().len(), 3);
    assert_eq!(next["hasMore"], false);
    let found = history_list(&c, &json!({ "text": "KODE 3" })).unwrap();
    assert_eq!(found["events"].as_array().unwrap().len(), 1);
    let by_doc = history_list(&c, &json!({ "documentId": d })).unwrap();
    assert_eq!(by_doc["events"][0]["kind"], "document.import");
    let blank = history_list(&c, &json!({ "objectType": "", "text": "  " })).unwrap();
    assert!(!blank["events"].as_array().unwrap().is_empty());
}

#[test]
fn history_offsets_use_utf16_for_navigation() {
    let (_d, c) = project();
    let d = doc(&c, "😀 kopi pahit");
    let mut undo = CodingUndoManager::default();
    in_vivo_selection(&c, &mut undo, d, 3, 7).unwrap();
    let page = history_list(&c, &json!({ "objectType": "coding" })).unwrap();
    let e = &page["events"][0];
    assert_eq!((e["start"].as_i64(), e["end"].as_i64()), (Some(3), Some(7)));
}

#[test]
fn coding_context_shows_quote_surroundings_source_and_related_items() {
    let (_d, c) = project();
    let text = format!("{} kopi pahit {}", "a".repeat(300), "b".repeat(300));
    let d = doc(&c, &text);
    let k = create_code(&c, "minuman", None, "", "#8B7BA8").unwrap();
    let sub = create_code(&c, "kopi", Some(k), "", "#112233").unwrap();
    add_coding(&c, d, sub, 301, 305).unwrap();
    create_annotation(&c, d, 300, 306, "perhatikan").unwrap();
    create_memo(&c, &MemoFields { title: "memo kode", body: "", document_id: None, code_id: Some(sub) }).unwrap();
    let case = create_case(&c, "Informan A", "").unwrap();
    assign_document(&c, d, Some(case)).unwrap();

    let v = coding_context(&c, d, 301, 305, Some(sub)).unwrap();
    assert_eq!(v["quote"], "kopi");
    assert_eq!(v["before"].as_str().unwrap().chars().count(), 200);
    assert_eq!(v["after"].as_str().unwrap().chars().take(1).collect::<String>(), " ");
    assert_eq!(v["hasMoreBefore"], true);
    assert_eq!(v["documentName"], "wawancara");
    assert_eq!(v["caseName"], "Informan A");
    assert_eq!(v["codes"][0]["path"], "minuman / kopi");
    assert_eq!(v["codes"][0]["focus"], true);
    assert_eq!(v["annotations"][0]["body"], "perhatikan");
    assert_eq!(v["memos"][0]["title"], "memo kode");
    assert!(coding_context(&c, d, 5, 5, None).is_err());
    assert!(coding_context(&c, d, 0, 99999, None).is_err());
}

#[test]
fn coding_context_maps_utf16_offsets_with_emoji() {
    let (_d, c) = project();
    let d = doc(&c, "😀 kopi pahit");
    let v = coding_context(&c, d, 3, 7, None).unwrap();
    assert_eq!(v["quote"], "kopi");
    assert_eq!(v["before"], "😀 ");
}

#[test]
fn an_older_project_opens_and_starts_history_at_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lama.qdaproj");
    {
        let old = connect_db(&path).unwrap();
        old.execute_batch(include_str!("../migrations/001_init.sql")).unwrap();
        old.execute("INSERT INTO project(id,title) VALUES(1,'Proyek lama')", []).unwrap();
        add_document(&old, &NewDocument { name: "w", source_format: "txt", original_name: "w.txt", content: "kopi pahit", folder_id: None }).unwrap();
        old.execute("INSERT INTO code(name,color) VALUES('lama','#111111')", []).unwrap();
    }
    let c = connect_db(&path).unwrap();
    assert!(upgrade_project(&c).unwrap().is_some());
    assert_eq!(kinds(&c), ["history.start"]);
    let k = create_code(&c, "baru", None, "", "#8B7BA8").unwrap();
    memo_roundtrip(&c, k);
    assert_eq!(kinds(&c).last().map(String::as_str), Some("code.create"));
    assert!(upgrade_project(&c).unwrap().is_none());
    assert_eq!(kinds(&c).iter().filter(|k| *k == "history.start").count(), 1);
}

fn memo_roundtrip(c: &Connection, code: i64) {
    let id = create_memo(c, &MemoFields { title: "a", body: "", document_id: None, code_id: None }).unwrap();
    update_memo(c, id, &MemoFields { title: "a", body: "", document_id: None, code_id: Some(code) }).unwrap();
    // A memo save that changes nothing is not an event.
    let before = count(c);
    update_memo(c, id, &MemoFields { title: "a", body: "", document_id: None, code_id: Some(code) }).unwrap();
    assert_eq!(count(c), before);
    // Keep the newest event a code event for the caller's assertion.
    create_code(c, "akhir", None, "", "#8B7BA8").unwrap();
}
