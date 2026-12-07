mod common;
use common::{doc, project};
use nfreevo_store::codebook::create_code;
use nfreevo_store::coding::add_coding;
use nfreevo_store::export::matrix_file;
use nfreevo_store::query::{code_document_matrix, run_query};
use nfreevo_store::view::{matrix_json, query_json, word_tree_json};
use std::io::{Cursor, Read};

const COLOR: &str = "#8B7BA8";

fn ranges(c: &rusqlite::Connection, op: &str, a: i64, b: i64, distance: i64) -> Vec<(i64, i64, String)> {
    run_query(c, op, a, b, distance).unwrap().hits.into_iter().map(|h| (h.start_index, h.end_index, h.quote)).collect()
}

#[test]
fn matrix_counts_direct_and_with_sub_codes() {
    let (_d, c) = project();
    let d1 = doc(&c, "kopi pahit manis");
    let d2 = doc(&c, "teh dingin");
    let minuman = create_code(&c, "minuman", None, "", COLOR).unwrap();
    let kopi = create_code(&c, "kopi", Some(minuman), "", COLOR).unwrap();
    add_coding(&c, d1, kopi, 0, 4).unwrap();
    add_coding(&c, d1, minuman, 5, 10).unwrap();
    add_coding(&c, d2, minuman, 0, 3).unwrap();

    let direct = code_document_matrix(&c, false).unwrap();
    assert_eq!(direct.documents.iter().map(|d| d.0).collect::<Vec<_>>(), vec![d1, d2]);
    let row = |m: &nfreevo_store::query::Matrix, id: i64| m.rows.iter().find(|r| r.code_id == id).map(|r| (r.counts.clone(), r.total)).unwrap();
    assert_eq!(row(&direct, minuman), (vec![1, 1], 2));
    assert_eq!(row(&direct, kopi), (vec![1, 0], 1));

    let with_children = code_document_matrix(&c, true).unwrap();
    assert_eq!(row(&with_children, minuman), (vec![2, 1], 3));
    assert_eq!(row(&with_children, kopi), (vec![1, 0], 1));
    assert_eq!(matrix_json(&c, true).unwrap()["rows"][0]["path"], "minuman");
}

#[test]
fn matrix_of_an_empty_project_has_no_rows() {
    let (_d, c) = project();
    let m = code_document_matrix(&c, true).unwrap();
    assert!(m.documents.is_empty() && m.rows.is_empty());
}

#[test]
fn both_near_and_without_follow_the_ranges() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit manis sekali");
    let a = create_code(&c, "a", None, "", COLOR).unwrap();
    let b = create_code(&c, "b", None, "", COLOR).unwrap();
    let e = create_code(&c, "e", None, "", COLOR).unwrap();
    add_coding(&c, d, a, 0, 4).unwrap();
    add_coding(&c, d, a, 17, 23).unwrap();
    add_coding(&c, d, b, 5, 10).unwrap();
    add_coding(&c, d, e, 2, 6).unwrap();

    assert_eq!(ranges(&c, "near", a, b, 1), vec![(0, 4, "kopi".to_string())]);
    assert_eq!(ranges(&c, "near", a, b, 10).len(), 2);
    assert!(ranges(&c, "near", a, b, 0).is_empty());
    assert!(ranges(&c, "both", a, b, 0).is_empty());
    assert_eq!(ranges(&c, "both", a, e, 0), vec![(2, 4, "pi".to_string())]);
    assert_eq!(ranges(&c, "without", a, e, 0), vec![(17, 23, "sekali".to_string())]);
    assert_eq!(ranges(&c, "without", a, b, 0).len(), 2);
}

#[test]
fn sub_codes_count_for_both_sides_and_bad_input_is_refused() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let a = create_code(&c, "a", None, "", COLOR).unwrap();
    let induk = create_code(&c, "induk", None, "", COLOR).unwrap();
    let anak = create_code(&c, "anak", Some(induk), "", COLOR).unwrap();
    add_coding(&c, d, a, 0, 4).unwrap();
    add_coding(&c, d, anak, 5, 10).unwrap();

    assert_eq!(ranges(&c, "near", a, induk, 1).len(), 1);
    assert!(run_query(&c, "xor", a, induk, 0).is_err());
    assert!(run_query(&c, "near", a, induk, -1).is_err());
    assert!(run_query(&c, "near", a, induk, 100_001).is_err());
    assert!(run_query(&c, "near", a, induk + 99, 0).is_err());
    assert!(run_query(&c, "near", a + 99, induk, 0).is_err());
}

#[test]
fn hits_are_capped_but_the_total_is_not() {
    let (_d, c) = project();
    let d = doc(&c, &"x".repeat(1100));
    let a = create_code(&c, "a", None, "", COLOR).unwrap();
    let b = create_code(&c, "b", None, "", COLOR).unwrap();
    // Touching ranges of one code are merged on insert, so leave a gap between them.
    for i in 0..501 {
        add_coding(&c, d, a, i * 2, i * 2 + 1).unwrap();
    }
    let r = run_query(&c, "without", a, b, 0).unwrap();
    assert_eq!((r.hits.len(), r.total), (500, 501));
}

#[test]
fn query_hits_carry_utf16_offsets_for_the_reader() {
    let (_d, c) = project();
    let d = doc(&c, "\u{1F600} kopi pahit");
    let a = create_code(&c, "a", None, "", COLOR).unwrap();
    add_coding(&c, d, a, 2, 6).unwrap();
    let v = query_json(&c, "near", a, a, 0).unwrap();
    assert_eq!(v["total"], 1);
    assert_eq!((v["hits"][0]["start"].as_i64(), v["hits"][0]["end"].as_i64()), (Some(3), Some(7)));
    assert_eq!(v["hits"][0]["quote"], "kopi");
}

#[test]
fn word_tree_json_counts_across_documents_and_rejects_phrases() {
    let (_d, c) = project();
    let d1 = doc(&c, "Saya minum kopi pahit.");
    doc(&c, "Dia minum kopi manis.");
    let all = word_tree_json(&c, "Kopi", None).unwrap();
    assert_eq!((all["word"].as_str(), all["total"].as_i64()), (Some("kopi"), Some(2)));
    assert_eq!(all["before"][0]["word"], "minum");
    assert_eq!(all["before"][0]["count"], 2);
    assert_eq!(all["after"].as_array().unwrap().len(), 2);
    assert_eq!(word_tree_json(&c, "kopi", Some(d1)).unwrap()["total"], 1);
    assert!(word_tree_json(&c, "tidak ada", None).unwrap_err().to_string().contains("satu kata"));
    assert_eq!(word_tree_json(&c, "teh", None).unwrap()["total"], 0);
}

#[test]
fn matrix_files_have_header_rows_and_totals() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit");
    let a = create_code(&c, "kopi", None, "", COLOR).unwrap();
    add_coding(&c, d, a, 0, 4).unwrap();

    let csv = String::from_utf8(matrix_file(&c, "csv", false).unwrap()).unwrap();
    assert!(csv.contains("Kode,wawancara,Total") && csv.contains("kopi,1,1"));

    let bytes = matrix_file(&c, "xlsx", false).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut sheet = String::new();
    zip.by_name("xl/worksheets/sheet1.xml").unwrap().read_to_string(&mut sheet).unwrap();
    assert!(sheet.contains(">Total<") && sheet.contains("<c r=\"B2\"><v>1</v></c>") && sheet.contains("<c r=\"C2\"><v>1</v></c>"));
    assert!(matrix_file(&c, "pdf", false).is_err());
}
