use nfreevo_core::textnorm::normalize_metadata;
use rusqlite::{Connection, OptionalExtension};

use crate::error::{invalid, query_all, row_exists, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub position: i64,
}

pub fn list_folders(conn: &Connection) -> Result<Vec<Folder>> {
    query_all(conn, "SELECT id,parent_id,name,position FROM folder ORDER BY position,id", [], |r| {
        Ok(Folder { id: r.get(0)?, parent_id: r.get(1)?, name: r.get(2)?, position: r.get(3)? })
    })
}

fn clean_name(name: &str) -> Result<String> {
    let clean = normalize_metadata(Some(name));
    if clean.is_empty() {
        return invalid("Nama folder wajib diisi.");
    }
    Ok(clean)
}

pub fn create_folder(conn: &Connection, name: &str, parent_id: Option<i64>) -> Result<i64> {
    let clean = clean_name(name)?;
    if let Some(parent) = parent_id {
        if !row_exists(conn, "folder", parent)? {
            return invalid("Folder induk tidak ditemukan.");
        }
    }
    conn.execute("INSERT INTO folder(parent_id,name) VALUES(?1,?2)", rusqlite::params![parent_id, clean])?;
    Ok(conn.last_insert_rowid())
}

pub fn rename_folder(conn: &Connection, folder_id: i64, name: &str) -> Result<()> {
    let clean = clean_name(name)?;
    if conn.execute("UPDATE folder SET name=?1 WHERE id=?2", rusqlite::params![clean, folder_id])? == 0 {
        return invalid("Folder tidak ditemukan.");
    }
    Ok(())
}

/// True when `candidate` sits below `ancestor`, or when the parent chain loops.
fn is_descendant(conn: &Connection, candidate: i64, ancestor: i64) -> Result<bool> {
    let mut seen = std::collections::HashSet::new();
    let mut current = candidate;
    loop {
        let parent: Option<Option<i64>> = conn
            .query_row("SELECT parent_id FROM folder WHERE id=?1", [current], |r| r.get(0))
            .optional()?;
        match parent.flatten() {
            None => return Ok(false),
            Some(p) if p == ancestor || !seen.insert(p) => return Ok(true),
            Some(p) => current = p,
        }
    }
}

pub fn move_folder(conn: &Connection, folder_id: i64, new_parent_id: Option<i64>) -> Result<()> {
    if !row_exists(conn, "folder", folder_id)? {
        return invalid("Folder tidak ditemukan.");
    }
    if let Some(parent) = new_parent_id {
        if !row_exists(conn, "folder", parent)? {
            return invalid("Folder tujuan tidak ditemukan.");
        }
        if parent == folder_id || is_descendant(conn, parent, folder_id)? {
            return invalid("Folder tidak dapat dipindahkan ke dalam dirinya sendiri atau turunannya.");
        }
    }
    conn.execute("UPDATE folder SET parent_id=?1 WHERE id=?2", rusqlite::params![new_parent_id, folder_id])?;
    Ok(())
}

/// Deletes a folder without subfolders; its documents move to the project root.
/// Returns how many documents moved.
pub fn delete_folder(conn: &Connection, folder_id: i64) -> Result<usize> {
    let has_children = conn
        .query_row("SELECT 1 FROM folder WHERE parent_id=?1 LIMIT 1", [folder_id], |_| Ok(()))
        .optional()?
        .is_some();
    if has_children {
        return invalid("Folder tidak dapat dihapus karena masih memiliki subfolder.");
    }
    let tx = conn.unchecked_transaction()?;
    let moved = tx.execute("UPDATE document SET folder_id=NULL WHERE folder_id=?1", [folder_id])?;
    if tx.execute("DELETE FROM folder WHERE id=?1", [folder_id])? == 0 {
        return invalid("Folder tidak ditemukan.");
    }
    tx.commit()?;
    Ok(moved)
}

#[derive(Debug, PartialEq, Eq)]
pub struct FolderImpact {
    pub name: String,
    pub documents: i64,
    pub subfolders: i64,
}

/// What deleting the folder would affect. Show this before `delete_folder`.
pub fn folder_delete_impact(conn: &Connection, folder_id: i64) -> Result<FolderImpact> {
    let name: Option<String> =
        conn.query_row("SELECT name FROM folder WHERE id=?1", [folder_id], |r| r.get(0)).optional()?;
    let Some(name) = name else {
        return invalid("Folder tidak ditemukan.");
    };
    let count = |table: &str, column: &str| -> Result<i64> {
        let sql = format!("SELECT count(*) FROM {table} WHERE {column}=?1");
        Ok(conn.query_row(&sql, [folder_id], |r| r.get(0))?)
    };
    Ok(FolderImpact { name, documents: count("document", "folder_id")?, subfolders: count("folder", "parent_id")? })
}
