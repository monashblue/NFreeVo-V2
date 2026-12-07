mod common;
use common::{backups, doc, project};
use nfreevo_store::codebook::create_code;
use nfreevo_store::documents::delete_document;
use nfreevo_store::memos::list_memos;
use nfreevo_store::view::*;

#[test]
fn memo_links_to_one_target_and_trims_text() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let k = create_code(&c, "kopi", None, "", "#8B7BA8").unwrap();
    let id = memo_new(&c, "  Catatan awal ", " isi\r\nmemo  ", Some(d), None).unwrap();
    let m = &list_memos(&c).unwrap()[0];
    assert_eq!((m.id, m.title.as_str(), m.body.as_str(), m.document_id, m.code_id), (id, "Catatan awal", "isi\nmemo", Some(d), None));
    assert!(memo_new(&c, "dua target", "", Some(d), Some(k)).is_err());
    assert!(memo_new(&c, "   ", "", None, None).is_err());
    assert!(memo_new(&c, "dokumen hantu", "", Some(d + 99), None).is_err());
    assert!(memo_new(&c, "kode hantu", "", None, Some(k + 99)).is_err());
    assert_eq!(list_memos(&c).unwrap().len(), 1);
}

#[test]
fn memo_update_can_move_the_link_and_rejects_unknown_id() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let k = create_code(&c, "kopi", None, "", "#8B7BA8").unwrap();
    let id = memo_new(&c, "a", "", Some(d), None).unwrap();
    memo_update(&c, id, "b", "baru", None, Some(k)).unwrap();
    let m = &list_memos(&c).unwrap()[0];
    assert_eq!((m.title.as_str(), m.document_id, m.code_id), ("b", None, Some(k)));
    assert!(memo_update(&c, id, "", "x", None, None).is_err());
    assert!(memo_update(&c, id + 99, "c", "", None, None).is_err());
}

#[test]
fn memo_survives_when_its_document_is_deleted() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    memo_new(&c, "catatan", "", Some(d), None).unwrap();
    delete_document(&c, d).unwrap();
    let m = &list_memos(&c).unwrap()[0];
    assert_eq!((m.document_id, m.code_id), (None, None));
}

#[test]
fn memo_delete_backs_up_first_and_snapshot_lists_memos() {
    let (dir, c) = project();
    let id = memo_new(&c, "catatan", "isi", None, None).unwrap();
    assert_eq!(snapshot(&c).unwrap()["memos"][0]["title"], "catatan");
    memo_delete(&c, id).unwrap();
    assert!(snapshot(&c).unwrap()["memos"].as_array().unwrap().is_empty());
    assert_eq!(backups(dir.path()).len(), 1);
    assert!(memo_delete(&c, id).is_err());
    assert_eq!(backups(dir.path()).len(), 1);
}
