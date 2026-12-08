mod common;
use common::{backups, doc, project};
use nfreevo_store::analysis::{add_stopwords, remove_stopword};
use nfreevo_store::annotations::list_annotations;
use nfreevo_store::view::*;

#[test]
fn annotation_offsets_round_trip_with_emoji() {
    let (_d, c) = project();
    let d = doc(&c, "😀 kopi pahit"); // JS: "kopi" at 3..7, database: 2..6
    note_new(&c, d, 3, 7, "  perlu ditelusuri ").unwrap();
    let stored = list_annotations(&c, d).unwrap();
    assert_eq!((stored[0].start_index, stored[0].end_index), (2, 6));
    let view = document_view(&c, d).unwrap();
    assert_eq!((view["annotations"][0]["start"].as_i64(), view["annotations"][0]["end"].as_i64()), (Some(3), Some(7)));
    assert_eq!(view["annotations"][0]["body"], "perlu ditelusuri");
    assert!(note_new(&c, d, 3, 7, "  ").is_err());
}

#[test]
fn note_delete_backs_up_first_and_rejects_unknown_id() {
    let (dir, c) = project();
    let d = doc(&c, "kopi pahit");
    let id = note_new(&c, d, 0, 4, "catatan").unwrap();
    note_delete(&c, id).unwrap();
    assert!(list_annotations(&c, d).unwrap().is_empty());
    assert_eq!(backups(dir.path()).len(), 1);
    assert!(note_delete(&c, id).is_err());
    assert_eq!(backups(dir.path()).len(), 1);
}

#[test]
fn custom_stopwords_change_the_frequency_list() {
    let (_d, c) = project();
    let d = doc(&c, "dan kopi yang kopi dan manis");
    assert_eq!(add_stopwords(&c, "DAN, yang;  ").unwrap(), 2);
    assert_eq!(add_stopwords(&c, "dan").unwrap(), 0);
    let words = frequency(&c, d).unwrap();
    assert_eq!(words[0]["word"], "kopi");
    assert_eq!(words.as_array().unwrap().len(), 2);
    assert_eq!(snapshot(&c).unwrap()["stopwords"], serde_json::json!(["dan", "yang"]));
    remove_stopword(&c, "dan").unwrap();
    assert!(frequency(&c, d).unwrap().as_array().unwrap().iter().any(|w| w["word"] == "dan"));
    assert!(add_stopwords(&c, " , ").is_err());
    assert!(remove_stopword(&c, "dan").is_err());
}
