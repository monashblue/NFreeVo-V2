mod common;
use common::project;
use nfreevo_store::cases::{assign_document, create_case, delete_case};
use nfreevo_store::classification::*;
use nfreevo_store::codebook::{create_code, delete_code};
use nfreevo_store::db::{connect_db, schema_version, upgrade_project, SCHEMA_VERSION};
use nfreevo_store::documents::{add_document, NewDocument};
use nfreevo_store::export::framework_file;
use nfreevo_store::framework::{framework_matrix, set_summary, CellState, Sort, Spec};
use nfreevo_store::history::{list_events, HistoryFilter};
use rusqlite::Connection;

const COLOR: &str = "#8B7BA8";

fn spec(codes: &[i64]) -> Spec {
    Spec { code_ids: codes.to_vec(), include_children: false, case_ids: None, category_id: None, include_unassigned: false, sort: Sort::Name }
}

fn kinds(c: &Connection, object_type: &str) -> Vec<String> {
    let f = HistoryFilter { object_type: Some(object_type.into()), limit: Some(500), ..Default::default() };
    let mut v: Vec<String> = list_events(c, &f).unwrap().into_iter().map(|e| e.kind).collect();
    v.reverse();
    v
}

#[test]
fn category_changes_reach_the_history() {
    let (_d, c) = project();
    let a = create_category(&c, "A", "", None).unwrap();
    let b = create_category(&c, "B", "", Some(a)).unwrap();
    update_category(&c, a, "A2", "ket").unwrap();
    move_category(&c, b, None).unwrap();
    let k = create_case(&c, "K", "").unwrap();
    set_case_categories(&c, k, &[a, b]).unwrap();
    // the same list again changes nothing, so it writes nothing
    set_case_categories(&c, k, &[a, b]).unwrap();
    set_case_categories(&c, k, &[a]).unwrap();
    delete_category(&c, a).unwrap();
    assert_eq!(
        kinds(&c, "category"),
        ["category.create", "category.create", "category.update", "category.update", "category.assign", "category.assign", "category.unassign", "category.delete"]
    );
}

#[test]
fn cascades_do_not_write_unassign_events() {
    let (_d, c) = project();
    let a = create_category(&c, "A", "", None).unwrap();
    let k = create_case(&c, "K", "").unwrap();
    let d = add_document(&c, &NewDocument { name: "w", source_format: "txt", original_name: "w.txt", content: "kopi", folder_id: None }).unwrap();
    set_case_categories(&c, k, &[a]).unwrap();
    set_document_categories(&c, d, &[a]).unwrap();
    delete_case(&c, k).unwrap();
    delete_category(&c, a).unwrap();
    let list = kinds(&c, "category");
    assert!(!list.contains(&"category.unassign".to_string()), "{list:?}");
    assert_eq!(list.last().unwrap(), "category.delete");
}

#[test]
fn summary_sits_beside_the_excerpts_and_is_exported() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let d = add_document(&c, &NewDocument { name: "w", source_format: "txt", original_name: "w.txt", content: "kopi pahit", folder_id: None }).unwrap();
    assign_document(&c, d, Some(ada)).unwrap();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    let teh = create_code(&c, "teh", None, "", COLOR).unwrap();
    nfreevo_store::coding::add_coding(&c, d, kopi, 0, 4).unwrap();

    set_summary(&c, ada, kopi, "  Ada suka kopi.\r\n").unwrap();
    set_summary(&c, ada, teh, "Tidak menyebut teh.").unwrap();
    let fw = framework_matrix(&c, &spec(&[kopi, teh])).unwrap();
    let cells = &fw.rows[0].cells;
    assert_eq!(cells[0].summary.as_deref(), Some("Ada suka kopi."));
    assert_eq!(cells[0].state, CellState::Filled);
    assert_eq!(cells[0].excerpts.len(), 1, "the excerpts stay");
    assert_eq!(cells[1].state, CellState::Empty);
    assert_eq!(cells[1].summary.as_deref(), Some("Tidak menyebut teh."));

    let csv = String::from_utf8(framework_file(&c, "csv", &spec(&[kopi])).unwrap()).unwrap();
    assert!(csv.contains("[Ringkasan] Ada suka kopi.\nkopi [w, karakter 0-4]"));

    // history keeps the fact, not the text
    set_summary(&c, ada, kopi, "Ada suka kopi hitam.").unwrap();
    set_summary(&c, ada, kopi, "Ada suka kopi hitam.").unwrap();
    set_summary(&c, ada, teh, "   ").unwrap();
    let events = list_events(&c, &HistoryFilter { kind: Some("case.summary".into()), ..Default::default() }).unwrap();
    assert_eq!(events.len(), 4);
    assert!(events.iter().all(|e| !e.summary.contains("hitam")));
    assert!(framework_matrix(&c, &spec(&[teh])).unwrap().rows[0].cells[0].summary.is_none());
}

#[test]
fn summary_input_is_checked_and_follows_its_case_and_code() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    assert!(set_summary(&c, ada + 9, kopi, "x").is_err());
    assert!(set_summary(&c, ada, kopi + 9, "x").is_err());
    assert!(set_summary(&c, ada, kopi, &"a".repeat(5001)).is_err());
    set_summary(&c, ada, kopi, "ok").unwrap();
    delete_code(&c, kopi, false).unwrap();
    let left: i64 = c.query_row("SELECT COUNT(*) FROM framework_summary", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[test]
fn a_version_4_project_keeps_its_history_ids_on_upgrade() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v4.qdaproj");
    let before: Vec<(i64, String, String)>;
    {
        let old = connect_db(&path).unwrap();
        for sql in [
            include_str!("../migrations/001_init.sql"),
            include_str!("../migrations/002_cases.sql"),
            include_str!("../migrations/003_history.sql"),
            include_str!("../migrations/004_classification.sql"),
        ] {
            old.execute_batch(sql).unwrap();
        }
        old.execute("INSERT INTO project(id,title) VALUES(1,'Lama')", []).unwrap();
        create_case(&old, "K", "").unwrap();
        create_code(&old, "kode", None, "", COLOR).unwrap();
        assert_eq!(schema_version(&old).unwrap(), 4);
        before = old
            .prepare("SELECT id,kind,summary FROM history_event ORDER BY id")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
    }
    let conn = connect_db(&path).unwrap();
    assert!(upgrade_project(&conn).unwrap().is_some());
    assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
    let after: Vec<(i64, String, String)> = conn
        .prepare("SELECT id,kind,summary FROM history_event WHERE id<=?1 ORDER BY id")
        .unwrap()
        .query_map([before.last().unwrap().0], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(after, before);
    // still append-only, and the new type is accepted
    assert!(conn.execute("DELETE FROM history_event", []).is_err());
    assert!(conn.execute("UPDATE history_event SET summary='x'", []).is_err());
    create_category(&conn, "A", "", None).unwrap();
    // events written by the old triggers still work after the rebuild
    create_case(&conn, "K2", "").unwrap();
    let last = list_events(&conn, &HistoryFilter { limit: Some(2), ..Default::default() }).unwrap();
    assert_eq!(last.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(), ["case.create", "category.create"]);
}
