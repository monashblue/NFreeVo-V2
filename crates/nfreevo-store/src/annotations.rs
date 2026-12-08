use nfreevo_core::textnorm::normalize_text;
use rusqlite::{Connection, OptionalExtension};

use crate::error::{invalid, query_all, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    pub id: i64,
    pub document_id: i64,
    pub start_index: i64,
    pub end_index: i64,
    pub body: String,
}

pub fn list_annotations(conn: &Connection, document_id: i64) -> Result<Vec<Annotation>> {
    query_all(
        conn,
        "SELECT id,document_id,start_index,end_index,body FROM annotation
         WHERE document_id=?1 ORDER BY start_index,end_index,id",
        [document_id],
        |r| {
            Ok(Annotation {
                id: r.get(0)?,
                document_id: r.get(1)?,
                start_index: r.get(2)?,
                end_index: r.get(3)?,
                body: r.get(4)?,
            })
        },
    )
}

fn clean_body(body: &str) -> Result<String> {
    let body = normalize_text(body).trim().to_string();
    if body.is_empty() {
        return invalid("Isi anotasi tidak boleh kosong.");
    }
    Ok(body)
}

pub fn create_annotation(conn: &Connection, document_id: i64, start: i64, end: i64, body: &str) -> Result<i64> {
    let body = clean_body(body)?;
    let length: Option<i64> = conn
        .query_row("SELECT content_length FROM document WHERE id=?1", [document_id], |r| r.get(0))
        .optional()?;
    let Some(length) = length else {
        return invalid("Dokumen tidak ditemukan.");
    };
    if start < 0 || end <= start || end > length {
        return invalid("Rentang anotasi berada di luar isi dokumen.");
    }
    conn.execute(
        "INSERT INTO annotation(document_id,start_index,end_index,body) VALUES(?1,?2,?3,?4)",
        rusqlite::params![document_id, start, end, body],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update_annotation(conn: &Connection, annotation_id: i64, body: &str) -> Result<()> {
    let body = clean_body(body)?;
    let changed = conn.execute(
        "UPDATE annotation SET body=?1,updated_at=datetime('now') WHERE id=?2",
        rusqlite::params![body, annotation_id],
    )?;
    if changed != 1 {
        return invalid("Anotasi tidak ditemukan.");
    }
    Ok(())
}

pub fn delete_annotation(conn: &Connection, annotation_id: i64) -> Result<()> {
    if conn.execute("DELETE FROM annotation WHERE id=?1", [annotation_id])? != 1 {
        return invalid("Anotasi tidak ditemukan.");
    }
    Ok(())
}
