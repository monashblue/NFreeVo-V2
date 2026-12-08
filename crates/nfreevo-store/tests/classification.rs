mod common;
use common::{doc, project};
use nfreevo_store::cases::{assign_document, create_case, delete_case};
use nfreevo_store::classification::*;
use nfreevo_store::db::{connect_db, schema_version, upgrade_project, SCHEMA_VERSION};
use nfreevo_store::documents::{add_document, delete_document, NewDocument};
use nfreevo_store::view::{category_remove, snapshot};

#[test]
fn names_are_trimmed_and_unique_only_among_siblings() {
    let (_d, c) = project();
    let a = create_category(&c, "  Sumber primer ", "wawancara\r\nlangsung", None).unwrap();
    assert_eq!(list_categories(&c).unwrap()[0].name, "Sumber primer");
    assert!(create_category(&c, "sumber PRIMER", "", None).unwrap_err().to_string().contains("Sudah ada kategori"));
    assert!(create_category(&c, "   ", "", None).is_err());
    assert!(create_category(&c, "X", "", Some(a + 99)).is_err());
    let b = create_category(&c, "Sumber sekunder", "", None).unwrap();
    // The same name is allowed under different parents.
    create_category(&c, "Arsip", "", Some(a)).unwrap();
    create_category(&c, "Arsip", "", Some(b)).unwrap();
    assert!(create_category(&c, "arsip", "", Some(a)).is_err());
    assert!(update_category(&c, b, "sumber primer", "").is_err());
    update_category(&c, b, "Sekunder", "baru").unwrap();
    assert!(update_category(&c, b + 99, "Y", "").is_err());
}

#[test]
fn hierarchy_rejects_cycles_and_moves_cleanly() {
    let (_d, c) = project();
    let a = create_category(&c, "A", "", None).unwrap();
    let b = create_category(&c, "B", "", Some(a)).unwrap();
    let d = create_category(&c, "D", "", Some(b)).unwrap();
    assert!(move_category(&c, a, Some(a)).is_err());
    assert!(move_category(&c, a, Some(d)).is_err());
    assert!(move_category(&c, b, Some(d)).is_err());
    move_category(&c, d, Some(a)).unwrap();
    move_category(&c, d, None).unwrap();
    let parents: Vec<_> = list_categories(&c).unwrap().iter().map(|x| (x.id, x.parent_id)).collect();
    assert!(parents.contains(&(d, None)) && parents.contains(&(b, Some(a))));
    // A name clash at the new parent blocks the move.
    create_category(&c, "D", "", Some(a)).unwrap();
    assert!(move_category(&c, d, Some(a)).is_err());
    // The trigger also stops a cycle written around the Rust checks.
    assert!(c.execute("UPDATE category SET parent_id=?1 WHERE id=?2", [b, a]).is_err());
}

#[test]
fn objects_can_hold_many_categories_and_filters_follow_the_tree() {
    let (_d, c) = project();
    let induk = create_category(&c, "Induk", "", None).unwrap();
    let anak = create_category(&c, "Anak", "", Some(induk)).unwrap();
    let lain = create_category(&c, "Lain", "", None).unwrap();
    let k1 = create_case(&c, "K1", "").unwrap();
    let k2 = create_case(&c, "K2", "").unwrap();
    let d1 = doc(&c, "satu");
    set_case_categories(&c, k1, &[induk, lain, induk]).unwrap();
    set_case_categories(&c, k2, &[anak]).unwrap();
    set_document_categories(&c, d1, &[anak]).unwrap();

    assert_eq!(cases_in_category(&c, induk, false).unwrap(), vec![k1]);
    assert_eq!(cases_in_category(&c, induk, true).unwrap(), vec![k1, k2]);
    assert_eq!(documents_in_category(&c, induk, false).unwrap(), Vec::<i64>::new());
    assert_eq!(documents_in_category(&c, induk, true).unwrap(), vec![d1]);
    assert!(cases_in_category(&c, induk + 99, true).is_err());

    // Replacing the set removes the old links; a bad id changes nothing.
    assert!(set_case_categories(&c, k1, &[lain, lain + 99]).is_err());
    assert_eq!(category_cases(&c).unwrap().iter().filter(|l| l.1 == k1).count(), 2);
    set_case_categories(&c, k1, &[]).unwrap();
    assert!(cases_in_category(&c, lain, false).unwrap().is_empty());
    assert!(set_case_categories(&c, k1 + 99, &[lain]).is_err());
    assert!(set_document_categories(&c, d1 + 99, &[lain]).is_err());

    let counts: Vec<_> = list_categories(&c).unwrap().iter().map(|x| (x.id, x.case_count, x.document_count)).collect();
    assert!(counts.contains(&(anak, 1, 1)) && counts.contains(&(induk, 0, 0)));
}

#[test]
fn deleting_a_category_lifts_children_and_leaves_no_orphans() {
    let (_d, c) = project();
    let a = create_category(&c, "A", "", None).unwrap();
    let b = create_category(&c, "B", "", Some(a)).unwrap();
    let d = create_category(&c, "D", "", Some(b)).unwrap();
    let kasus = create_case(&c, "K", "").unwrap();
    let dokumen = doc(&c, "isi");
    set_case_categories(&c, kasus, &[b]).unwrap();
    set_document_categories(&c, dokumen, &[b, d]).unwrap();

    category_remove(&c, b).unwrap();
    let rest = list_categories(&c).unwrap();
    assert_eq!(rest.iter().find(|x| x.id == d).unwrap().parent_id, Some(a));
    assert!(rest.iter().all(|x| x.id != b));
    assert!(category_cases(&c).unwrap().is_empty());
    assert_eq!(category_documents(&c).unwrap(), vec![(d, dokumen)]);
    assert!(category_remove(&c, b).is_err());

    // A sibling-name clash on lifting stops the delete and changes nothing.
    let e = create_category(&c, "E", "", Some(a)).unwrap();
    create_category(&c, "x", "", Some(e)).unwrap();
    create_category(&c, "X", "", Some(a)).unwrap();
    assert!(delete_category(&c, e).is_err());
    assert!(list_categories(&c).unwrap().iter().any(|x| x.id == e));
}

#[test]
fn deleting_cases_or_documents_removes_their_links() {
    let (_d, c) = project();
    let a = create_category(&c, "A", "", None).unwrap();
    let kasus = create_case(&c, "K", "").unwrap();
    let dokumen = doc(&c, "isi");
    assign_document(&c, dokumen, Some(kasus)).unwrap();
    set_case_categories(&c, kasus, &[a]).unwrap();
    set_document_categories(&c, dokumen, &[a]).unwrap();
    delete_case(&c, kasus).unwrap();
    assert!(category_cases(&c).unwrap().is_empty());
    delete_document(&c, dokumen).unwrap();
    assert!(category_documents(&c).unwrap().is_empty());
    let orphans: i64 = c
        .query_row("SELECT count(*) FROM category_case WHERE case_id NOT IN (SELECT id FROM research_case)", [], |r| r.get(0))
        .unwrap();
    assert_eq!(orphans, 0);
}

#[test]
fn snapshot_carries_categories() {
    let (_d, c) = project();
    let a = create_category(&c, "A", "", None).unwrap();
    let kasus = create_case(&c, "K", "").unwrap();
    set_case_categories(&c, kasus, &[a]).unwrap();
    let snap = snapshot(&c).unwrap();
    assert_eq!(snap["categories"][0]["caseIds"][0], kasus);
}

#[test]
fn a_version_3_project_upgrades_and_keeps_its_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v3.qdaproj");
    {
        let old = connect_db(&path).unwrap();
        old.execute_batch(include_str!("../migrations/001_init.sql")).unwrap();
        old.execute_batch(include_str!("../migrations/002_cases.sql")).unwrap();
        old.execute_batch(include_str!("../migrations/003_history.sql")).unwrap();
        old.execute("INSERT INTO project(id,title) VALUES(1,'Lama')", []).unwrap();
        add_document(&old, &NewDocument { name: "w", source_format: "txt", original_name: "w.txt", content: "kopi", folder_id: None }).unwrap();
        create_case(&old, "K", "").unwrap();
        assert_eq!(schema_version(&old).unwrap(), 3);
    }
    let conn = connect_db(&path).unwrap();
    assert!(upgrade_project(&conn).unwrap().is_some());
    assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
    let a = create_category(&conn, "A", "", None).unwrap();
    set_case_categories(&conn, 1, &[a]).unwrap();
    set_document_categories(&conn, 1, &[a]).unwrap();
    assert!(upgrade_project(&conn).unwrap().is_none());
}
