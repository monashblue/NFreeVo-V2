//! Classification categories (M3). A category is not a thematic code: it groups
//! cases and documents, never text ranges. Categories form a tree, and one case
//! or document may sit in several categories.

use nfreevo_core::textnorm::normalize_text;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{invalid, query_all, row_exists, unique_or, Result};

const DUPLICATE: &str = "Sudah ada kategori dengan nama itu pada induk yang sama.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub parent_id: Option<i64>,
    /// Cases linked directly to this category.
    pub case_count: i64,
    /// Documents linked directly to this category.
    pub document_count: i64,
}

pub fn list_categories(conn: &Connection) -> Result<Vec<Category>> {
    query_all(
        conn,
        "SELECT c.id,c.name,c.description,c.parent_id,
                (SELECT count(*) FROM category_case x WHERE x.category_id=c.id),
                (SELECT count(*) FROM category_document x WHERE x.category_id=c.id)
         FROM category c ORDER BY ifnull(c.parent_id,0), c.name COLLATE NOCASE, c.id",
        [],
        |r| {
            Ok(Category {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                parent_id: r.get(3)?,
                case_count: r.get(4)?,
                document_count: r.get(5)?,
            })
        },
    )
}

/// `(category_id, case_id)` pairs.
pub fn category_cases(conn: &Connection) -> Result<Vec<(i64, i64)>> {
    query_all(conn, "SELECT category_id,case_id FROM category_case ORDER BY category_id,case_id", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
}

/// `(category_id, document_id)` pairs.
pub fn category_documents(conn: &Connection) -> Result<Vec<(i64, i64)>> {
    query_all(conn, "SELECT category_id,document_id FROM category_document ORDER BY category_id,document_id", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
}

fn clean_name(name: &str) -> Result<String> {
    let name = normalize_text(name).trim().to_string();
    if name.is_empty() {
        return invalid("Nama kategori wajib diisi.");
    }
    Ok(name)
}

fn check_parent(conn: &Connection, parent_id: Option<i64>) -> Result<()> {
    match parent_id {
        Some(p) if !row_exists(conn, "category", p)? => invalid("Kategori induk tidak ditemukan."),
        _ => Ok(()),
    }
}

pub fn create_category(conn: &Connection, name: &str, description: &str, parent_id: Option<i64>) -> Result<i64> {
    let name = clean_name(name)?;
    check_parent(conn, parent_id)?;
    conn.execute(
        "INSERT INTO category(name,description,parent_id) VALUES(?1,?2,?3)",
        params![name, normalize_text(description).trim(), parent_id],
    )
    .map_err(|e| unique_or(e, DUPLICATE))?;
    Ok(conn.last_insert_rowid())
}

pub fn update_category(conn: &Connection, category_id: i64, name: &str, description: &str) -> Result<()> {
    let name = clean_name(name)?;
    let changed = conn
        .execute(
            "UPDATE category SET name=?1,description=?2 WHERE id=?3",
            params![name, normalize_text(description).trim(), category_id],
        )
        .map_err(|e| unique_or(e, DUPLICATE))?;
    if changed != 1 {
        return invalid("Kategori tidak ditemukan.");
    }
    Ok(())
}

/// Ids of the category and everything below it.
fn subtree(conn: &Connection, category_id: i64) -> Result<Vec<i64>> {
    query_all(
        conn,
        "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION SELECT c.id FROM category c JOIN sub ON c.parent_id=sub.id)
         SELECT id FROM sub ORDER BY id",
        [category_id],
        |r| r.get(0),
    )
}

/// Moves a category under `parent_id`, or to the top level when `None`.
pub fn move_category(conn: &Connection, category_id: i64, parent_id: Option<i64>) -> Result<()> {
    if !row_exists(conn, "category", category_id)? {
        return invalid("Kategori tidak ditemukan.");
    }
    check_parent(conn, parent_id)?;
    if let Some(p) = parent_id {
        if subtree(conn, category_id)?.contains(&p) {
            return invalid("Kategori tidak dapat dipindahkan ke dirinya sendiri atau ke subkategorinya.");
        }
    }
    conn.execute("UPDATE category SET parent_id=?1 WHERE id=?2", params![parent_id, category_id])
        .map_err(|e| unique_or(e, DUPLICATE))?;
    Ok(())
}

/// Policy: subcategories move up to the parent of the deleted category, and the
/// links from cases and documents to it are removed. Cases and documents stay.
pub fn delete_category(conn: &Connection, category_id: i64) -> Result<()> {
    let parent: Option<Option<i64>> = conn
        .query_row("SELECT parent_id FROM category WHERE id=?1", [category_id], |r| r.get(0))
        .optional()?;
    let Some(parent) = parent else {
        return invalid("Kategori tidak ditemukan.");
    };
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE category SET parent_id=?1 WHERE parent_id=?2", params![parent, category_id])
        .map_err(|e| unique_or(e, "Subkategori memiliki nama yang sama dengan kategori lain di tingkat induk. Ubah nama salah satunya lebih dahulu."))?;
    tx.execute("DELETE FROM category WHERE id=?1", [category_id])?;
    tx.commit()?;
    Ok(())
}

/// Replaces the categories of one case. An empty list clears them.
pub fn set_case_categories(conn: &Connection, case_id: i64, category_ids: &[i64]) -> Result<()> {
    if !row_exists(conn, "research_case", case_id)? {
        return invalid("Kasus tidak ditemukan.");
    }
    replace_links(conn, "category_case", "case_id", case_id, category_ids)
}

/// Replaces the categories of one document. An empty list clears them.
pub fn set_document_categories(conn: &Connection, document_id: i64, category_ids: &[i64]) -> Result<()> {
    if !row_exists(conn, "document", document_id)? {
        return invalid("Dokumen tidak ditemukan.");
    }
    replace_links(conn, "category_document", "document_id", document_id, category_ids)
}

/// `table` and `column` are literals from this module, never user input.
fn replace_links(conn: &Connection, table: &str, column: &str, object_id: i64, category_ids: &[i64]) -> Result<()> {
    for id in category_ids {
        if !row_exists(conn, "category", *id)? {
            return invalid("Kategori tidak ditemukan.");
        }
    }
    let tx = conn.unchecked_transaction()?;
    // Only memberships that go away are deleted, so the history records real changes only.
    let keep = category_ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    tx.execute(&format!("DELETE FROM {table} WHERE {column}=?1 AND category_id NOT IN ({keep})"), [object_id])?;
    for id in category_ids {
        tx.execute(&format!("INSERT OR IGNORE INTO {table}(category_id,{column}) VALUES(?1,?2)"), [*id, object_id])?;
    }
    tx.commit()?;
    Ok(())
}

/// Cases in the category, and in its subcategories when `include_descendants`.
pub fn cases_in_category(conn: &Connection, category_id: i64, include_descendants: bool) -> Result<Vec<i64>> {
    objects_in_category(conn, "category_case", "case_id", category_id, include_descendants)
}

/// Documents in the category, and in its subcategories when `include_descendants`.
pub fn documents_in_category(conn: &Connection, category_id: i64, include_descendants: bool) -> Result<Vec<i64>> {
    objects_in_category(conn, "category_document", "document_id", category_id, include_descendants)
}

fn objects_in_category(conn: &Connection, table: &str, column: &str, category_id: i64, include_descendants: bool) -> Result<Vec<i64>> {
    if !row_exists(conn, "category", category_id)? {
        return invalid("Kategori tidak ditemukan.");
    }
    let ids = if include_descendants { subtree(conn, category_id)? } else { vec![category_id] };
    let mut out = Vec::new();
    for id in ids {
        out.extend(query_all(conn, &format!("SELECT {column} FROM {table} WHERE category_id=?1"), [id], |r| r.get::<_, i64>(0))?);
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}
