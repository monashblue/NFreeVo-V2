use std::io::{Cursor, Write};

use nfreevo_core::csvout::csv_document;
use nfreevo_core::ooxml::{docx_parts, xlsx_parts, Block, Cell, Part};
use rusqlite::Connection;
use zip::write::SimpleFileOptions;

use crate::analysis::get_references;
use crate::codebook::{code_path, codebook_rows};
use crate::error::{Error, Result};
use crate::project::get_project_properties;
use crate::query::code_document_matrix;

pub fn codebook_csv(conn: &Connection) -> Result<String> {
    let rows: Vec<Vec<String>> = codebook_rows(conn)?
        .into_iter()
        .map(|r| vec![r.path, r.name, r.description, r.documents.to_string(), r.references.to_string()])
        .collect();
    Ok(csv_document(&["Jalur", "Nama", "Deskripsi", "Dokumen", "Kutipan"], &rows))
}

/// Offsets are code points, counted from 0, as stored.
pub fn references_csv(conn: &Connection, code_id: Option<i64>) -> Result<String> {
    let rows: Vec<Vec<String>> = get_references(conn, code_id, None)?
        .into_iter()
        .map(|r| vec![r.code_name, r.document_name, r.start_index.to_string(), r.end_index.to_string(), r.quote])
        .collect();
    Ok(csv_document(&["Kode", "Dokumen", "Mulai (karakter)", "Selesai (karakter)", "Kutipan"], &rows))
}

fn zip_parts(parts: Vec<Part>) -> Result<Vec<u8>> {
    let fail = |e: zip::result::ZipError| Error::Invalid(format!("Gagal menyusun berkas: {e}"));
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for p in parts {
        writer.start_file(p.path, SimpleFileOptions::default()).map_err(fail)?;
        writer.write_all(p.xml.as_bytes())?;
    }
    Ok(writer.finish().map_err(fail)?.into_inner())
}

pub fn codebook_xlsx(conn: &Connection) -> Result<Vec<u8>> {
    let rows: Vec<Vec<Cell>> = codebook_rows(conn)?
        .into_iter()
        .map(|r| vec![Cell::Text(r.path), Cell::Text(r.name), Cell::Text(r.description), Cell::Num(r.documents), Cell::Num(r.references)])
        .collect();
    zip_parts(xlsx_parts("Codebook", &["Jalur", "Nama", "Deskripsi", "Dokumen", "Kutipan"], &rows))
}

/// Offsets are code points, counted from 0, as in the CSV.
pub fn references_xlsx(conn: &Connection, code_id: Option<i64>) -> Result<Vec<u8>> {
    let rows: Vec<Vec<Cell>> = get_references(conn, code_id, None)?
        .into_iter()
        .map(|r| vec![Cell::Text(r.code_name), Cell::Text(r.document_name), Cell::Num(r.start_index), Cell::Num(r.end_index), Cell::Text(r.quote)])
        .collect();
    zip_parts(xlsx_parts("Kutipan", &["Kode", "Dokumen", "Mulai (karakter)", "Selesai (karakter)", "Kutipan"], &rows))
}

/// Quotes grouped under their code, in the order `get_references` returns them.
pub fn references_docx(conn: &Connection, code_id: Option<i64>) -> Result<Vec<u8>> {
    let mut blocks = vec![Block::Title(get_project_properties(conn)?.title), Block::Body("Laporan kutipan".to_string())];
    let refs = get_references(conn, code_id, None)?;
    if refs.is_empty() {
        blocks.push(Block::Body("Belum ada kutipan.".to_string()));
    }
    let mut current = None;
    for (i, r) in refs.iter().enumerate() {
        if current != Some(r.code_id) {
            current = Some(r.code_id);
            let count = refs[i..].iter().take_while(|x| x.code_id == r.code_id).count();
            blocks.push(Block::Heading(format!("{} ({count} kutipan)", code_path(conn, r.code_id)?)));
        }
        blocks.push(Block::Label(format!("{}, karakter {} sampai {}", r.document_name, r.start_index, r.end_index)));
        blocks.push(Block::Body(r.quote.clone()));
    }
    zip_parts(docx_parts(&blocks))
}

/// `format` is `csv` or `xlsx`.
pub fn matrix_file(conn: &Connection, format: &str, include_children: bool) -> Result<Vec<u8>> {
    let m = code_document_matrix(conn, include_children)?;
    let mut header: Vec<&str> = vec!["Kode"];
    header.extend(m.documents.iter().map(|d| d.1.as_str()));
    header.push("Total");
    match format {
        "csv" => {
            let rows: Vec<Vec<String>> = m
                .rows
                .iter()
                .map(|r| {
                    let mut line = vec![r.path.clone()];
                    line.extend(r.counts.iter().map(i64::to_string));
                    line.push(r.total.to_string());
                    line
                })
                .collect();
            Ok(csv_document(&header, &rows).into_bytes())
        }
        "xlsx" => {
            let rows: Vec<Vec<Cell>> = m
                .rows
                .iter()
                .map(|r| {
                    let mut line = vec![Cell::Text(r.path.clone())];
                    line.extend(r.counts.iter().map(|n| Cell::Num(*n)));
                    line.push(Cell::Num(r.total));
                    line
                })
                .collect();
            zip_parts(xlsx_parts("Matriks", &header, &rows))
        }
        _ => Err(Error::Invalid("Format ekspor matriks tidak dikenal.".to_string())),
    }
}

/// Framework Matrix as `csv` or `xlsx`. The filters in effect follow the table after a blank row.
pub fn framework_file(conn: &Connection, format: &str, spec: &crate::framework::Spec) -> Result<Vec<u8>> {
    use crate::framework::{filter_lines, framework_matrix};
    let fw = framework_matrix(conn, spec)?;
    let notes = filter_lines(conn, spec, &fw)?;
    let mut header: Vec<&str> = vec!["Kasus", "Dokumen"];
    header.extend(fw.columns.iter().map(|c| c.1.as_str()));
    header.push("Total kutipan");
    match format {
        "csv" => {
            let mut rows: Vec<Vec<String>> = fw
                .rows
                .iter()
                .map(|r| {
                    let mut line = vec![r.name.clone(), r.documents.to_string()];
                    line.extend(r.cells.iter().map(|c| c.export_text()));
                    line.push(r.total.to_string());
                    line
                })
                .collect();
            rows.push(Vec::new());
            rows.extend(notes.into_iter().map(|n| vec![n]));
            Ok(csv_document(&header, &rows).into_bytes())
        }
        "xlsx" => {
            let mut rows: Vec<Vec<Cell>> = fw
                .rows
                .iter()
                .map(|r| {
                    let mut line = vec![Cell::Text(r.name.clone()), Cell::Num(r.documents as i64)];
                    line.extend(r.cells.iter().map(|c| Cell::Text(c.export_text())));
                    line.push(Cell::Num(r.total as i64));
                    line
                })
                .collect();
            rows.push(Vec::new());
            rows.extend(notes.into_iter().map(|n| vec![Cell::Text(n)]));
            zip_parts(xlsx_parts("Framework Matrix", &header, &rows))
        }
        _ => Err(Error::Invalid("Format ekspor matriks tidak dikenal.".to_string())),
    }
}
