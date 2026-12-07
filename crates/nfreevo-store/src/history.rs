//! Research history: reads the append-only `history_event` table and writes the
//! coding events that triggers cannot express.
//!
//! Entity events (codes, memos, annotations, cases, documents) come from SQL
//! triggers in `003_history.sql`, so each one commits or rolls back together
//! with the change it records. Coding events are written here, inside the same
//! transaction as the coding rewrite. Offsets are code points, as in the database.

use rusqlite::{params, Connection};

use crate::error::{query_all, Result};

pub const DEFAULT_LIMIT: i64 = 100;
pub const MAX_LIMIT: i64 = 500;

#[derive(Debug, Clone, Default)]
pub struct HistoryFilter {
    pub object_type: Option<String>,
    pub kind: Option<String>,
    pub document_id: Option<i64>,
    pub code_id: Option<i64>,
    /// Matched against the object label and the summary, ASCII case-insensitive.
    pub text: Option<String>,
    /// Only events older than this id; used to page backwards.
    pub before_id: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEvent {
    pub id: i64,
    pub occurred_at: String,
    pub kind: String,
    pub object_type: String,
    pub object_id: Option<i64>,
    pub object_label: String,
    pub document_id: Option<i64>,
    pub code_id: Option<i64>,
    pub start_index: Option<i64>,
    pub end_index: Option<i64>,
    pub summary: String,
    pub document_exists: bool,
    pub code_exists: bool,
}

/// Newest first. Blank filter fields are ignored.
pub fn list_events(conn: &Connection, filter: &HistoryFilter) -> Result<Vec<HistoryEvent>> {
    let present = |v: &Option<String>| v.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let limit = filter.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    query_all(
        conn,
        "SELECT h.id,h.occurred_at,h.kind,h.object_type,h.object_id,h.object_label,h.document_id,h.code_id,
                h.start_index,h.end_index,h.summary,
                EXISTS(SELECT 1 FROM document d WHERE d.id=h.document_id),
                EXISTS(SELECT 1 FROM code k WHERE k.id=h.code_id)
         FROM history_event h
         WHERE (?1 IS NULL OR h.object_type=?1)
           AND (?2 IS NULL OR h.kind=?2)
           AND (?3 IS NULL OR h.document_id=?3)
           AND (?4 IS NULL OR h.code_id=?4)
           AND (?5 IS NULL OR instr(lower(h.object_label || ' ' || h.summary), lower(?5)) > 0)
           AND (?6 IS NULL OR h.id < ?6)
         ORDER BY h.id DESC
         LIMIT ?7",
        params![
            present(&filter.object_type),
            present(&filter.kind),
            filter.document_id,
            filter.code_id,
            present(&filter.text),
            filter.before_id,
            limit
        ],
        |r| {
            Ok(HistoryEvent {
                id: r.get(0)?,
                occurred_at: r.get(1)?,
                kind: r.get(2)?,
                object_type: r.get(3)?,
                object_id: r.get(4)?,
                object_label: r.get(5)?,
                document_id: r.get(6)?,
                code_id: r.get(7)?,
                start_index: r.get(8)?,
                end_index: r.get(9)?,
                summary: r.get(10)?,
                document_exists: r.get(11)?,
                code_exists: r.get(12)?,
            })
        },
    )
}

/// Records a coding or uncoding of `[start, end)`. Call it inside the transaction
/// that changes the coding rows, so a rollback also removes the event.
pub fn record_coding(conn: &Connection, kind: &str, document_id: i64, code_id: i64, start: i64, end: i64) -> Result<()> {
    let verb = match kind {
        "coding.add" => "diberikan",
        "coding.remove" => "dilepas",
        _ => return crate::error::invalid("Jenis event coding tidak dikenal."),
    };
    conn.execute(
        "INSERT INTO history_event(kind,object_type,object_id,object_label,document_id,code_id,start_index,end_index,summary)
         SELECT ?1,'coding',NULL,k.name,d.id,k.id,?3,?4,
                'Kode \"' || k.name || '\" ' || ?2 || ' pada dokumen \"' || d.name || '\" (' || (?4 - ?3) || ' karakter).'
         FROM code k, document d WHERE k.id=?5 AND d.id=?6",
        params![kind, verb, start, end, code_id, document_id],
    )?;
    Ok(())
}

/// Records that an in-session undo restored a document's coding.
pub fn record_coding_undo(conn: &Connection, document_id: i64, label: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO history_event(kind,object_type,object_id,object_label,document_id,summary)
         SELECT 'coding.undo','coding',NULL,d.name,d.id,
                'Aksi \"' || ?2 || '\" pada dokumen \"' || d.name || '\" diurungkan.'
         FROM document d WHERE d.id=?1",
        params![document_id, label],
    )?;
    Ok(())
}
