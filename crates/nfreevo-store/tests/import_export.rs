mod common;
use common::{doc, project};
use nfreevo_store::coding::{add_coding, code_in_vivo};
use nfreevo_store::documents::get_content;
use std::io::{Cursor, Read};

use nfreevo_store::export::{codebook_csv, codebook_xlsx, references_csv, references_docx, references_xlsx};
use nfreevo_store::view::{export_file, import_file_bytes};

const SAMPLE: &[u8] = include_bytes!("fixtures/sample.docx");
const PDF_TEXT: &[u8] = include_bytes!("fixtures/sample.pdf");
const PDF_SCAN: &[u8] = include_bytes!("fixtures/scan.pdf");

#[test]
fn imports_docx_by_extension() {
    let (_d, c) = project();
    let id = import_file_bytes(&c, "Wawancara.DOCX", SAMPLE, None).unwrap();
    let text = get_content(&c, id).unwrap();
    assert!(text.starts_with("Wawancara 1\nSaya suka membaca di perpustakaan kampus.\n"));
    assert!(text.contains("miring & <aneh>"));
    assert!(text.contains("Emoji 😀 dan é"));
}

#[test]
fn rejects_bad_files_with_clear_messages() {
    let (_d, c) = project();
    assert!(import_file_bytes(&c, "a.docx", b"bukan zip", None).unwrap_err().to_string().contains("DOCX"));
    assert!(import_file_bytes(&c, "a.pdf", b"%PDF", None).unwrap_err().to_string().contains("PDF"));
    assert!(import_file_bytes(&c, "a.xyz", b"x", None).is_err());
}

#[test]
fn csv_exports_codebook_and_quotes() {
    let (_d, c) = project();
    let d = doc(&c, "dia bilang \"ya, tentu\" lalu pergi");
    let (k, _) = code_in_vivo(&c, d, 10, 24, "#8B7BA8").unwrap();
    add_coding(&c, d, k, 0, 3).unwrap();
    let book = codebook_csv(&c).unwrap();
    assert!(book.starts_with("\u{feff}Jalur,Nama,Deskripsi,Dokumen,Kutipan\r\n"));
    assert!(book.contains("\"\"ya, tentu\"\""));
    let refs = references_csv(&c, Some(k)).unwrap();
    assert_eq!(refs.matches("\r\n").count(), 3); // header + 2 quotes
}

fn zip_entry(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = String::new();
    archive.by_name(name).unwrap().read_to_string(&mut out).unwrap();
    out
}

#[test]
fn xlsx_exports_hold_quotes_and_numbers() {
    let (_d, c) = project();
    let d = doc(&c, "dia bilang \"ya\" & <pergi>");
    let (k, _) = code_in_vivo(&c, d, 10, 25, "#8B7BA8").unwrap();
    let refs = references_xlsx(&c, Some(k)).unwrap();
    let sheet = zip_entry(&refs, "xl/worksheets/sheet1.xml");
    assert!(sheet.contains("&quot;ya&quot; &amp; &lt;pergi&gt;"));
    assert!(sheet.contains("<c r=\"C2\"><v>10</v></c>") && sheet.contains("<c r=\"D2\"><v>25</v></c>"));
    let book = zip_entry(&codebook_xlsx(&c).unwrap(), "xl/worksheets/sheet1.xml");
    assert!(book.contains("<c r=\"E2\"><v>1</v></c>"));
    assert!(zip_entry(&refs, "[Content_Types].xml").contains("spreadsheetml.sheet.main"));
}

#[test]
fn docx_report_groups_quotes_under_their_code() {
    let (_d, c) = project();
    let d = doc(&c, "kopi pahit & manis");
    let (k, _) = code_in_vivo(&c, d, 0, 4, "#8B7BA8").unwrap();
    add_coding(&c, d, k, 5, 10).unwrap();
    let xml = zip_entry(&references_docx(&c, None).unwrap(), "word/document.xml");
    assert!(xml.contains("Laporan kutipan"));
    assert_eq!(xml.matches("Heading1").count(), 1);
    assert!(xml.contains("(2 kutipan)"));
    assert!(xml.contains("wawancara, karakter 0 sampai 4"));
    let (_d2, empty) = project();
    assert!(zip_entry(&references_docx(&empty, None).unwrap(), "word/document.xml").contains("Belum ada kutipan."));
}

#[test]
fn export_file_picks_the_writer_and_rejects_unknown_pairs() {
    let (_d, c) = project();
    assert!(export_file(&c, "codebook", "csv", None).unwrap().starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(export_file(&c, "codebook", "xlsx", None).unwrap().starts_with(b"PK"));
    assert!(export_file(&c, "references", "docx", None).unwrap().starts_with(b"PK"));
    assert!(export_file(&c, "codebook", "docx", None).is_err());
    assert!(export_file(&c, "references", "pdf", None).is_err());
}

#[test]
fn imports_digital_pdf_with_both_pages() {
    let (_d, c) = project();
    let id = import_file_bytes(&c, "Catatan.PDF", PDF_TEXT, None).unwrap();
    let text = get_content(&c, id).unwrap();
    assert!(text.contains("Saya suka membaca di perpustakaan kampus."));
    assert!(text.contains("Halaman dua berisi catatan lapangan."));
    assert!(!text.contains('\u{c}') && !text.ends_with('\n'));
}

#[test]
fn refuses_scanned_and_damaged_pdf_without_adding_a_document() {
    let (_d, c) = project();
    let scan = import_file_bytes(&c, "pindai.pdf", PDF_SCAN, None).unwrap_err().to_string();
    assert!(scan.contains("lapisan teks"));
    assert!(import_file_bytes(&c, "rusak.pdf", b"%PDF-1.4\nisi rusak tanpa objek", None).is_err());
    assert!(import_file_bytes(&c, "palsu.pdf", b"bukan pdf", None).unwrap_err().to_string().contains("PDF"));
    assert!(nfreevo_store::documents::list_documents(&c, None).unwrap().is_empty());
}
