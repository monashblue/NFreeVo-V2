mod common;
use common::{doc, project};
use nfreevo_store::analysis::{coding_frequency, get_references, search_documents};
use nfreevo_store::codebook::{create_code, delete_code, move_code};
use nfreevo_store::coding::{add_coding, code_in_vivo, uncode, CodingUndoManager};

const TEXT: &str = "Saya suka membaca di perpustakaan kampus";

#[test]
fn adjacent_ranges_merge() {
    let (_d, c) = project();
    let d = doc(&c, TEXT);
    let k = create_code(&c, "minat", None, "", "#8B7BA8").unwrap();
    add_coding(&c, d, k, 0, 4).unwrap();
    add_coding(&c, d, k, 4, 9).unwrap();
    let refs = get_references(&c, Some(k), Some(d)).unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!((refs[0].start_index, refs[0].end_index), (0, 9));
    assert_eq!(refs[0].quote, "Saya suka");
}

#[test]
fn uncode_splits_a_range() {
    let (_d, c) = project();
    let d = doc(&c, TEXT);
    let k = create_code(&c, "minat", None, "", "#8B7BA8").unwrap();
    add_coding(&c, d, k, 0, 9).unwrap();
    uncode(&c, d, k, 4, 5).unwrap();
    let r: Vec<_> = get_references(&c, Some(k), None).unwrap().into_iter().map(|x| x.quote).collect();
    assert_eq!(r, ["Saya", "suka"]);
}

#[test]
fn rejects_bad_range() {
    let (_d, c) = project();
    let d = doc(&c, TEXT);
    let k = create_code(&c, "minat", None, "", "#8B7BA8").unwrap();
    assert!(add_coding(&c, d, k, 5, 5).is_err());
    assert!(add_coding(&c, d, k, 0, 999).is_err());
}


#[test]
fn coding_operations_reject_missing_targets() {
    let (_d, c) = project();
    let d = doc(&c, TEXT);
    let k = create_code(&c, "minat", None, "", "#8B7BA8").unwrap();

    assert!(add_coding(&c, d, i64::MAX, 0, 1).is_err());
    assert!(add_coding(&c, i64::MAX, k, 0, 1).is_err());
    assert!(uncode(&c, d, i64::MAX, 0, 1).is_err());
    assert!(uncode(&c, i64::MAX, k, 0, 1).is_err());
    assert!(uncode(&c, d, k, 0, TEXT.chars().count() as i64 + 1).is_err());
    assert!(get_references(&c, None, Some(d)).unwrap().is_empty());
}

#[test]
fn in_vivo_reuses_code_ignoring_case() {
    let (_d, c) = project();
    let d = doc(&c, "Suka suka   membaca\nsuka");
    let (id1, new1) = code_in_vivo(&c, d, 5, 9, "#8B7BA8").unwrap();
    let (id2, new2) = code_in_vivo(&c, d, 0, 4, "#8B7BA8").unwrap();
    assert!(new1 && !new2);
    assert_eq!(id1, id2);
    assert_eq!(coding_frequency(&c, Some(d)).unwrap()[0].references, 2);
    assert!(code_in_vivo(&c, d, 9, 12, "#8B7BA8").is_err()); // spaces only
}

#[test]
fn in_vivo_counts_code_points() {
    let (_d, c) = project();
    let d = doc(&c, "😀 kopi pahit");
    let (k, _) = code_in_vivo(&c, d, 2, 6, "#8B7BA8").unwrap();
    assert_eq!(get_references(&c, Some(k), None).unwrap()[0].quote, "kopi");
}

#[test]
fn undo_restores_snapshot() {
    let (_d, c) = project();
    let d = doc(&c, TEXT);
    let k = create_code(&c, "minat", None, "", "#8B7BA8").unwrap();
    let mut u = CodingUndoManager::default();
    u.capture(&c, d, "kode").unwrap();
    add_coding(&c, d, k, 0, 4).unwrap();
    assert_eq!(u.undo(&c).unwrap().map(|x| x.0), Some(d));
    assert!(get_references(&c, None, Some(d)).unwrap().is_empty());
    assert!(u.undo(&c).unwrap().is_none());
}

#[test]
fn codebook_rules() {
    let (_d, c) = project();
    let a = create_code(&c, "A", None, "", "#8B7BA8").unwrap();
    let b = create_code(&c, "B", Some(a), "", "#8B7BA8").unwrap();
    assert!(create_code(&c, "a", None, "", "#8B7BA8").is_err()); // same level, NOCASE
    assert!(move_code(&c, a, Some(b)).is_err()); // cycle
    assert!(delete_code(&c, a, false).is_err());
    delete_code(&c, a, true).unwrap();
    assert!(coding_frequency(&c, None).unwrap().is_empty());
}

#[test]
fn search_finds_offsets() {
    let (_d, c) = project();
    doc(&c, TEXT);
    let h = search_documents(&c, "PERPUSTAKAAN", None, false, 10).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!((h[0].start_index, h[0].end_index), (21, 33));
}
