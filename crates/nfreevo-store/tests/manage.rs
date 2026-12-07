mod common;
use common::{backups, doc, project};
use nfreevo_store::codebook::{code_delete_impact, create_code};
use nfreevo_store::coding::{add_coding, CodingUndoManager};
use nfreevo_store::documents::{list_documents, move_document};
use nfreevo_store::folders::{create_folder, delete_folder};
use nfreevo_store::view::{code_delete, code_update, code_selection, folder_delete, undo_last};
use rusqlite::Connection;

fn count(conn: &Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

#[test]
fn impact_counts_the_whole_branch() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit manis");
    let parent = create_code(&c, "minuman", None, "", "#112233").unwrap();
    let child = create_code(&c, "kopi", Some(parent), "", "#112233").unwrap();
    add_coding(&c, d, parent, 0, 4).unwrap();
    add_coding(&c, d, child, 5, 10).unwrap();
    let i = code_delete_impact(&c, parent).unwrap();
    assert_eq!((i.subcodes, i.references, i.documents), (1, 2, 1));
}

#[test]
fn code_delete_backs_up_first_and_clears_undo() {
    let (dir, c) = project();
    let d = doc(&c, "kopi pahit manis");
    let parent = create_code(&c, "minuman", None, "", "#112233").unwrap();
    let child = create_code(&c, "kopi", Some(parent), "", "#112233").unwrap();
    add_coding(&c, d, child, 5, 10).unwrap();
    let mut undo = CodingUndoManager::default();
    code_selection(&c, &mut undo, d, child, 0, 4).unwrap();

    code_delete(&c, &mut undo, parent).unwrap();

    assert_eq!((count(&c, "code"), count(&c, "coding")), (0, 0));
    let files = backups(dir.path());
    assert_eq!(files.len(), 1);
    let old = Connection::open(&files[0]).unwrap();
    assert_eq!((count(&old, "code"), count(&old, "coding")), (2, 2));
    // Without clear(), this would try to restore coding for a code that is gone.
    assert!(undo_last(&c, &mut undo).unwrap().is_null());
}

#[test]
fn folder_with_subfolder_is_refused_before_any_backup() {
    let (dir, c) = project();
    let outer = create_folder(&c, "data", None).unwrap();
    create_folder(&c, "wawancara", Some(outer)).unwrap();
    assert!(folder_delete(&c, outer).is_err());
    assert!(backups(dir.path()).is_empty());
}

#[test]
fn folder_delete_moves_documents_to_root() {
    let (dir, c) = project();
    let f = create_folder(&c, "data", None).unwrap();
    let d = doc(&c, "kopi pahit");
    move_document(&c, d, Some(f)).unwrap();
    let r = folder_delete(&c, f).unwrap();
    assert_eq!(r["moved"], 1);
    assert_eq!(list_documents(&c, None).unwrap().len(), 1);
    assert_eq!(backups(dir.path()).len(), 1);
    assert!(delete_folder(&c, f).is_err());
}

#[test]
fn code_update_rejects_bad_color_and_keeps_the_old_one() {
    let (_d, c) = project();
    let k = create_code(&c, "kopi", None, "", "#112233").unwrap();
    assert!(code_update(&c, k, "kopi", "merah").is_err());
    code_update(&c, k, "kopi susu", "#A1B2C3").unwrap();
    let (name, color): (String, String) =
        c.query_row("SELECT name,color FROM code WHERE id=?1", [k], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((name.as_str(), color.as_str()), ("kopi susu", "#A1B2C3"));
}
