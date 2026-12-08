mod common;
use common::project;
use nfreevo_store::cases::{assign_document, create_case};
use nfreevo_store::classification::{create_category, set_case_categories};
use nfreevo_store::codebook::create_code;
use nfreevo_store::coding::add_coding;
use nfreevo_store::documents::{add_document, NewDocument};
use nfreevo_store::export::framework_file;
use nfreevo_store::framework::{framework_cell, framework_matrix, framework_overview, set_summary, CellState, Sort, Spec};
use nfreevo_store::view::{framework_cell_json, framework_json, framework_spec};
use rusqlite::Connection;
use serde_json::json;
use std::io::{Cursor, Read};
use std::time::Instant;

const COLOR: &str = "#8B7BA8";

fn add(c: &Connection, name: &str, content: &str) -> i64 {
    add_document(c, &NewDocument { name, source_format: "txt", original_name: "x.txt", content, folder_id: None }).unwrap()
}

fn spec(codes: &[i64]) -> Spec {
    Spec { code_ids: codes.to_vec(), include_children: false, case_ids: None, category_id: None, include_unassigned: true, sort: Sort::Name }
}

#[test]
fn cell_states_separate_no_documents_empty_and_filled() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let budi = create_case(&c, "Budi", "").unwrap();
    create_case(&c, "Citra", "").unwrap();
    let d1 = add(&c, "w1", "kopi pahit");
    let d2 = add(&c, "w2", "teh manis");
    assign_document(&c, d1, Some(ada)).unwrap();
    assign_document(&c, d2, Some(budi)).unwrap();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    add_coding(&c, d1, kopi, 0, 4).unwrap();

    let fw = framework_matrix(&c, &spec(&[kopi])).unwrap();
    let state = |name: &str| fw.rows.iter().find(|r| r.name == name).unwrap().cells[0].state;
    assert_eq!(state("Ada"), CellState::Filled);
    assert_eq!(state("Budi"), CellState::Empty);
    assert_eq!(state("Citra"), CellState::NoDocuments);
    assert_eq!(fw.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Ada", "Budi", "Citra", "(Tanpa kasus)"]);
    assert_eq!(state("(Tanpa kasus)"), CellState::NoDocuments);
}

#[test]
fn case_with_several_documents_lists_each_excerpt_once() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let d1 = add(&c, "w1", "kopi pahit, kopi manis");
    let d2 = add(&c, "w2", "kopi susu");
    assign_document(&c, d1, Some(ada)).unwrap();
    assign_document(&c, d2, Some(ada)).unwrap();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    let rasa = create_code(&c, "rasa", None, "", COLOR).unwrap();
    add_coding(&c, d1, kopi, 0, 4).unwrap();
    add_coding(&c, d1, kopi, 12, 16).unwrap();
    add_coding(&c, d2, kopi, 0, 4).unwrap();
    // the same text under a second code must not duplicate the first column
    add_coding(&c, d1, rasa, 0, 10).unwrap();

    let fw = framework_matrix(&c, &spec(&[kopi, rasa])).unwrap();
    let row = &fw.rows[0];
    assert_eq!(row.documents, 2);
    assert_eq!(row.cells[0].excerpts.len(), 3);
    assert_eq!(row.cells[1].excerpts.len(), 1);
    assert_eq!(row.total, 4);
    let places: Vec<_> = row.cells[0].excerpts.iter().map(|e| (e.document_name.as_str(), e.start_index, e.quote.as_str())).collect();
    assert_eq!(places, [("w1", 0, "kopi"), ("w1", 12, "kopi"), ("w2", 0, "kopi")]);
}

#[test]
fn code_without_excerpts_gives_empty_column_and_sub_codes_follow_the_option() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let d1 = add(&c, "w1", "kopi pahit");
    assign_document(&c, d1, Some(ada)).unwrap();
    let minuman = create_code(&c, "minuman", None, "", COLOR).unwrap();
    let kopi = create_code(&c, "kopi", Some(minuman), "", COLOR).unwrap();
    let kosong = create_code(&c, "kosong", None, "", COLOR).unwrap();
    add_coding(&c, d1, kopi, 0, 4).unwrap();

    let mut s = spec(&[minuman, kosong]);
    let direct = framework_matrix(&c, &s).unwrap();
    assert_eq!(direct.rows[0].cells[0].state, CellState::Empty);
    assert_eq!(direct.rows[0].cells[1].state, CellState::Empty);
    s.include_children = true;
    let with_children = framework_matrix(&c, &s).unwrap();
    assert_eq!(with_children.rows[0].cells[0].excerpts.len(), 1);
    assert_eq!(with_children.rows[0].cells[0].excerpts[0].code_id, kopi);
    assert_eq!(with_children.columns[0].1, "minuman");
    assert_eq!(with_children.rows[0].cells[1].state, CellState::Empty);

    // parent and child both as columns: the coding shows in both, the row total counts it once
    let both = framework_matrix(&c, &Spec { include_children: true, ..spec(&[minuman, kopi]) }).unwrap();
    assert_eq!(both.rows[0].cells[0].excerpts.len(), 1);
    assert_eq!(both.rows[0].cells[1].excerpts.len(), 1);
    assert_eq!(both.rows[0].total, 1);
}

#[test]
fn filters_and_sorting() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let budi = create_case(&c, "Budi", "").unwrap();
    let d1 = add(&c, "w1", "kopi");
    let d2 = add(&c, "w2", "kopi kopi");
    let d3 = add(&c, "w3", "lepas kopi");
    assign_document(&c, d1, Some(ada)).unwrap();
    assign_document(&c, d2, Some(budi)).unwrap();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    add_coding(&c, d1, kopi, 0, 4).unwrap();
    add_coding(&c, d2, kopi, 0, 4).unwrap();
    add_coding(&c, d2, kopi, 5, 9).unwrap();
    add_coding(&c, d3, kopi, 6, 10).unwrap();

    let by_total = framework_matrix(&c, &Spec { sort: Sort::Total, ..spec(&[kopi]) }).unwrap();
    let names: Vec<_> = by_total.rows.iter().map(|r| (r.name.as_str(), r.total)).collect();
    assert_eq!(names, [("Budi", 2), ("Ada", 1), ("(Tanpa kasus)", 1)]);

    let only_ada = framework_matrix(&c, &Spec { case_ids: Some(vec![ada]), ..spec(&[kopi]) }).unwrap();
    assert_eq!(only_ada.rows.len(), 1, "a case filter drops the row without a case");

    let group = create_category(&c, "Kelompok A", "", None).unwrap();
    set_case_categories(&c, budi, &[group]).unwrap();
    let in_group = framework_matrix(&c, &Spec { category_id: Some(group), ..spec(&[kopi]) }).unwrap();
    assert_eq!(in_group.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Budi"]);

    let hidden = framework_matrix(&c, &Spec { include_unassigned: false, ..spec(&[kopi]) }).unwrap();
    assert_eq!(hidden.rows.len(), 2);
}

#[test]
fn bad_requests_are_rejected() {
    let (_d, c) = project();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    assert!(framework_matrix(&c, &spec(&[])).is_err());
    assert!(framework_matrix(&c, &spec(&[kopi + 99])).is_err());
    assert!(framework_matrix(&c, &Spec { case_ids: Some(vec![42]), ..spec(&[kopi]) }).is_err());
    assert!(framework_matrix(&c, &Spec { category_id: Some(42), ..spec(&[kopi]) }).is_err());
    assert!(framework_spec(&json!({"codeIds": [1], "sort": "acak"})).is_err());
    assert!(framework_spec(&json!({"codeIds": ["a"]})).is_err());
    assert!(framework_file(&c, "pdf", &spec(&[kopi])).is_err());
}

#[test]
fn json_offsets_are_utf16_and_point_at_the_quote() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let d1 = add(&c, "w1", "😀 kopi");
    assign_document(&c, d1, Some(ada)).unwrap();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    add_coding(&c, d1, kopi, 2, 6).unwrap();
    let v = framework_json(&c, &json!({"codeIds": [kopi], "includeUnassigned": false})).unwrap();
    let cell = &v["rows"][0]["cells"][0];
    assert_eq!(cell["state"], "filled");
    assert_eq!(cell["count"], 1);
    assert_eq!(cell["hasSummary"], false);
    assert!(cell.get("excerpts").is_none());
    assert!(cell.get("summary").is_none());
    assert_eq!(v["columns"][0]["path"], "kopi");

    let detail = framework_cell_json(&c, Some(ada), kopi, false).unwrap();
    let e = &detail["excerpts"][0];
    assert_eq!(detail["state"], "filled");
    assert_eq!(e["quote"], "kopi");
    assert_eq!((e["start"].as_i64(), e["end"].as_i64()), (Some(3), Some(7)));
}

#[test]
fn csv_and_xlsx_match_the_matrix_and_defuse_formulas() {
    let (_d, c) = project();
    let ada = create_case(&c, "=Ada", "").unwrap();
    create_case(&c, "Budi", "").unwrap();
    let d1 = add(&c, "w1", "dia bilang \"kopi\", lalu\npergi");
    assign_document(&c, d1, Some(ada)).unwrap();
    let kopi = create_code(&c, "kopi", None, "", COLOR).unwrap();
    add_coding(&c, d1, kopi, 0, 29).unwrap();
    let s = spec(&[kopi]);

    let csv = String::from_utf8(framework_file(&c, "csv", &s).unwrap()).unwrap();
    assert!(csv.starts_with("\u{feff}Kasus,Dokumen,kopi,Total kutipan\r\n"));
    assert!(csv.contains("'=Ada,1,\"dia bilang \"\"kopi\"\", lalu\npergi [w1, karakter 0-29]\",1\r\n"));
    assert!(csv.contains("Budi,0,[tanpa dokumen],0\r\n"));
    assert!(csv.contains("Kolom: 1 kode, sub-kode tidak dihitung."));

    let xlsx = framework_file(&c, "xlsx", &s).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(xlsx)).unwrap();
    let mut sheet = String::new();
    zip.by_name("xl/worksheets/sheet1.xml").unwrap().read_to_string(&mut sheet).unwrap();
    assert!(sheet.contains("[w1, karakter 0-29]"));
    assert!(sheet.contains("[tanpa dokumen]"));
    assert!(sheet.contains("Urutan baris: nama kasus."));
}

#[test]
fn large_matrix_stays_fast() {
    let (_d, c) = project();
    let text = "kata ".repeat(40);
    let codes: Vec<i64> = (0..40).map(|i| create_code(&c, &format!("kode{i}"), None, "", COLOR).unwrap()).collect();
    for i in 0..300 {
        let case = create_case(&c, &format!("Kasus {i:03}"), "").unwrap();
        let d = add(&c, &format!("dok{i:03}"), &text);
        assign_document(&c, d, Some(case)).unwrap();
        for (j, code) in codes.iter().enumerate() {
            if (i + j) % 3 == 0 {
                add_coding(&c, d, *code, (j * 5) as i64, (j * 5 + 4) as i64).unwrap();
            }
        }
    }
    let started = Instant::now();
    let fw = framework_matrix(&c, &spec(&codes)).unwrap();
    let filled: usize = fw.rows.iter().map(|r| r.cells.iter().filter(|x| x.state == CellState::Filled).count()).sum();
    assert_eq!(fw.rows.len(), 301);
    assert_eq!(filled, (0..300).map(|i| (0..40).filter(|j| (i + j) % 3 == 0).count()).sum::<usize>());
    assert!(started.elapsed().as_secs() < 5, "matriks 300 x 40 lebih lambat dari 5 detik");
}

#[test]
fn cell_detail_handles_subcodes_utf16_emoji_summaries_and_unassigned_row() {
    let (_d, c) = project();
    let ada = create_case(&c, "Ada", "").unwrap();
    let budi = create_case(&c, "Budi", "").unwrap();
    let d_ada = add(&c, "w1", "😀 kopi pahit");
    let d_unassigned = add(&c, "w2", "😀😀 teh manis");
    assign_document(&c, d_ada, Some(ada)).unwrap();

    let minuman = create_code(&c, "minuman", None, "", COLOR).unwrap();
    let kopi = create_code(&c, "kopi", Some(minuman), "", COLOR).unwrap();
    let teh = create_code(&c, "teh", Some(minuman), "", COLOR).unwrap();

    // "😀 kopi pahit": '😀'=0..1, ' '=1..2, "kopi"=2..6 (UTF-16: 3..7)
    add_coding(&c, d_ada, kopi, 2, 6).unwrap();
    // "😀😀 teh manis": "teh"=3..6 in code points, and two 2-unit emoji -> UTF-16: 5..8
    add_coding(&c, d_unassigned, teh, 3, 6).unwrap();
    set_summary(&c, ada, minuman, "Ringkasan minuman Ada").unwrap();

    // Overview carries state, count, hasSummary, and row total without full quotes
    let ov = framework_overview(&c, &Spec { include_children: true, ..spec(&[minuman, kopi]) }).unwrap();
    assert_eq!(ov.rows[0].cells[0].count, 1);
    assert!(ov.rows[0].cells[0].has_summary);
    assert_eq!(ov.rows[0].total, 1, "parent + child column still counts coding once in row total");
    let overview_json = framework_json(&c, &json!({"codeIds": [minuman], "includeChildren": true, "includeUnassigned": true})).unwrap();
    assert_eq!(overview_json["rows"][0]["cells"][0], json!({"state": "filled", "count": 1, "hasSummary": true}));
    assert_eq!(overview_json["rows"][1]["cells"][0], json!({"state": "noDocuments", "count": 0, "hasSummary": false}));
    assert_eq!(overview_json["rows"][2]["name"], "(Tanpa kasus)");
    assert_eq!(overview_json["rows"][2]["cells"][0], json!({"state": "filled", "count": 1, "hasSummary": false}));

    // Sub-code option on framework_cell
    let direct = framework_cell(&c, Some(ada), minuman, false).unwrap();
    assert_eq!(direct.state, CellState::Empty);
    assert!(direct.excerpts.is_empty());
    assert_eq!(direct.summary.as_deref(), Some("Ringkasan minuman Ada"));

    let with_sub = framework_cell_json(&c, Some(ada), minuman, true).unwrap();
    assert_eq!(with_sub["state"], "filled");
    assert_eq!(with_sub["summary"], "Ringkasan minuman Ada");
    assert_eq!(with_sub["excerpts"].as_array().unwrap().len(), 1);
    assert_eq!(with_sub["excerpts"][0]["codeId"], kopi);
    assert_eq!(with_sub["excerpts"][0]["quote"], "kopi");
    assert_eq!((with_sub["excerpts"][0]["start"].as_i64(), with_sub["excerpts"][0]["end"].as_i64()), (Some(3), Some(7)));

    // Case without documents
    let no_docs = framework_cell_json(&c, Some(budi), minuman, true).unwrap();
    assert_eq!(no_docs["state"], "noDocuments");
    assert!(no_docs["excerpts"].as_array().unwrap().is_empty());

    // Unassigned row (case_id = None) with UTF-16 emoji offsets and sub-code
    let unassigned_direct = framework_cell_json(&c, None, minuman, false).unwrap();
    assert_eq!(unassigned_direct["state"], "empty");
    assert!(unassigned_direct["summary"].is_null());

    let unassigned_sub = framework_cell_json(&c, None, minuman, true).unwrap();
    assert_eq!(unassigned_sub["state"], "filled");
    assert!(unassigned_sub["summary"].is_null());
    assert_eq!(unassigned_sub["excerpts"].as_array().unwrap().len(), 1);
    assert_eq!(unassigned_sub["excerpts"][0]["documentId"], d_unassigned);
    assert_eq!(unassigned_sub["excerpts"][0]["quote"], "teh");
    assert_eq!((unassigned_sub["excerpts"][0]["start"].as_i64(), unassigned_sub["excerpts"][0]["end"].as_i64()), (Some(5), Some(8)));

    // Unknown case or code is rejected
    assert!(framework_cell(&c, Some(ada + 99), minuman, false).is_err());
    assert!(framework_cell(&c, Some(ada), minuman + 99, false).is_err());
}
