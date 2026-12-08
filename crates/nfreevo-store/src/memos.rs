use nfreevo_core::textnorm::normalize_text;
use rusqlite::Connection;

use crate::error::{invalid, query_all, row_exists, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memo {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub document_id: Option<i64>,
    pub code_id: Option<i64>,
    pub updated_at: String,
}

/// A memo may hang on one document or one code, never both.
pub struct MemoFields<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub document_id: Option<i64>,
    pub code_id: Option<i64>,
}

pub fn list_memos(conn: &Connection) -> Result<Vec<Memo>> {
    query_all(
        conn,
        "SELECT id,title,body,document_id,code_id,updated_at FROM memo ORDER BY updated_at DESC,id DESC",
        [],
        |r| {
            Ok(Memo {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                document_id: r.get(3)?,
                code_id: r.get(4)?,
                updated_at: r.get(5)?,
            })
        },
    )
}

fn check(conn: &Connection, f: &MemoFields) -> Result<(String, String)> {
    let title = normalize_text(f.title).trim().to_string();
    if title.is_empty() {
        return invalid("Judul memo wajib diisi.");
    }
    if f.document_id.is_some() && f.code_id.is_some() {
        return invalid("Memo hanya boleh terkait satu dokumen atau satu kode, tidak keduanya.");
    }
    if let Some(id) = f.document_id {
        if !row_exists(conn, "document", id)? {
            return invalid("Dokumen tidak ditemukan.");
        }
    }
    if let Some(id) = f.code_id {
        if !row_exists(conn, "code", id)? {
            return invalid("Kode tidak ditemukan.");
        }
    }
    Ok((title, normalize_text(f.body).trim().to_string()))
}

pub fn create_memo(conn: &Connection, f: &MemoFields) -> Result<i64> {
    let (title, body) = check(conn, f)?;
    conn.execute(
        "INSERT INTO memo(title,body,document_id,code_id) VALUES(?1,?2,?3,?4)",
        rusqlite::params![title, body, f.document_id, f.code_id],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn update_memo(conn: &Connection, memo_id: i64, f: &MemoFields) -> Result<()> {
    let (title, body) = check(conn, f)?;
    let changed = conn.execute(
        "UPDATE memo SET title=?1,body=?2,document_id=?3,code_id=?4,updated_at=datetime('now') WHERE id=?5",
        rusqlite::params![title, body, f.document_id, f.code_id, memo_id],
    )?;
    if changed != 1 {
        return invalid("Memo tidak ditemukan.");
    }
    Ok(())
}

pub fn delete_memo(conn: &Connection, memo_id: i64) -> Result<()> {
    if conn.execute("DELETE FROM memo WHERE id=?1", [memo_id])? != 1 {
        return invalid("Memo tidak ditemukan.");
    }
    Ok(())
}
