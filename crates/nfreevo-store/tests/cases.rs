mod common;
use common::{backups, doc, project};
use nfreevo_store::cases::*;
use nfreevo_store::db::{connect_db, schema_version, upgrade_project, SCHEMA_VERSION};
use nfreevo_store::documents::{add_document, delete_document, get_content, NewDocument};
use nfreevo_store::view::{attribute_remove, case_remove, snapshot};

#[test]
fn case_names_are_trimmed_unique_and_values_upsert() {
    let (_d, c) = project();
    let kasus = create_case(&c, "  Partisipan 1 ", "wawancara\r\npertama").unwrap();
    assert!(create_case(&c, "partisipan 1", "").unwrap_err().to_string().contains("Sudah ada kasus"));
    assert!(create_case(&c, "PARTISIPAN 1", "").is_err());
    assert!(create_case(&c, "   ", "").is_err());
    let usia = create_attribute(&c, "Usia").unwrap();
    assert!(create_attribute(&c, "usia").is_err());

    update_case(&c, kasus, "Partisipan A", "", &[(usia, " 21 ".to_string())]).unwrap();
    update_case(&c, kasus, "Partisipan A", "", &[(usia, "22".to_string())]).unwrap();
    assert_eq!(case_values(&c).unwrap(), vec![(kasus, usia, "22".to_string())]);
    assert_eq!(list_cases(&c).unwrap()[0].name, "Partisipan A");

    update_case(&c, kasus, "Partisipan A", "", &[(usia, "  ".to_string())]).unwrap();
    assert!(case_values(&c).unwrap().is_empty());
    assert!(update_case(&c, kasus, "A", "", &[(usia + 99, "x".to_string())]).is_err());
    assert!(update_case(&c, kasus + 99, "B", "", &[]).is_err());
    assert_eq!(list_cases(&c).unwrap()[0].name, "Partisipan A");
}

#[test]
fn failed_update_changes_nothing() {
    let (_d, c) = project();
    let a = create_case(&c, "A", "").unwrap();
    create_case(&c, "B", "").unwrap();
    assert!(update_case(&c, a, "b", "baru", &[]).is_err());
    let first = &list_cases(&c).unwrap()[0];
    assert_eq!((first.name.as_str(), first.description.as_str()), ("A", ""));
}

#[test]
fn a_document_has_one_case_and_reassigning_moves_it() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let a = create_case(&c, "A", "").unwrap();
    let b = create_case(&c, "B", "").unwrap();
    assign_document(&c, d, Some(a)).unwrap();
    assign_document(&c, d, Some(b)).unwrap();
    assert_eq!(case_documents(&c).unwrap(), vec![(b, d)]);
    assert!(assign_document(&c, d, Some(b + 99)).is_err());
    assert!(assign_document(&c, d + 99, Some(a)).is_err());
    assign_document(&c, d, None).unwrap();
    assert!(case_documents(&c).unwrap().is_empty());
}

#[test]
fn deleting_cases_attributes_and_documents_cleans_links_but_keeps_text() {
    let (dir, c) = project();
    let d = doc(&c, "kopi pahit");
    let a = create_case(&c, "A", "").unwrap();
    let usia = create_attribute(&c, "Usia").unwrap();
    assign_document(&c, d, Some(a)).unwrap();
    update_case(&c, a, "A", "", &[(usia, "21".to_string())]).unwrap();

    let snap = snapshot(&c).unwrap();
    assert_eq!(snap["cases"][0]["documentIds"], serde_json::json!([d]));
    assert_eq!(snap["cases"][0]["values"][0]["value"], "21");
    assert_eq!(snap["attributes"][0]["name"], "Usia");

    attribute_remove(&c, usia).unwrap();
    assert!(case_values(&c).unwrap().is_empty());
    assert_eq!(backups(dir.path()).len(), 1);
    assert!(attribute_remove(&c, usia).is_err());

    case_remove(&c, a).unwrap();
    assert!(case_documents(&c).unwrap().is_empty());
    assert_eq!(get_content(&c, d).unwrap(), "kopi pahit");
    assert_eq!(backups(dir.path()).len(), 2);

    let b = create_case(&c, "B", "").unwrap();
    assign_document(&c, d, Some(b)).unwrap();
    delete_document(&c, d).unwrap();
    assert!(case_documents(&c).unwrap().is_empty());
    assert_eq!(list_cases(&c).unwrap().len(), 1);
}

#[test]
fn an_older_project_is_backed_up_then_upgraded_without_losing_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lama.qdaproj");
    {
        let old = connect_db(&path).unwrap();
        old.execute_batch(include_str!("../migrations/001_init.sql")).unwrap();
        old.execute("INSERT INTO project(id,title) VALUES(1,'Proyek lama')", []).unwrap();
        add_document(&old, &NewDocument { name: "w", source_format: "txt", original_name: "w.txt", content: "kopi pahit", folder_id: None }).unwrap();
        assert_eq!(schema_version(&old).unwrap(), 1);
    }
    let conn = connect_db(&path).unwrap();
    let backup = upgrade_project(&conn).unwrap().expect("pembaruan harus membuat backup");
    assert!(backup.exists());
    assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
    assert_eq!(get_content(&conn, 1).unwrap(), "kopi pahit");
    let kasus = create_case(&conn, "A", "").unwrap();
    assign_document(&conn, 1, Some(kasus)).unwrap();

    assert!(upgrade_project(&conn).unwrap().is_none());
    assert_eq!(backups(dir.path()).len(), 1);

    let old_copy = connect_db(&backup).unwrap();
    assert_eq!(schema_version(&old_copy).unwrap(), 1);
}

#[test]
fn a_new_project_is_already_current() {
    let (dir, c) = project();
    assert_eq!(schema_version(&c).unwrap(), SCHEMA_VERSION);
    assert!(upgrade_project(&c).unwrap().is_none());
    assert!(backups(dir.path()).is_empty());
}
