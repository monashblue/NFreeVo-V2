use nfreevo_core::textnorm::normalize_text;
use rusqlite::Connection;

use crate::error::{invalid, query_all, row_exists, unique_or, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub id: i64,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub id: i64,
    pub name: String,
}

pub fn list_cases(conn: &Connection) -> Result<Vec<Case>> {
    query_all(conn, "SELECT id,name,description FROM research_case ORDER BY name COLLATE NOCASE,id", [], |r| {
        Ok(Case { id: r.get(0)?, name: r.get(1)?, description: r.get(2)? })
    })
}

pub fn list_attributes(conn: &Connection) -> Result<Vec<Attribute>> {
    query_all(conn, "SELECT id,name FROM attribute ORDER BY name COLLATE NOCASE,id", [], |r| {
        Ok(Attribute { id: r.get(0)?, name: r.get(1)? })
    })
}

/// `(case_id, document_id)` pairs.
pub fn case_documents(conn: &Connection) -> Result<Vec<(i64, i64)>> {
    query_all(conn, "SELECT case_id,document_id FROM case_document ORDER BY case_id,document_id", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
}

/// `(case_id, attribute_id, value)` triples.
pub fn case_values(conn: &Connection) -> Result<Vec<(i64, i64, String)>> {
    query_all(conn, "SELECT case_id,attribute_id,value FROM case_attribute ORDER BY case_id,attribute_id", [], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })
}

fn clean_name(name: &str, what: &str) -> Result<String> {
    let name = normalize_text(name).trim().to_string();
    if name.is_empty() {
        return invalid(&format!("Nama {what} wajib diisi."));
    }
    Ok(name)
}

pub fn create_case(conn: &Connection, name: &str, description: &str) -> Result<i64> {
    let name = clean_name(name, "kasus")?;
    conn.execute(
        "INSERT INTO research_case(name,description) VALUES(?1,?2)",
        rusqlite::params![name, normalize_text(description).trim()],
    )
    .map_err(|e| unique_or(e, "Sudah ada kasus dengan nama itu."))?;
    Ok(conn.last_insert_rowid())
}

/// Saves name, description and attribute values together. An empty value removes that value.
pub fn update_case(conn: &Connection, case_id: i64, name: &str, description: &str, values: &[(i64, String)]) -> Result<()> {
    let name = clean_name(name, "kasus")?;
    for (attribute_id, _) in values {
        if !row_exists(conn, "attribute", *attribute_id)? {
            return invalid("Atribut tidak ditemukan.");
        }
    }
    let tx = conn.unchecked_transaction()?;
    let changed = tx
        .execute(
            "UPDATE research_case SET name=?1,description=?2 WHERE id=?3",
            rusqlite::params![name, normalize_text(description).trim(), case_id],
        )
        .map_err(|e| unique_or(e, "Sudah ada kasus dengan nama itu."))?;
    if changed != 1 {
        return invalid("Kasus tidak ditemukan.");
    }
    for (attribute_id, value) in values {
        let value = normalize_text(value).trim().to_string();
        if value.is_empty() {
            tx.execute("DELETE FROM case_attribute WHERE case_id=?1 AND attribute_id=?2", [case_id, *attribute_id])?;
        } else {
            tx.execute(
                "INSERT INTO case_attribute(case_id,attribute_id,value) VALUES(?1,?2,?3)
                 ON CONFLICT(case_id,attribute_id) DO UPDATE SET value=excluded.value",
                rusqlite::params![case_id, attribute_id, value],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Documents and their codes stay; only the case and its attribute values go.
pub fn delete_case(conn: &Connection, case_id: i64) -> Result<()> {
    if conn.execute("DELETE FROM research_case WHERE id=?1", [case_id])? != 1 {
        return invalid("Kasus tidak ditemukan.");
    }
    Ok(())
}

/// `None` takes the document out of its case.
pub fn assign_document(conn: &Connection, document_id: i64, case_id: Option<i64>) -> Result<()> {
    if !row_exists(conn, "document", document_id)? {
        return invalid("Dokumen tidak ditemukan.");
    }
    let Some(case_id) = case_id else {
        conn.execute("DELETE FROM case_document WHERE document_id=?1", [document_id])?;
        return Ok(());
    };
    if !row_exists(conn, "research_case", case_id)? {
        return invalid("Kasus tidak ditemukan.");
    }
    conn.execute(
        "INSERT INTO case_document(document_id,case_id) VALUES(?1,?2)
         ON CONFLICT(document_id) DO UPDATE SET case_id=excluded.case_id",
        [document_id, case_id],
    )?;
    Ok(())
}

pub fn create_attribute(conn: &Connection, name: &str) -> Result<i64> {
    let name = clean_name(name, "atribut")?;
    conn.execute("INSERT INTO attribute(name) VALUES(?1)", [name])
        .map_err(|e| unique_or(e, "Sudah ada atribut dengan nama itu."))?;
    Ok(conn.last_insert_rowid())
}

pub fn rename_attribute(conn: &Connection, attribute_id: i64, name: &str) -> Result<()> {
    let name = clean_name(name, "atribut")?;
    let changed = conn
        .execute("UPDATE attribute SET name=?1 WHERE id=?2", rusqlite::params![name, attribute_id])
        .map_err(|e| unique_or(e, "Sudah ada atribut dengan nama itu."))?;
    if changed != 1 {
        return invalid("Atribut tidak ditemukan.");
    }
    Ok(())
}

/// The values of this attribute on every case go with it.
pub fn delete_attribute(conn: &Connection, attribute_id: i64) -> Result<()> {
    if conn.execute("DELETE FROM attribute WHERE id=?1", [attribute_id])? != 1 {
        return invalid("Atribut tidak ditemukan.");
    }
    Ok(())
}
