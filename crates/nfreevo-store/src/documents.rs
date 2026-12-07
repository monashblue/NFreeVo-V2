use nfreevo_core::textnorm::normalize_metadata;
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::error::{invalid, query_all, row_exists, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentInfo {
    pub id: i64,
    pub folder_id: Option<i64>,
    pub name: String,
    pub source_format: String,
    pub original_name: String,
}

pub struct NewDocument<'a> {
    pub name: &'a str,
    /// `txt`, `docx`, or `pdf`.
    pub source_format: &'a str,
    pub original_name: &'a str,
    /// Already normalized text. It cannot be changed after import.
    pub content: &'a str,
    pub folder_id: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DeleteImpact {
    pub name: String,
    pub quotes: i64,
    pub annotations: i64,
}

/// Documents in one folder, or at the project root when `folder_id` is `None`.
pub fn list_documents(conn: &Connection, folder_id: Option<i64>) -> Result<Vec<DocumentInfo>> {
    query_all(
        conn,
        "SELECT id,folder_id,name,source_format,original_name FROM document
         WHERE folder_id IS ?1 ORDER BY imported_at,id",
        [folder_id],
        |r| {
            Ok(DocumentInfo {
                id: r.get(0)?,
                folder_id: r.get(1)?,
                name: r.get(2)?,
                source_format: r.get(3)?,
                original_name: r.get(4)?,
            })
        },
    )
}

pub fn get_content(conn: &Connection, document_id: i64) -> Result<String> {
    let content: Option<String> =
        conn.query_row("SELECT content FROM document WHERE id=?1", [document_id], |r| r.get(0)).optional()?;
    content.map_or_else(|| invalid("Dokumen tidak ditemukan."), Ok)
}

pub fn add_document(conn: &Connection, doc: &NewDocument) -> Result<i64> {
    let digest = format!("{:x}", Sha256::digest(doc.content.as_bytes()));
    conn.execute(
        "INSERT INTO document(folder_id,name,source_format,original_name,content,content_length,content_sha256)
         VALUES(?1,?2,?3,?4,?5,?6,?7)",
        rusqlite::params![
            doc.folder_id,
            doc.name,
            doc.source_format,
            doc.original_name,
            doc.content,
            doc.content.chars().count() as i64,
            digest
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn rename_document(conn: &Connection, document_id: i64, name: &str) -> Result<()> {
    let clean = normalize_metadata(Some(name));
    if clean.is_empty() {
        return invalid("Nama dokumen wajib diisi.");
    }
    if conn.execute("UPDATE document SET name=?1 WHERE id=?2", rusqlite::params![clean, document_id])? == 0 {
        return invalid("Dokumen tidak ditemukan.");
    }
    Ok(())
}

pub fn move_document(conn: &Connection, document_id: i64, folder_id: Option<i64>) -> Result<()> {
    if !row_exists(conn, "document", document_id)? {
        return invalid("Dokumen tidak ditemukan.");
    }
    if let Some(folder) = folder_id {
        if !row_exists(conn, "folder", folder)? {
            return invalid("Folder tujuan tidak ditemukan.");
        }
    }
    conn.execute("UPDATE document SET folder_id=?1 WHERE id=?2", rusqlite::params![folder_id, document_id])?;
    Ok(())
}

/// What deleting the document would take with it. Show this before `delete_document`.
pub fn document_delete_impact(conn: &Connection, document_id: i64) -> Result<DeleteImpact> {
    let name: Option<String> =
        conn.query_row("SELECT name FROM document WHERE id=?1", [document_id], |r| r.get(0)).optional()?;
    let Some(name) = name else {
        return invalid("Dokumen tidak ditemukan.");
    };
    let count = |table: &str| -> Result<i64> {
        let sql = format!("SELECT count(*) FROM {table} WHERE document_id=?1");
        Ok(conn.query_row(&sql, [document_id], |r| r.get(0))?)
    };
    Ok(DeleteImpact { name, quotes: count("coding")?, annotations: count("annotation")? })
}

pub fn delete_document(conn: &Connection, document_id: i64) -> Result<()> {
    if conn.execute("DELETE FROM document WHERE id=?1", [document_id])? == 0 {
        return invalid("Dokumen tidak ditemukan.");
    }
    Ok(())
}
