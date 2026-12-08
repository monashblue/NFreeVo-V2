use nfreevo_core::intervals::{merge_intervals, subtract_interval, Interval};
use nfreevo_core::naming::{in_vivo_name, IN_VIVO_MAX_NAME};
use nfreevo_core::textnorm::normalize_metadata;
use rusqlite::{Connection, OptionalExtension};

use crate::codebook::create_code;
use crate::error::{invalid, query_all, row_exists, Result};
use crate::history::{record_coding, record_coding_undo};

fn code_ranges(conn: &Connection, document_id: i64, code_id: i64) -> Result<Vec<Interval>> {
    query_all(
        conn,
        "SELECT start_index,end_index FROM coding WHERE document_id=?1 AND code_id=?2",
        [document_id, code_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
}

/// Replaces all ranges of one code in one document, atomically. `event` is the
/// history event `(kind, start, end)` written in the same transaction.
fn replace_ranges(
    conn: &Connection,
    document_id: i64,
    code_id: i64,
    ranges: &[Interval],
    event: (&str, i64, i64),
) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM coding WHERE document_id=?1 AND code_id=?2", [document_id, code_id])?;
    for &(start, end) in ranges {
        tx.execute(
            "INSERT INTO coding(document_id,code_id,start_index,end_index) VALUES(?1,?2,?3,?4)",
            [document_id, code_id, start, end],
        )?;
    }
    record_coding(&tx, event.0, document_id, code_id, event.1, event.2)?;
    tx.commit()?;
    Ok(())
}

/// Codes `[start, end)` (code points) and merges it with the code's existing ranges.
pub fn add_coding(conn: &Connection, document_id: i64, code_id: i64, start: i64, end: i64) -> Result<()> {
    let length: Option<i64> = conn
        .query_row("SELECT content_length FROM document WHERE id=?1", [document_id], |r| r.get(0))
        .optional()?;
    let Some(length) = length else {
        return invalid("Dokumen tidak ditemukan.");
    };
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    if start < 0 || end <= start || end > length {
        return invalid("Rentang seleksi tidak valid.");
    }
    let before = merge_intervals(code_ranges(conn, document_id, code_id)?);
    let mut ranges = before.clone();
    ranges.push((start, end));
    let after = merge_intervals(ranges);
    // Coding text that the code already covers changes nothing and leaves no history.
    if after == before {
        return Ok(());
    }
    replace_ranges(conn, document_id, code_id, &after, ("coding.add", start, end))
}

/// Removes `[start, end)` from the code's ranges, splitting ranges that straddle it.
pub fn uncode(conn: &Connection, document_id: i64, code_id: i64, start: i64, end: i64) -> Result<()> {
    let length: Option<i64> = conn
        .query_row("SELECT content_length FROM document WHERE id=?1", [document_id], |r| r.get(0))
        .optional()?;
    let Some(length) = length else {
        return invalid("Dokumen tidak ditemukan.");
    };
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    if start < 0 || end <= start || end > length {
        return invalid("Rentang uncode tidak valid.");
    }
    let before = merge_intervals(code_ranges(conn, document_id, code_id)?);
    let after = merge_intervals(subtract_interval(&before, start, end));
    if after == before {
        return Ok(());
    }
    replace_ranges(conn, document_id, code_id, &after, ("coding.remove", start, end))
}

/// Codes `[start, end)` with a top-level code named after the selected text.
///
/// Whitespace in the name collapses to single spaces and the name is cut at
/// `IN_VIVO_MAX_NAME` characters. A top-level code with the same name (any letter
/// case) is reused. Returns `(code_id, created)`.
pub fn code_in_vivo(conn: &Connection, document_id: i64, start: i64, end: i64, color: &str) -> Result<(i64, bool)> {
    let content: Option<String> =
        conn.query_row("SELECT content FROM document WHERE id=?1", [document_id], |r| r.get(0)).optional()?;
    let Some(content) = content else {
        return invalid("Rentang seleksi tidak valid.");
    };
    if start < 0 || end <= start || end > content.chars().count() as i64 {
        return invalid("Rentang seleksi tidak valid.");
    }
    let selected: String = content.chars().skip(start as usize).take((end - start) as usize).collect();
    let name = normalize_metadata(Some(&in_vivo_name(&selected, IN_VIVO_MAX_NAME)));
    if name.is_empty() {
        return invalid("Seleksi hanya berisi spasi.");
    }
    let existing: Option<i64> = conn
        .query_row("SELECT id FROM code WHERE parent_id IS NULL AND name=?1 COLLATE NOCASE", [&name], |r| r.get(0))
        .optional()?;
    let code_id = match existing {
        Some(id) => id,
        None => create_code(conn, &name, None, "", color)?,
    };
    add_coding(conn, document_id, code_id, start, end)?;
    Ok((code_id, existing.is_none()))
}

/// Codes whose ranges overlap `[start, end)` in the document: `(id, name, parent_id)`.
pub fn overlapping_codes(
    conn: &Connection,
    document_id: i64,
    start: i64,
    end: i64,
) -> Result<Vec<(i64, String, Option<i64>)>> {
    query_all(
        conn,
        "SELECT DISTINCT k.id,k.name,k.parent_id FROM coding c JOIN code k ON k.id=c.code_id
         WHERE c.document_id=?1 AND c.start_index<?2 AND c.end_index>?3
         ORDER BY k.name COLLATE NOCASE,k.id",
        [document_id, end, start],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
}

type Snapshot = (i64, String, Vec<(i64, i64, i64)>);

/// In-session undo for coding. Each capture snapshots one document's coding.
#[derive(Default)]
pub struct CodingUndoManager {
    history: Vec<Snapshot>,
}

impl CodingUndoManager {
    /// Snapshots can mention codes that no longer exist after a code is deleted.
    pub fn clear(&mut self) {
        self.history.clear();
    }

    pub fn capture(&mut self, conn: &Connection, document_id: i64, label: &str) -> Result<()> {
        let rows = query_all(
            conn,
            "SELECT code_id,start_index,end_index FROM coding WHERE document_id=?1 ORDER BY code_id,start_index",
            [document_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        self.history.push((document_id, label.to_string(), rows));
        Ok(())
    }

    /// Restores the latest snapshot. Returns its `(document_id, label)`, or `None` when empty.
    pub fn undo(&mut self, conn: &Connection) -> Result<Option<(i64, String)>> {
        let Some((document_id, label, rows)) = self.history.last().cloned() else {
            return Ok(None);
        };
        let tx = conn.unchecked_transaction()?;
        tx.execute("DELETE FROM coding WHERE document_id=?1", [document_id])?;
        for (code_id, start, end) in rows {
            tx.execute(
                "INSERT INTO coding(document_id,code_id,start_index,end_index) VALUES(?1,?2,?3,?4)",
                [document_id, code_id, start, end],
            )?;
        }
        record_coding_undo(&tx, document_id, &label)?;
        tx.commit()?;
        self.history.pop();
        Ok(Some((document_id, label)))
    }
}
