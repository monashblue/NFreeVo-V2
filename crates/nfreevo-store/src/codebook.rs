use std::collections::HashSet;

use nfreevo_core::textnorm::normalize_metadata;
use rusqlite::{Connection, OptionalExtension};

use crate::error::{invalid, query_all, row_exists, unique_or, Result};

pub const DEFAULT_COLOR: &str = "#8B7BA8";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub description: String,
    pub color: String,
    pub position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodebookRow {
    pub path: String,
    pub name: String,
    pub description: String,
    pub documents: i64,
    pub references: i64,
}

pub fn list_codes(conn: &Connection) -> Result<Vec<Code>> {
    query_all(
        conn,
        "SELECT id,parent_id,name,description,color,position FROM code ORDER BY position,id",
        [],
        |r| {
            Ok(Code {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
                color: r.get(4)?,
                position: r.get(5)?,
            })
        },
    )
}

/// "Induk / Anak / Cucu". Fails if the parent chain loops.
pub fn code_path(conn: &Connection, code_id: i64) -> Result<String> {
    let mut parts = Vec::new();
    let mut seen = HashSet::new();
    let mut current = Some(code_id);
    while let Some(id) = current {
        let row: Option<(String, Option<i64>)> = conn
            .query_row("SELECT name,parent_id FROM code WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((name, parent)) = row else { break };
        if !seen.insert(id) {
            return invalid("Siklus hierarki kode terdeteksi.");
        }
        parts.push(name);
        current = parent;
    }
    parts.reverse();
    Ok(parts.join(" / "))
}

pub fn codebook_rows(conn: &Connection) -> Result<Vec<CodebookRow>> {
    let mut rows = Vec::new();
    for code in list_codes(conn)? {
        let (documents, references): (i64, i64) = conn.query_row(
            "SELECT COUNT(DISTINCT document_id),COUNT(*) FROM coding WHERE code_id=?1",
            [code.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        rows.push(CodebookRow {
            path: code_path(conn, code.id)?,
            name: code.name,
            description: code.description,
            documents,
            references,
        });
    }
    Ok(rows)
}

fn assert_parent_valid(conn: &Connection, code_id: i64, parent_id: Option<i64>) -> Result<()> {
    let Some(parent) = parent_id else { return Ok(()) };
    if parent == code_id {
        return invalid("Kode tidak dapat menjadi induk bagi dirinya sendiri.");
    }
    if !row_exists(conn, "code", parent)? {
        return invalid("Kode induk tidak ditemukan.");
    }
    let mut current = Some(parent);
    while let Some(id) = current {
        if id == code_id {
            return invalid("Pemindahan ditolak karena akan membentuk siklus hierarki.");
        }
        current = conn
            .query_row("SELECT parent_id FROM code WHERE id=?1", [id], |r| r.get::<_, Option<i64>>(0))
            .optional()?
            .flatten();
    }
    Ok(())
}

pub fn create_code(
    conn: &Connection,
    name: &str,
    parent_id: Option<i64>,
    description: &str,
    color: &str,
) -> Result<i64> {
    let name = normalize_metadata(Some(name));
    if name.is_empty() {
        return invalid("Nama kode tidak boleh kosong.");
    }
    if let Some(parent) = parent_id {
        if !row_exists(conn, "code", parent)? {
            return invalid("Kode induk tidak ditemukan.");
        }
    }
    conn.execute(
        "INSERT INTO code(parent_id,name,description,color) VALUES(?1,?2,?3,?4)",
        rusqlite::params![parent_id, name, normalize_metadata(Some(description)), color],
    )
    .map_err(|e| unique_or(e, "Nama kode pada tingkat yang sama sudah digunakan."))?;
    Ok(conn.last_insert_rowid())
}

/// `None` for `description` or `color` keeps the current value.
pub fn rename_code(
    conn: &Connection,
    code_id: i64,
    name: &str,
    description: Option<&str>,
    color: Option<&str>,
) -> Result<()> {
    let name = normalize_metadata(Some(name));
    if name.is_empty() {
        return invalid("Nama kode tidak boleh kosong.");
    }
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    let description = description.map(|d| normalize_metadata(Some(d)));
    conn.execute(
        "UPDATE code SET name=?1,description=COALESCE(?2,description),color=COALESCE(?3,color) WHERE id=?4",
        rusqlite::params![name, description, color, code_id],
    )
    .map_err(|e| unique_or(e, "Nama kode pada tingkat yang sama sudah digunakan."))?;
    Ok(())
}

pub fn move_code(conn: &Connection, code_id: i64, parent_id: Option<i64>) -> Result<()> {
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    assert_parent_valid(conn, code_id, parent_id)?;
    conn.execute("UPDATE code SET parent_id=?1 WHERE id=?2", rusqlite::params![parent_id, code_id])
        .map_err(|e| unique_or(e, "Induk tujuan sudah memiliki kode dengan nama yang sama."))?;
    Ok(())
}

/// `code_id` followed by all its descendants, parents before children.
pub fn branch_ids(conn: &Connection, code_id: i64) -> Result<Vec<i64>> {
    let mut order = vec![code_id];
    let mut next = 0;
    while next < order.len() {
        let children: Vec<i64> =
            query_all(conn, "SELECT id FROM code WHERE parent_id=?1", [order[next]], |r| r.get(0))?;
        let fresh: Vec<i64> = children.into_iter().filter(|c| !order.contains(c)).collect();
        order.extend(fresh);
        next += 1;
    }
    Ok(order)
}

/// What deleting a code with its whole branch would remove. Counts include sub-codes.
#[derive(Debug, PartialEq, Eq)]
pub struct CodeImpact {
    pub name: String,
    pub subcodes: i64,
    pub references: i64,
    pub documents: i64,
}

pub fn code_delete_impact(conn: &Connection, code_id: i64) -> Result<CodeImpact> {
    let name: Option<String> =
        conn.query_row("SELECT name FROM code WHERE id=?1", [code_id], |r| r.get(0)).optional()?;
    let Some(name) = name else {
        return invalid("Kode tidak ditemukan.");
    };
    let ids = branch_ids(conn, code_id)?;
    // The ids are integers read from the database, so joining them into the SQL is safe.
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let sql = format!("SELECT COUNT(DISTINCT document_id),COUNT(*) FROM coding WHERE code_id IN ({list})");
    let (documents, references): (i64, i64) = conn.query_row(&sql, [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(CodeImpact { name, subcodes: ids.len() as i64 - 1, references, documents })
}

/// The caller should make a backup first: this removes the code's references too.
pub fn delete_code(conn: &Connection, code_id: i64, delete_branch: bool) -> Result<()> {
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    let order = branch_ids(conn, code_id)?;
    if order.len() > 1 && !delete_branch {
        return invalid("Kode masih memiliki sub-kode. Pilih hapus seluruh cabang.");
    }
    let tx = conn.unchecked_transaction()?;
    // Children come after their parents in `order`, so delete from the end.
    for id in order.iter().rev() {
        tx.execute("DELETE FROM code WHERE id=?1", [id])?;
    }
    tx.commit()?;
    Ok(())
}
