//! Code x document matrix and compound coding queries.

use std::collections::BTreeMap;

use nfreevo_core::intervals::Interval;
use nfreevo_core::querylogic::{both, near, without};
use rusqlite::Connection;

use crate::codebook::{branch_ids, code_path, list_codes};
use crate::documents::get_content;
use crate::error::{invalid, query_all, row_exists, Result};

/// Hits kept per query. `QueryResult::total` still counts all of them.
const MAX_HITS: usize = 500;
const MAX_DISTANCE: i64 = 100_000;

pub struct MatrixRow {
    pub code_id: i64,
    pub path: String,
    pub counts: Vec<i64>,
    pub total: i64,
}

pub struct Matrix {
    pub documents: Vec<(i64, String)>,
    pub rows: Vec<MatrixRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryHit {
    pub document_id: i64,
    pub document_name: String,
    pub start_index: i64,
    pub end_index: i64,
    pub quote: String,
}

pub struct QueryResult {
    pub hits: Vec<QueryHit>,
    pub total: usize,
}

fn id_list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

/// Coding references per code and document. With `include_children`, a code also counts its sub-codes.
pub fn code_document_matrix(conn: &Connection, include_children: bool) -> Result<Matrix> {
    let documents: Vec<(i64, String)> =
        query_all(conn, "SELECT id,name FROM document ORDER BY name COLLATE NOCASE,id", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let column: BTreeMap<i64, usize> = documents.iter().enumerate().map(|(i, d)| (d.0, i)).collect();
    let mut rows = Vec::new();
    for code in list_codes(conn)? {
        let ids = if include_children { branch_ids(conn, code.id)? } else { vec![code.id] };
        let found: Vec<(i64, i64)> = query_all(
            conn,
            &format!("SELECT document_id,COUNT(*) FROM coding WHERE code_id IN ({}) GROUP BY document_id", id_list(&ids)),
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let mut counts = vec![0; documents.len()];
        for (document_id, n) in found {
            if let Some(&i) = column.get(&document_id) {
                counts[i] = n;
            }
        }
        let total: i64 = counts.iter().sum();
        rows.push(MatrixRow { code_id: code.id, path: code_path(conn, code.id)?, counts, total });
    }
    Ok(Matrix { documents, rows })
}

/// Ranges of a code and all its sub-codes, per document.
fn branch_intervals(conn: &Connection, code_id: i64) -> Result<BTreeMap<i64, Vec<Interval>>> {
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    let rows: Vec<(i64, i64, i64)> = query_all(
        conn,
        &format!("SELECT document_id,start_index,end_index FROM coding WHERE code_id IN ({})", id_list(&branch_ids(conn, code_id)?)),
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut by_document: BTreeMap<i64, Vec<Interval>> = BTreeMap::new();
    for (document_id, start, end) in rows {
        by_document.entry(document_id).or_default().push((start, end));
    }
    Ok(by_document)
}

/// `op` is `both`, `near` (uses `distance` characters) or `without`. Both codes include their sub-codes.
pub fn run_query(conn: &Connection, op: &str, code_a: i64, code_b: i64, distance: i64) -> Result<QueryResult> {
    if !matches!(op, "both" | "near" | "without") {
        return invalid("Jenis query tidak dikenal.");
    }
    if !(0..=MAX_DISTANCE).contains(&distance) {
        return invalid("Jarak harus antara 0 dan 100000 karakter.");
    }
    let a = branch_intervals(conn, code_a)?;
    let b = branch_intervals(conn, code_b)?;
    let no_ranges = Vec::new();
    let mut result = QueryResult { hits: Vec::new(), total: 0 };
    for (document_id, a_ranges) in &a {
        let b_ranges = b.get(document_id).unwrap_or(&no_ranges);
        let found = match op {
            "both" => both(a_ranges, b_ranges),
            "near" => near(a_ranges, b_ranges, distance),
            _ => without(a_ranges, b_ranges),
        };
        result.total += found.len();
        if found.is_empty() || result.hits.len() >= MAX_HITS {
            continue;
        }
        let name: String = conn.query_row("SELECT name FROM document WHERE id=?1", [document_id], |r| r.get(0))?;
        let content = get_content(conn, *document_id)?;
        for (start, end) in found {
            if result.hits.len() >= MAX_HITS {
                break;
            }
            let quote = content.chars().skip(start as usize).take((end - start) as usize).collect();
            result.hits.push(QueryHit { document_id: *document_id, document_name: name.clone(), start_index: start, end_index: end, quote });
        }
    }
    Ok(result)
}
