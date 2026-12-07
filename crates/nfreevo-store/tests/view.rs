mod common;
use common::{doc, project};
use nfreevo_store::coding::{add_coding, CodingUndoManager};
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


#[test]
fn document_view_includes_stripe_metadata_in_one_consistent_contract() {
    let (_d, c) = project();
    let d = doc(&c, "Teks untuk stripe");
    let parent_id = new_code(&c, "Tema", None).unwrap();
    let child_id = new_code(&c, "Subtema", Some(parent_id)).unwrap();
    add_coding(&c, d, child_id, 0, 4).unwrap();
    let view = document_view(&c, d).unwrap();
    let stripe = &view["codings"][0];
    assert_eq!(stripe["codeId"], child_id);
    assert_eq!(stripe["codeName"], "Subtema");
    assert_eq!(stripe["start"], 0);
    assert_eq!(stripe["end"], 4);
    assert!(stripe["color"].as_str().is_some_and(|v| v.starts_with('#')));
    assert_eq!(stripe["parentId"], parent_id);
}


#[test]
fn coding_stripe_offsets_preserve_combining_and_cjk_text() {
    let (_d, c) = project();
    let content = "😀Cafe\u{301} — 咖啡";
    let d = doc(&c, content);
    let accent = new_code(&c, "Aksen", None).unwrap();
    let cjk = new_code(&c, "CJK", None).unwrap();
    let mut undo = CodingUndoManager::default();

    // JavaScript/DOM UTF-16 positions: emoji occupies two units; the combining
    // mark remains a separate unit and CJK BMP characters occupy one each.
    code_selection(&c, &mut undo, d, accent, 2, 7).unwrap();
    code_selection(&c, &mut undo, d, cjk, 10, 12).unwrap();

    let view = document_view(&c, d).unwrap();
    assert_eq!((view["codings"][0]["start"].as_i64(), view["codings"][0]["end"].as_i64()), (Some(2), Some(7)));
    assert_eq!((view["codings"][1]["start"].as_i64(), view["codings"][1]["end"].as_i64()), (Some(10), Some(12)));
    assert_eq!(references_for_code(&c, accent).unwrap()[0]["quote"], "Cafe\u{301}");
    assert_eq!(references_for_code(&c, cjk).unwrap()[0]["quote"], "咖啡");
}
