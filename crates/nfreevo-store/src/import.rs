use std::io::{Cursor, Read};

use nfreevo_core::docxtext::document_xml_to_text;
use nfreevo_core::pdftext::{has_text_layer, tidy_pdf_text};

use crate::error::{invalid, Result};

/// Larger than any real document body; stops a zip bomb from filling memory.
const MAX_XML_BYTES: u64 = 100 * 1024 * 1024;
const MAX_PDF_BYTES: usize = 100 * 1024 * 1024;

/// Text of a .docx file, one line per paragraph.
pub fn docx_text(raw: &[u8]) -> Result<String> {
    let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(raw)) else {
        return invalid("Berkas bukan DOCX yang valid.");
    };
    let Ok(entry) = archive.by_name("word/document.xml") else {
        return invalid("DOCX tidak memuat teks dokumen (word/document.xml).");
    };
    let mut xml = String::new();
    if entry.take(MAX_XML_BYTES).read_to_string(&mut xml).is_err() {
        return invalid("Isi DOCX tidak dapat dibaca.");
    }
    if xml.len() as u64 >= MAX_XML_BYTES {
        return invalid("DOCX terlalu besar untuk diimpor.");
    }
    Ok(document_xml_to_text(&xml))
}

/// Text of a digital PDF. Scans and image-only files are refused: there is no text to code.
pub fn pdf_text(raw: &[u8]) -> Result<String> {
    if !raw.starts_with(b"%PDF-") {
        return invalid("Berkas bukan PDF yang valid.");
    }
    if raw.len() > MAX_PDF_BYTES {
        return invalid("PDF terlalu besar untuk diimpor.");
    }
    // The extractor panics on some malformed files.
    let extracted = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(raw));
    let text = match extracted {
        Ok(Ok(text)) => tidy_pdf_text(&text),
        Ok(Err(e)) if e.to_string().to_lowercase().contains("encrypt") => {
            return invalid("PDF dikunci kata sandi. Buka kuncinya dulu, lalu simpan ulang sebagai PDF baru.");
        }
        Ok(Err(e)) => return invalid(&format!("PDF tidak dapat dibaca: {e}")),
        Err(_) => return invalid("PDF tidak dapat dibaca karena strukturnya rusak."),
    };
    if !has_text_layer(&text) {
        return invalid("PDF ini tidak punya lapisan teks, kemungkinan hasil pindai. Jalankan OCR dulu, lalu impor hasilnya sebagai TXT, DOCX, atau PDF yang bisa dipilih teksnya.");
    }
    Ok(text)
}
