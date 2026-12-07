mod common;
use common::{doc, project};
use nfreevo_store::coding::CodingUndoManager;
use nfreevo_store::view::*;

#[test]
fn utf16_offsets_round_trip_with_emoji() {
    let (_d, c) = project();
    let d = doc(&c, "😀 kopi pahit"); // JS sees "kopi" at 3..7, the database at 2..6
    let mut u = CodingUndoManager::default();
    let (k, v) = {
        let r = in_vivo_selection(&c, &mut u, d, 3, 7).unwrap();
        (r["codeId"].as_i64().unwrap(), r["created"].as_bool().unwrap())
    };
    assert!(v);
    let view = document_view(&c, d).unwrap();
    assert_eq!(view["codings"][0]["start"], 3);
    assert_eq!(view["codings"][0]["end"], 7);
    assert_eq!(references_for_code(&c, k).unwrap()[0]["quote"], "kopi");
    undo_last(&c, &mut u).unwrap();
    assert!(document_view(&c, d).unwrap()["codings"].as_array().unwrap().is_empty());
}

#[test]
fn import_decodes_and_snapshot_lists() {
    let (_d, c) = project();
    let id = import_txt_bytes(&c, "catatan.txt", "caf\u{e9}\r\nbaru".as_bytes(), None).unwrap();
    let s = snapshot(&c).unwrap();
    assert_eq!(s["documents"][0]["id"], id);
    assert_eq!(s["documents"][0]["name"], "catatan");
    assert!(import_txt_bytes(&c, "kosong.txt", b"  \n", None).is_err());
}

#[test]
fn search_returns_utf16_offsets() {
    let (_d, c) = project();
    doc(&c, "😀 kopi pahit");
    let r = search(&c, "KOPI").unwrap();
    assert_eq!((r[0]["start"].as_i64(), r[0]["end"].as_i64()), (Some(3), Some(7)));
}
