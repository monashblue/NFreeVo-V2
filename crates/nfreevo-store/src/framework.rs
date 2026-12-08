//! Framework Matrix (M4): cases as rows, codes as columns, coded excerpts in the cells.
//!
//! A document belongs to at most one case (`case_document` keys on `document_id`), so joining
//! codings to cases cannot repeat an excerpt. A coding is stored once per code, so it lands
//! at most once in a column; it can land in two columns only when a parent and one of its
//! sub-codes are both columns and `include_children` is on.

use std::collections::{HashMap, HashSet};

use nfreevo_core::textnorm::normalize_text;
use rusqlite::Connection;

use crate::cases::{case_documents, list_cases};
use crate::classification::cases_in_category;
use crate::codebook::{branch_ids, code_path};
use crate::error::{invalid, query_all, row_exists, Error, Result};

/// Label of the row that collects documents with no case.
pub const UNASSIGNED: &str = "(Tanpa kasus)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Total,
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub code_ids: Vec<i64>,
    pub include_children: bool,
    pub case_ids: Option<Vec<i64>>,
    pub category_id: Option<i64>,
    /// Ignored while a case or category filter is active: those filters name cases only.
    pub include_unassigned: bool,
    pub sort: Sort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    /// The case has no document, so nothing could have been coded yet.
    NoDocuments,
    /// The case has documents but none of them carries the code.
    Empty,
    Filled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    pub coding_id: i64,
    pub code_id: i64,
    pub document_id: i64,
    pub document_name: String,
    /// Code-point offsets, `[start, end)`.
    pub start_index: i64,
    pub end_index: i64,
    pub quote: String,
}

#[derive(Debug, Clone)]
pub struct FrameworkCell {
    pub state: CellState,
    /// Researcher's own summary of the cell. It never replaces the excerpts.
    pub summary: Option<String>,
    pub excerpts: Vec<Excerpt>,
}

#[derive(Debug, Clone)]
pub struct FrameworkRow {
    /// `None` for the row of documents without a case.
    pub case_id: Option<i64>,
    pub name: String,
    pub documents: usize,
    pub cells: Vec<FrameworkCell>,
    /// Distinct codings in the row. Not the sum of the cells when a coding sits in two columns.
    pub total: usize,
}

#[derive(Debug, Clone)]
pub struct Framework {
    pub columns: Vec<(i64, String)>,
    pub rows: Vec<FrameworkRow>,
}

/// Lightweight cell sent to the UI grid so large matrices avoid transferring all quotes upfront.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverviewCell {
    pub state: CellState,
    pub count: usize,
    pub has_summary: bool,
}

#[derive(Debug, Clone)]
pub struct OverviewRow {
    /// `None` for the row of documents without a case.
    pub case_id: Option<i64>,
    pub name: String,
    pub documents: usize,
    pub cells: Vec<OverviewCell>,
    /// Distinct codings in the row. Not the sum of the cells when a coding sits in two columns.
    pub total: usize,
}

#[derive(Debug, Clone)]
pub struct FrameworkOverview {
    pub columns: Vec<(i64, String)>,
    pub rows: Vec<OverviewRow>,
}

/// Full detail of a single cell, fetched lazily when the user clicks the cell.
#[derive(Debug, Clone)]
pub struct CellDetail {
    pub state: CellState,
    pub summary: Option<String>,
    pub excerpts: Vec<Excerpt>,
}

impl FrameworkCell {
    /// Text for CSV and XLSX: each excerpt followed by where it comes from.
    pub fn export_text(&self) -> String {
        let summary = self.summary.as_ref().map(|s| format!("[Ringkasan] {s}"));
        let rest = match self.state {
            CellState::NoDocuments => Some("[tanpa dokumen]".to_string()),
            CellState::Empty => None,
            CellState::Filled => Some(
                self.excerpts
                    .iter()
                    .map(|e| format!("{} [{}, karakter {}-{}]", e.quote, e.document_name, e.start_index, e.end_index))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        };
        [summary, rest].into_iter().flatten().collect::<Vec<_>>().join("\n")
    }
}

struct GridMeta {
    columns: Vec<(i64, String)>,
    columns_of: HashMap<i64, Vec<usize>>,
    column_of: HashMap<i64, usize>,
    document_case: HashMap<i64, i64>,
    case_rows: Vec<(Option<i64>, String, usize)>,
    unassigned_docs: Option<usize>,
    index_of: HashMap<i64, usize>,
}

fn check_range(coding_id: i64, start: i64, end: i64, char_len: i64) -> Result<()> {
    if start < 0 || end <= start || char_len != end - start {
        return Err(Error::Invalid(format!("Rentang coding tidak valid: {coding_id}")));
    }
    Ok(())
}

fn prepare_grid(conn: &Connection, spec: &Spec) -> Result<GridMeta> {
    if spec.code_ids.is_empty() {
        return invalid("Pilih minimal satu kode untuk kolom matriks.");
    }
    let mut columns: Vec<(i64, String)> = Vec::new();
    let mut columns_of: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut seen = HashSet::new();
    for &id in &spec.code_ids {
        if !seen.insert(id) {
            continue;
        }
        if !row_exists(conn, "code", id)? {
            return invalid("Kode tidak ditemukan.");
        }
        let column = columns.len();
        columns.push((id, code_path(conn, id)?));
        let branch = if spec.include_children { branch_ids(conn, id)? } else { vec![id] };
        for code in branch {
            columns_of.entry(code).or_default().push(column);
        }
    }

    let mut cases = list_cases(conn)?;
    if let Some(category_id) = spec.category_id {
        let allowed: HashSet<i64> = cases_in_category(conn, category_id, true)?.into_iter().collect();
        cases.retain(|c| allowed.contains(&c.id));
    }
    if let Some(ids) = &spec.case_ids {
        for &id in ids {
            if !row_exists(conn, "research_case", id)? {
                return invalid("Kasus tidak ditemukan.");
            }
        }
        let allowed: HashSet<i64> = ids.iter().copied().collect();
        cases.retain(|c| allowed.contains(&c.id));
    }
    let filtered = spec.category_id.is_some() || spec.case_ids.is_some();

    let pairs = case_documents(conn)?;
    let document_case: HashMap<i64, i64> = pairs.iter().map(|&(c, d)| (d, c)).collect();
    let mut documents_of: HashMap<i64, usize> = HashMap::new();
    for &(case_id, _) in &pairs {
        *documents_of.entry(case_id).or_default() += 1;
    }
    let all_documents: i64 = conn.query_row("SELECT COUNT(*) FROM document", [], |r| r.get(0))?;
    let unassigned_documents = (all_documents as usize).saturating_sub(pairs.len());

    let case_rows: Vec<(Option<i64>, String, usize)> = cases
        .iter()
        .map(|c| (Some(c.id), c.name.clone(), documents_of.get(&c.id).copied().unwrap_or(0)))
        .collect();
    let index_of: HashMap<i64, usize> = case_rows
        .iter()
        .enumerate()
        .filter_map(|(i, (cid, _, _))| cid.map(|c| (c, i)))
        .collect();
    let column_of: HashMap<i64, usize> = columns.iter().enumerate().map(|(i, c)| (c.0, i)).collect();
    let unassigned_docs = (spec.include_unassigned && !filtered).then_some(unassigned_documents);

    Ok(GridMeta { columns, columns_of, column_of, document_case, case_rows, unassigned_docs, index_of })
}

fn blank_state(documents: usize) -> CellState {
    if documents == 0 { CellState::NoDocuments } else { CellState::Empty }
}

trait GridCell: Clone {
    fn blank(state: CellState) -> Self;
    fn add_coding(&mut self, excerpt: Option<&Excerpt>);
    fn set_summary(&mut self, body: Option<String>);
}

impl GridCell for FrameworkCell {
    fn blank(state: CellState) -> Self {
        Self { state, summary: None, excerpts: Vec::new() }
    }
    fn add_coding(&mut self, excerpt: Option<&Excerpt>) {
        self.state = CellState::Filled;
        if let Some(e) = excerpt {
            self.excerpts.push(e.clone());
        }
    }
    fn set_summary(&mut self, body: Option<String>) {
        self.summary = body;
    }
}

impl GridCell for OverviewCell {
    fn blank(state: CellState) -> Self {
        Self { state, count: 0, has_summary: false }
    }
    fn add_coding(&mut self, _excerpt: Option<&Excerpt>) {
        self.state = CellState::Filled;
        self.count += 1;
    }
    fn set_summary(&mut self, _body: Option<String>) {
        self.has_summary = true;
    }
}

struct GridRow<C> {
    case_id: Option<i64>,
    name: String,
    documents: usize,
    cells: Vec<C>,
    total: usize,
}

fn build_grid<C: GridCell>(conn: &Connection, spec: &Spec, full: bool) -> Result<(Vec<(i64, String)>, Vec<GridRow<C>>)> {
    let meta = prepare_grid(conn, spec)?;
    let ncols = meta.columns.len();
    let make_row = |case_id, name: String, documents| GridRow {
        case_id,
        name,
        documents,
        cells: vec![C::blank(blank_state(documents)); ncols],
        total: 0,
    };
    let mut rows: Vec<GridRow<C>> = meta.case_rows.into_iter().map(|(id, name, docs)| make_row(id, name, docs)).collect();
    let mut unassigned = meta.unassigned_docs.map(|docs| make_row(None, UNASSIGNED.to_string(), docs));

    let code_list = meta.columns_of.keys().map(i64::to_string).collect::<Vec<_>>().join(",");
    let sql = if full {
        format!(
            "SELECT c.id,c.code_id,c.document_id,c.start_index,c.end_index,d.name,
                    substr(d.content,c.start_index+1,c.end_index-c.start_index)
             FROM coding c JOIN document d ON d.id=c.document_id
             WHERE c.code_id IN ({code_list})
             ORDER BY d.name COLLATE NOCASE,c.document_id,c.start_index,c.end_index,c.id"
        )
    } else {
        format!(
            "SELECT c.id,c.code_id,c.document_id,c.start_index,c.end_index,
                    length(substr(d.content,c.start_index+1,c.end_index-c.start_index))
             FROM coding c JOIN document d ON d.id=c.document_id
             WHERE c.code_id IN ({code_list})"
        )
    };
    let found = query_all(conn, &sql, [], |r| {
        let coding_id: i64 = r.get(0)?;
        let code_id: i64 = r.get(1)?;
        let document_id: i64 = r.get(2)?;
        let start_index: i64 = r.get(3)?;
        let end_index: i64 = r.get(4)?;
        if full {
            let document_name: String = r.get(5)?;
            let quote: String = r.get(6)?;
            let char_len = quote.chars().count() as i64;
            Ok((
                char_len,
                Some(Excerpt { coding_id, code_id, document_id, document_name, start_index, end_index, quote }),
                coding_id,
                code_id,
                document_id,
                start_index,
                end_index,
            ))
        } else {
            let char_len: i64 = r.get(5)?;
            Ok((char_len, None, coding_id, code_id, document_id, start_index, end_index))
        }
    })?;
    for (char_len, excerpt, coding_id, code_id, document_id, start, end) in found {
        check_range(coding_id, start, end, char_len)?;
        let row = match meta.document_case.get(&document_id) {
            Some(case_id) => match meta.index_of.get(case_id) {
                Some(&i) => &mut rows[i],
                None => continue,
            },
            None => match unassigned.as_mut() {
                Some(row) => row,
                None => continue,
            },
        };
        row.total += 1;
        for &column in &meta.columns_of[&code_id] {
            row.cells[column].add_coding(excerpt.as_ref());
        }
    }

    let sum_sql = if full {
        "SELECT case_id,code_id,body FROM framework_summary"
    } else {
        "SELECT case_id,code_id,NULL FROM framework_summary"
    };
    let summaries = query_all(conn, sum_sql, [], |r| {
        Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<String>>(2)?))
    })?;
    for (case_id, code_id, body) in summaries {
        if let (Some(&row), Some(&column)) = (meta.index_of.get(&case_id), meta.column_of.get(&code_id)) {
            rows[row].cells[column].set_summary(body);
        }
    }

    if spec.sort == Sort::Total {
        rows.sort_by(|a, b| b.total.cmp(&a.total));
    }
    rows.extend(unassigned);
    Ok((meta.columns, rows))
}

/// Full matrix with every quote and summary text, used for CSV and XLSX exports.
pub fn framework_matrix(conn: &Connection, spec: &Spec) -> Result<Framework> {
    let (columns, rows) = build_grid::<FrameworkCell>(conn, spec, true)?;
    let rows = rows
        .into_iter()
        .map(|r| FrameworkRow { case_id: r.case_id, name: r.name, documents: r.documents, cells: r.cells, total: r.total })
        .collect();
    Ok(Framework { columns, rows })
}

/// Grid overview carrying only cell state, excerpt count, and summary flag per cell.
pub fn framework_overview(conn: &Connection, spec: &Spec) -> Result<FrameworkOverview> {
    let (columns, rows) = build_grid::<OverviewCell>(conn, spec, false)?;
    let rows = rows
        .into_iter()
        .map(|r| OverviewRow { case_id: r.case_id, name: r.name, documents: r.documents, cells: r.cells, total: r.total })
        .collect();
    Ok(FrameworkOverview { columns, rows })
}

/// Full excerpts and summary for a single cell (`case_id: None` targets the unassigned row).
pub fn framework_cell(conn: &Connection, case_id: Option<i64>, code_id: i64, include_children: bool) -> Result<CellDetail> {
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    let (documents, summary): (i64, Option<String>) = match case_id {
        Some(cid) => {
            if !row_exists(conn, "research_case", cid)? {
                return invalid("Kasus tidak ditemukan.");
            }
            let docs = conn.query_row("SELECT COUNT(*) FROM case_document WHERE case_id=?1", [cid], |r| r.get(0))?;
            let sum = query_all(
                conn,
                "SELECT body FROM framework_summary WHERE case_id=?1 AND code_id=?2",
                [cid, code_id],
                |r| r.get(0),
            )?
            .into_iter()
            .next();
            (docs, sum)
        }
        None => {
            let docs = conn.query_row(
                "SELECT COUNT(*) FROM document d WHERE NOT EXISTS (SELECT 1 FROM case_document cd WHERE cd.document_id=d.id)",
                [],
                |r| r.get(0),
            )?;
            (docs, None)
        }
    };

    let branch = if include_children { branch_ids(conn, code_id)? } else { vec![code_id] };
    let code_list = branch.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let map_row = |r: &rusqlite::Row| -> rusqlite::Result<Excerpt> {
        Ok(Excerpt {
            coding_id: r.get(0)?,
            code_id: r.get(1)?,
            document_id: r.get(2)?,
            document_name: r.get(3)?,
            start_index: r.get(4)?,
            end_index: r.get(5)?,
            quote: r.get(6)?,
        })
    };
    let excerpts = match case_id {
        Some(cid) => query_all(
            conn,
            &format!(
                "SELECT c.id,c.code_id,c.document_id,d.name,c.start_index,c.end_index,
                        substr(d.content,c.start_index+1,c.end_index-c.start_index)
                 FROM coding c
                 JOIN document d ON d.id=c.document_id
                 JOIN case_document cd ON cd.document_id=d.id
                 WHERE cd.case_id=?1 AND c.code_id IN ({code_list})
                 ORDER BY d.name COLLATE NOCASE,c.document_id,c.start_index,c.end_index,c.id"
            ),
            [cid],
            map_row,
        )?,
        None => query_all(
            conn,
            &format!(
                "SELECT c.id,c.code_id,c.document_id,d.name,c.start_index,c.end_index,
                        substr(d.content,c.start_index+1,c.end_index-c.start_index)
                 FROM coding c
                 JOIN document d ON d.id=c.document_id
                 WHERE NOT EXISTS (SELECT 1 FROM case_document cd WHERE cd.document_id=d.id)
                   AND c.code_id IN ({code_list})
                 ORDER BY d.name COLLATE NOCASE,c.document_id,c.start_index,c.end_index,c.id"
            ),
            [],
            map_row,
        )?,
    };
    for e in &excerpts {
        check_range(e.coding_id, e.start_index, e.end_index, e.quote.chars().count() as i64)?;
    }
    let state = if documents == 0 {
        CellState::NoDocuments
    } else if excerpts.is_empty() {
        CellState::Empty
    } else {
        CellState::Filled
    };
    Ok(CellDetail { state, summary, excerpts })
}

/// The filters in plain words, for the lines under an exported matrix.
pub fn filter_lines(conn: &Connection, spec: &Spec, fw: &Framework) -> Result<Vec<String>> {
    let mut lines = vec![format!(
        "Kolom: {} kode, sub-kode {}.",
        fw.columns.len(),
        if spec.include_children { "ikut dihitung" } else { "tidak dihitung" }
    )];
    if let Some(id) = spec.category_id {
        let name: String = conn.query_row("SELECT name FROM category WHERE id=?1", [id], |r| r.get(0))?;
        lines.push(format!("Kategori kasus: {name} (termasuk subkategori)."));
    }
    if let Some(ids) = &spec.case_ids {
        lines.push(format!("Kasus dipilih: {}.", ids.len()));
    }
    if fw.rows.iter().any(|r| r.case_id.is_none()) {
        lines.push(format!("Baris {UNASSIGNED} memuat dokumen yang belum masuk kasus."));
    }
    lines.push(format!("Urutan baris: {}.", if spec.sort == Sort::Total { "jumlah kutipan terbanyak" } else { "nama kasus" }));
    lines.push("[tanpa dokumen]: kasus belum punya dokumen. Sel kosong: ada dokumen, tidak ada kutipan.".to_string());
    Ok(lines)
}

const MAX_SUMMARY_CHARS: usize = 5000;

/// Writes the summary of one cell. A blank text removes it. The excerpts are not touched.
pub fn set_summary(conn: &Connection, case_id: i64, code_id: i64, body: &str) -> Result<()> {
    if !row_exists(conn, "research_case", case_id)? {
        return invalid("Kasus tidak ditemukan.");
    }
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    let body = normalize_text(body).trim().to_string();
    if body.chars().count() > MAX_SUMMARY_CHARS {
        return invalid("Ringkasan terlalu panjang. Batasnya 5000 karakter.");
    }
    if body.is_empty() {
        conn.execute("DELETE FROM framework_summary WHERE case_id=?1 AND code_id=?2", [case_id, code_id])?;
        return Ok(());
    }
    conn.execute(
        "INSERT INTO framework_summary(case_id,code_id,body) VALUES(?1,?2,?3)
         ON CONFLICT(case_id,code_id) DO UPDATE SET body=excluded.body,updated_at=datetime('now')",
        rusqlite::params![case_id, code_id, body],
    )?;
    Ok(())
}
