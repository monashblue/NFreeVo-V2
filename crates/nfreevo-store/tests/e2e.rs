//! The main workflow in one go, closing and reopening the file in between.
use nfreevo_store::coding::CodingUndoManager;
use nfreevo_store::db::{connect_db, ProjectLock};
use nfreevo_store::project::{create_project, validate_project};
use nfreevo_store::view::*;

const DOCX: &[u8] = include_bytes!("fixtures/sample.docx");

#[test]
fn workflow_survives_close_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("e2e.qdaproj");
    create_project(&path, "E2E", "Peneliti", "", false).unwrap();

    let (d1, kopi);
    {
        let c = connect_db(&path).unwrap();
        let mut undo = CodingUndoManager::default();
        // JavaScript offsets (UTF-16): "kopi" is 3..7 and "teh" is 14..17 after the emoji.
        d1 = import_txt_bytes(&c, "a.txt", "😀 kopi pahit\nteh manis".as_bytes(), None).unwrap();
        import_file_bytes(&c, "w.docx", DOCX, None).unwrap();
        kopi = in_vivo_selection(&c, &mut undo, d1, 3, 7).unwrap()["codeId"].as_i64().unwrap();
        let teh = new_code(&c, "teh", None).unwrap();
        code_selection(&c, &mut undo, d1, teh, 14, 17).unwrap();
        memo_new(&c, "Catatan", "kopi dan teh muncul bersama", Some(d1), None).unwrap();

        let q = query_json(&c, "without", kopi, teh, 0).unwrap();
        assert_eq!(q["hits"][0]["quote"], "kopi");
        assert_eq!(matrix_json(&c, false).unwrap()["rows"].as_array().unwrap().len(), 2);
        assert!(export_file(&c, "codebook", "xlsx", None).unwrap().starts_with(b"PK"));
        assert!(export_file(&c, "references", "docx", Some(kopi)).unwrap().starts_with(b"PK"));
        let csv = String::from_utf8(export_file(&c, "references", "csv", None).unwrap()).unwrap();
        assert!(csv.contains("kopi") && csv.contains("teh"));
    }

    assert_eq!(validate_project(&path), (true, "E2E".to_string()));
    let c = connect_db(&path).unwrap();
    assert_eq!(snapshot(&c).unwrap()["documents"].as_array().unwrap().len(), 2);
    assert_eq!(document_view(&c, d1).unwrap()["codings"].as_array().unwrap().len(), 2);
    assert_eq!(references_for_code(&c, kopi).unwrap()[0]["quote"], "kopi");
    assert_eq!(search(&c, "MANIS").unwrap()[0]["start"], 18);
}

#[test]
fn second_open_is_refused_until_the_first_lets_go() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("kunci.qdaproj");
    create_project(&path, "Kunci", "", "", false).unwrap();
    let mut first = ProjectLock::for_project(&path);
    first.acquire().unwrap();
    assert!(ProjectLock::for_project(&path).acquire().is_err());
    first.release();
    ProjectLock::for_project(&path).acquire().unwrap();
}
