//! JSON-shaped calls for a UI. Offsets coming in and going out are UTF-16 (what
//! JavaScript reports); the database keeps code points, so every call converts.

use std::collections::HashMap;
use std::path::Path;

use nfreevo_core::offsets::OffsetMap;
use nfreevo_core::textnorm::normalize_text;
use nfreevo_core::wordtree::{tokens, word_tree, Node};
use nfreevo_core::txtdecode::{decode_txt, Fallback};
use rusqlite::Connection;
use serde_json::{json, Value};

use crate::analysis::{coding_frequency, custom_stopwords, document_word_frequency, get_references, search_documents};
use crate::annotations::{create_annotation, delete_annotation, list_annotations};
use crate::classification::{category_cases, category_documents, delete_category, list_categories};
use crate::cases::{case_documents, case_values, delete_attribute, delete_case, list_attributes, list_cases};
use crate::codebook::{code_delete_impact, code_path, create_code, delete_code, list_codes, rename_code, DEFAULT_COLOR};
use crate::coding::{add_coding, code_in_vivo, overlapping_codes, uncode, CodingUndoManager};
use crate::documents::{add_document, get_content, list_documents, NewDocument};
use crate::error::{invalid, query_all, row_exists, Error, Result};
use crate::db::{backup_database, list_backups, prune_backups};
use crate::export::{codebook_csv, codebook_xlsx, references_csv, references_docx, references_xlsx};
use crate::import::{docx_text, pdf_text};
use crate::folders::{delete_folder, folder_delete_impact, list_folders};
use crate::history::{list_events, HistoryFilter, DEFAULT_LIMIT};
use crate::memos::{create_memo, delete_memo, list_memos, update_memo, MemoFields};
use crate::project::{get_project_properties, warn_if_cloud_synced};
use crate::query::{code_document_matrix, run_query};

const SEARCH_LIMIT: usize = 200;
const WORD_LIMIT: usize = 30;
/// Characters of text shown on each side of a quote in the context panel.
const CONTEXT_CHARS: usize = 200;
/// A quote longer than this is shortened in the context panel; the document keeps all of it.
const QUOTE_MAX_CHARS: usize = 2000;
/// Newest automatic backups kept next to the project file.
const BACKUPS_KEPT: usize = 20;

fn to_cp(map: &OffsetMap, u16_offset: i64) -> Result<i64> {
    let n = usize::try_from(u16_offset).or_else(|_| invalid("Offset negatif."))?;
    let cp = map.from_utf16(n).map_err(|e| Error::Invalid(e.to_string()))?;
    Ok(cp as i64)
}

fn to_u16(map: &OffsetMap, cp: i64) -> Result<i64> {
    let n = usize::try_from(cp).or_else(|_| invalid("Offset negatif."))?;
    Ok(map.to_utf16(n).map_err(|e| Error::Invalid(e.to_string()))? as i64)
}

fn selection_cp(conn: &Connection, document_id: i64, start: i64, end: i64) -> Result<(i64, i64)> {
    let map = OffsetMap::new(&get_content(conn, document_id)?);
    Ok((to_cp(&map, start)?, to_cp(&map, end)?))
}

/// Everything the sidebar and code panel need in one call.
pub fn snapshot(conn: &Connection) -> Result<Value> {
    let p = get_project_properties(conn)?;
    let path = conn.path().map(Path::new);
    let cloud = path.is_some_and(warn_if_cloud_synced);
    let backups = path.map_or(0, |p| list_backups(p).len());
    let counts: HashMap<i64, (i64, i64)> = coding_frequency(conn, None)?
        .into_iter()
        .map(|c| (c.code_id, (c.references, c.documents)))
        .collect();
    let folders = list_folders(conn)?;
    let mut docs = list_documents(conn, None)?;
    for f in &folders {
        docs.extend(list_documents(conn, Some(f.id))?);
    }
    Ok(json!({
        "stopwords": custom_stopwords(conn)?,
        "cases": cases_json(conn)?,
        "categories": categories_json(conn)?,
        "attributes": list_attributes(conn)?.iter().map(|a| json!({"id": a.id, "name": a.name})).collect::<Vec<_>>(),
        "memos": list_memos(conn)?.iter().map(|m| json!({"id": m.id, "title": m.title, "body": m.body, "documentId": m.document_id, "codeId": m.code_id, "updatedAt": m.updated_at})).collect::<Vec<_>>(),
        "project": {
            "title": p.title, "researcher": p.researcher, "description": p.description,
            "createdAt": p.created_at, "updatedAt": p.updated_at,
            "cloud": cloud, "backups": backups, "backupsKept": BACKUPS_KEPT,
        },
        "folders": folders.iter().map(|f| json!({"id": f.id, "parentId": f.parent_id, "name": f.name})).collect::<Vec<_>>(),
        "documents": docs.iter().map(|d| json!({"id": d.id, "folderId": d.folder_id, "name": d.name, "format": d.source_format})).collect::<Vec<_>>(),
        "codes": list_codes(conn)?.iter().map(|c| {
            let (refs, docs) = counts.get(&c.id).copied().unwrap_or((0, 0));
            json!({"id": c.id, "parentId": c.parent_id, "name": c.name, "color": c.color, "description": c.description, "references": refs, "documents": docs})
        }).collect::<Vec<_>>(),
    }))
}

fn cases_json(conn: &Connection) -> Result<Vec<Value>> {
    let links = case_documents(conn)?;
    let values = case_values(conn)?;
    Ok(list_cases(conn)?
        .iter()
        .map(|c| {
            let documents: Vec<i64> = links.iter().filter(|l| l.0 == c.id).map(|l| l.1).collect();
            let mine: Vec<Value> = values
                .iter()
                .filter(|v| v.0 == c.id)
                .map(|v| json!({"attributeId": v.1, "value": v.2}))
                .collect();
            json!({"id": c.id, "name": c.name, "description": c.description, "documentIds": documents, "values": mine})
        })
        .collect())
}

fn categories_json(conn: &Connection) -> Result<Vec<Value>> {
    let cases = category_cases(conn)?;
    let docs = category_documents(conn)?;
    Ok(list_categories(conn)?
        .iter()
        .map(|c| {
            let case_ids: Vec<i64> = cases.iter().filter(|l| l.0 == c.id).map(|l| l.1).collect();
            let document_ids: Vec<i64> = docs.iter().filter(|l| l.0 == c.id).map(|l| l.1).collect();
            json!({"id": c.id, "name": c.name, "description": c.description, "parentId": c.parent_id,
                   "caseIds": case_ids, "documentIds": document_ids})
        })
        .collect())
}

/// Deletes the category after a backup. Subcategories move up one level. Returns `{backup}`.
pub fn category_remove(conn: &Connection, category_id: i64) -> Result<Value> {
    if !row_exists(conn, "category", category_id)? {
        return invalid("Kategori tidak ditemukan.");
    }
    let backup = backup_now(conn)?;
    delete_category(conn, category_id)?;
    Ok(json!({ "backup": backup }))
}

pub fn document_view(conn: &Connection, document_id: i64) -> Result<Value> {
    let content = get_content(conn, document_id)?;
    let map = OffsetMap::new(&content);
    // One joined query supplies all stripe metadata; the frontend must not issue
    // one request per coding or infer code identity from presentation order.
    let rows: Vec<(i64, i64, i64, i64, String, String, Option<i64>)> = query_all(
        conn,
        "SELECT coding.id,coding.code_id,coding.start_index,coding.end_index,code.name,code.color,code.parent_id \
         FROM coding JOIN code ON code.id=coding.code_id \
         WHERE coding.document_id=?1 ORDER BY coding.start_index,coding.end_index,coding.id",
        [document_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
    )?;
    let mut codings = Vec::with_capacity(rows.len());
    for (id, code_id, s, e, code_name, color, parent_id) in rows {
        codings.push(json!({
            "id": id, "codeId": code_id, "start": to_u16(&map, s)?, "end": to_u16(&map, e)?,
            "codeName": code_name, "color": color, "parentId": parent_id
        }));
    }
    let mut annotations = Vec::new();
    for a in list_annotations(conn, document_id)? {
        annotations.push(json!({"id": a.id, "start": to_u16(&map, a.start_index)?, "end": to_u16(&map, a.end_index)?, "body": a.body}));
    }
    Ok(json!({ "documentId": document_id, "content": content, "codings": codings, "annotations": annotations }))
}

fn add_imported(conn: &Connection, file_name: &str, format: &str, text: &str, folder_id: Option<i64>) -> Result<i64> {
    let content = normalize_text(text);
    if content.trim().is_empty() {
        return invalid("Berkas kosong.");
    }
    let name = file_name.rsplit_once('.').map_or(file_name, |(stem, _)| stem);
    add_document(
        conn,
        &NewDocument { name, source_format: format, original_name: file_name, content: &content, folder_id },
    )
}

pub fn import_txt_bytes(conn: &Connection, file_name: &str, raw: &[u8], folder_id: Option<i64>) -> Result<i64> {
    let text = decode_txt(raw, Fallback::Windows1252).map_err(|e| Error::Invalid(e.to_string()))?;
    add_imported(conn, file_name, "txt", &text, folder_id)
}

/// Picks the importer from the file extension (`txt`, `docx` or `pdf`).
pub fn import_file_bytes(conn: &Connection, file_name: &str, raw: &[u8], folder_id: Option<i64>) -> Result<i64> {
    let ext = file_name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase());
    match ext.as_str() {
        "txt" => import_txt_bytes(conn, file_name, raw, folder_id),
        "docx" => add_imported(conn, file_name, "docx", &docx_text(raw)?, folder_id),
        "pdf" => add_imported(conn, file_name, "pdf", &pdf_text(raw)?, folder_id),
        _ => invalid("Format berkas belum didukung. Pakai TXT, DOCX, atau PDF."),
    }
}

/// CSV text for `kind` = `codebook` or `references` (all codes, or only `code_id`).
pub fn export_csv(conn: &Connection, kind: &str, code_id: Option<i64>) -> Result<String> {
    match kind {
        "codebook" => codebook_csv(conn),
        "references" => references_csv(conn, code_id),
        _ => invalid("Jenis ekspor tidak dikenal."),
    }
}

/// File bytes for `kind` (`codebook` or `references`) in `format` (`csv`, `xlsx` or `docx`).
pub fn export_file(conn: &Connection, kind: &str, format: &str, code_id: Option<i64>) -> Result<Vec<u8>> {
    match (kind, format) {
        (_, "csv") => export_csv(conn, kind, code_id).map(String::into_bytes),
        ("codebook", "xlsx") => codebook_xlsx(conn),
        ("references", "xlsx") => references_xlsx(conn, code_id),
        ("references", "docx") => references_docx(conn, code_id),
        _ => invalid("Jenis atau format ekspor tidak dikenal."),
    }
}

pub fn new_code(conn: &Connection, name: &str, parent_id: Option<i64>) -> Result<i64> {
    create_code(conn, name, parent_id, "", DEFAULT_COLOR)
}

pub fn code_selection(
    conn: &Connection,
    undo: &mut CodingUndoManager,
    document_id: i64,
    code_id: i64,
    start: i64,
    end: i64,
) -> Result<()> {
    let (s, e) = selection_cp(conn, document_id, start, end)?;
    undo.capture(conn, document_id, "beri kode")?;
    add_coding(conn, document_id, code_id, s, e)
}

pub fn uncode_selection(
    conn: &Connection,
    undo: &mut CodingUndoManager,
    document_id: i64,
    code_id: i64,
    start: i64,
    end: i64,
) -> Result<()> {
    let (s, e) = selection_cp(conn, document_id, start, end)?;
    undo.capture(conn, document_id, "lepas kode")?;
    uncode(conn, document_id, code_id, s, e)
}

/// Returns `{codeId, created}`.
pub fn in_vivo_selection(
    conn: &Connection,
    undo: &mut CodingUndoManager,
    document_id: i64,
    start: i64,
    end: i64,
) -> Result<Value> {
    let (s, e) = selection_cp(conn, document_id, start, end)?;
    undo.capture(conn, document_id, "kode in vivo")?;
    let (code_id, created) = code_in_vivo(conn, document_id, s, e, DEFAULT_COLOR)?;
    Ok(json!({ "codeId": code_id, "created": created }))
}

/// Returns the document that was restored, or `null` when there is nothing to undo.
pub fn undo_last(conn: &Connection, undo: &mut CodingUndoManager) -> Result<Value> {
    Ok(undo.undo(conn)?.map_or(Value::Null, |(id, label)| json!({"documentId": id, "label": label})))
}

pub fn references_for_code(conn: &Connection, code_id: i64) -> Result<Value> {
    let mut maps: HashMap<i64, OffsetMap> = HashMap::new();
    let mut out = Vec::new();
    for r in get_references(conn, Some(code_id), None)? {
        if !maps.contains_key(&r.document_id) {
            maps.insert(r.document_id, OffsetMap::new(&get_content(conn, r.document_id)?));
        }
        let map = &maps[&r.document_id];
        out.push(json!({
            "documentId": r.document_id, "documentName": r.document_name, "quote": r.quote,
            "start": to_u16(map, r.start_index)?, "end": to_u16(map, r.end_index)?,
        }));
    }
    Ok(Value::Array(out))
}

pub fn search(conn: &Connection, query: &str) -> Result<Value> {
    if query.trim().is_empty() {
        return Ok(json!([]));
    }
    let mut maps: HashMap<i64, OffsetMap> = HashMap::new();
    let mut out = Vec::new();
    for h in search_documents(conn, query.trim(), None, false, SEARCH_LIMIT)? {
        if let std::collections::hash_map::Entry::Vacant(e) = maps.entry(h.document_id) {
            e.insert(OffsetMap::new(&get_content(conn, h.document_id)?));
        }
        let map = &maps[&h.document_id];
        out.push(json!({
            "documentId": h.document_id, "documentName": h.document_name, "context": h.context,
            "start": to_u16(map, h.start_index)?, "end": to_u16(map, h.end_index)?,
        }));
    }
    Ok(Value::Array(out))
}

/// Copies the open project next to its file. Destructive calls below run this first.
fn backup_now(conn: &Connection) -> Result<String> {
    let Some(source) = conn.path() else {
        return invalid("Proyek tidak punya berkas, backup tidak dapat dibuat.");
    };
    match backup_database(conn, Path::new(source))? {
        Some(target) => {
            prune_backups(Path::new(source), BACKUPS_KEPT);
            Ok(target.to_string_lossy().into_owned())
        }
        None => invalid("Berkas proyek tidak ditemukan, backup tidak dibuat."),
    }
}

pub fn code_impact(conn: &Connection, code_id: i64) -> Result<Value> {
    let i = code_delete_impact(conn, code_id)?;
    Ok(json!({ "name": i.name, "subcodes": i.subcodes, "references": i.references, "documents": i.documents }))
}

pub fn code_update(conn: &Connection, code_id: i64, name: &str, color: &str) -> Result<()> {
    let hex = color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !hex {
        return invalid("Warna harus berbentuk #RRGGBB.");
    }
    rename_code(conn, code_id, name, None, Some(color))
}

/// Deletes the code with its sub-codes and references, after a backup. Returns `{backup}`.
pub fn code_delete(conn: &Connection, undo: &mut CodingUndoManager, code_id: i64) -> Result<Value> {
    let impact = code_delete_impact(conn, code_id)?;
    let backup = backup_now(conn)?;
    delete_code(conn, code_id, impact.subcodes > 0)?;
    undo.clear();
    Ok(json!({ "backup": backup }))
}

pub fn folder_impact(conn: &Connection, folder_id: i64) -> Result<Value> {
    let i = folder_delete_impact(conn, folder_id)?;
    Ok(json!({ "name": i.name, "documents": i.documents, "subfolders": i.subfolders }))
}

/// Documents move to the project root. Returns `{backup, moved}`.
pub fn folder_delete(conn: &Connection, folder_id: i64) -> Result<Value> {
    let impact = folder_delete_impact(conn, folder_id)?;
    if impact.subfolders > 0 {
        return invalid("Folder masih memiliki subfolder. Pindahkan atau hapus subfolder dulu.");
    }
    let backup = backup_now(conn)?;
    delete_folder(conn, folder_id)?;
    Ok(json!({ "backup": backup, "moved": impact.documents }))
}

pub fn note_new(conn: &Connection, document_id: i64, start: i64, end: i64, body: &str) -> Result<i64> {
    let (s, e) = selection_cp(conn, document_id, start, end)?;
    create_annotation(conn, document_id, s, e, body)
}

/// Deletes the annotation after a backup. Returns `{backup}`.
pub fn note_delete(conn: &Connection, annotation_id: i64) -> Result<Value> {
    if !row_exists(conn, "annotation", annotation_id)? {
        return invalid("Anotasi tidak ditemukan.");
    }
    let backup = backup_now(conn)?;
    delete_annotation(conn, annotation_id)?;
    Ok(json!({ "backup": backup }))
}

pub fn memo_new(conn: &Connection, title: &str, body: &str, document_id: Option<i64>, code_id: Option<i64>) -> Result<i64> {
    create_memo(conn, &MemoFields { title, body, document_id, code_id })
}

pub fn memo_update(conn: &Connection, memo_id: i64, title: &str, body: &str, document_id: Option<i64>, code_id: Option<i64>) -> Result<()> {
    update_memo(conn, memo_id, &MemoFields { title, body, document_id, code_id })
}

/// Deletes the memo after a backup. Returns `{backup}`.
pub fn memo_delete(conn: &Connection, memo_id: i64) -> Result<Value> {
    if !row_exists(conn, "memo", memo_id)? {
        return invalid("Memo tidak ditemukan.");
    }
    let backup = backup_now(conn)?;
    delete_memo(conn, memo_id)?;
    Ok(json!({ "backup": backup }))
}

/// Deletes the case after a backup. Its documents stay. Returns `{backup}`.
pub fn case_remove(conn: &Connection, case_id: i64) -> Result<Value> {
    if !row_exists(conn, "research_case", case_id)? {
        return invalid("Kasus tidak ditemukan.");
    }
    let backup = backup_now(conn)?;
    delete_case(conn, case_id)?;
    Ok(json!({ "backup": backup }))
}

/// Deletes the attribute and its values after a backup. Returns `{backup}`.
pub fn attribute_remove(conn: &Connection, attribute_id: i64) -> Result<Value> {
    if !row_exists(conn, "attribute", attribute_id)? {
        return invalid("Atribut tidak ditemukan.");
    }
    let backup = backup_now(conn)?;
    delete_attribute(conn, attribute_id)?;
    Ok(json!({ "backup": backup }))
}

/// Most frequent words of one document as `[{word, count}]`, minus the custom stopwords.
pub fn frequency(conn: &Connection, document_id: i64) -> Result<Value> {
    let words = document_word_frequency(conn, document_id, WORD_LIMIT)?;
    Ok(Value::Array(words.into_iter().map(|(word, count)| json!({"word": word, "count": count})).collect()))
}

pub fn matrix_json(conn: &Connection, include_children: bool) -> Result<Value> {
    let m = code_document_matrix(conn, include_children)?;
    Ok(json!({
        "documents": m.documents.iter().map(|d| json!({"id": d.0, "name": d.1})).collect::<Vec<_>>(),
        "rows": m.rows.iter().map(|r| json!({"codeId": r.code_id, "path": r.path, "counts": r.counts, "total": r.total})).collect::<Vec<_>>(),
    }))
}

/// Hits carry UTF-16 offsets so the reader can jump to them.
pub fn query_json(conn: &Connection, op: &str, code_a: i64, code_b: i64, distance: i64) -> Result<Value> {
    let result = run_query(conn, op, code_a, code_b, distance)?;
    let mut maps: HashMap<i64, OffsetMap> = HashMap::new();
    let mut hits = Vec::new();
    for h in &result.hits {
        if let std::collections::hash_map::Entry::Vacant(e) = maps.entry(h.document_id) {
            e.insert(OffsetMap::new(&get_content(conn, h.document_id)?));
        }
        let map = &maps[&h.document_id];
        hits.push(json!({
            "documentId": h.document_id, "documentName": h.document_name, "quote": h.quote,
            "start": to_u16(map, h.start_index)?, "end": to_u16(map, h.end_index)?,
        }));
    }
    Ok(json!({ "hits": hits, "total": result.total }))
}

fn node_json(n: &Node) -> Value {
    json!({"word": n.word, "count": n.count, "children": n.children.iter().map(node_json).collect::<Vec<_>>()})
}

const TREE_DEPTH: usize = 4;
const TREE_WIDTH: usize = 6;

/// Word tree over one document, or over the whole project when `document_id` is `None`.
pub fn word_tree_json(conn: &Connection, word: &str, document_id: Option<i64>) -> Result<Value> {
    if tokens(word).len() != 1 {
        return invalid("Masukkan satu kata saja.");
    }
    let texts: Vec<String> = match document_id {
        Some(id) => vec![get_content(conn, id)?],
        None => query_all(conn, "SELECT content FROM document ORDER BY id", [], |r| r.get(0))?,
    };
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    let tree = word_tree(&refs, word, TREE_DEPTH, TREE_WIDTH);
    Ok(json!({
        "word": tokens(word)[0], "total": tree.total,
        "before": tree.before.iter().map(node_json).collect::<Vec<_>>(),
        "after": tree.after.iter().map(node_json).collect::<Vec<_>>(),
    }))
}

fn text_slice(chars: &[char], from: usize, to: usize) -> String {
    chars[from..to].iter().collect()
}

/// Everything the context panel shows for one quote: the quote with the text around
/// it, where it comes from, the codes on the same range, and related notes.
/// `start` and `end` are UTF-16 offsets; `code_id` marks the code the user came from.
pub fn coding_context(conn: &Connection, document_id: i64, start: i64, end: i64, code_id: Option<i64>) -> Result<Value> {
    let content = get_content(conn, document_id)?;
    let map = OffsetMap::new(&content);
    let (s, e) = (to_cp(&map, start)?, to_cp(&map, end)?);
    let chars: Vec<char> = content.chars().collect();
    if s < 0 || e <= s || e as usize > chars.len() {
        return invalid("Rentang kutipan tidak valid.");
    }
    let (s_us, e_us) = (s as usize, e as usize);
    let shown_end = e_us.min(s_us + QUOTE_MAX_CHARS);
    let from = s_us.saturating_sub(CONTEXT_CHARS);
    let to = (shown_end + CONTEXT_CHARS).min(chars.len());

    let (document_name, source_format, original_name): (String, String, String) = conn
        .query_row("SELECT name,source_format,original_name FROM document WHERE id=?1", [document_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    let folders: Vec<String> = query_all(
        conn,
        "WITH RECURSIVE up(id,parent_id,name,depth) AS (
             SELECT f.id,f.parent_id,f.name,0 FROM folder f JOIN document d ON d.folder_id=f.id WHERE d.id=?1
             UNION ALL
             SELECT f.id,f.parent_id,f.name,up.depth+1 FROM folder f JOIN up ON f.id=up.parent_id
         ) SELECT name FROM up ORDER BY depth DESC",
        [document_id],
        |r| r.get(0),
    )?;
    let case_name: Option<String> = query_all(
        conn,
        "SELECT c.name FROM case_document cd JOIN research_case c ON c.id=cd.case_id WHERE cd.document_id=?1",
        [document_id],
        |r| r.get(0),
    )?
    .into_iter()
    .next();

    let colors: HashMap<i64, String> = list_codes(conn)?.into_iter().map(|c| (c.id, c.color)).collect();
    let mut codes = Vec::new();
    for (id, name, _parent) in overlapping_codes(conn, document_id, s, e)? {
        codes.push(json!({
            "id": id, "name": name, "path": code_path(conn, id)?,
            "color": colors.get(&id).cloned().unwrap_or_default(), "focus": code_id == Some(id)
        }));
    }

    let mut annotations = Vec::new();
    for a in list_annotations(conn, document_id)? {
        if a.start_index < e && a.end_index > s {
            annotations.push(json!({
                "id": a.id, "body": a.body, "start": to_u16(&map, a.start_index)?, "end": to_u16(&map, a.end_index)?
            }));
        }
    }

    let memos: Vec<(i64, String, Option<i64>, Option<i64>)> = query_all(
        conn,
        "SELECT id,title,document_id,code_id FROM memo WHERE document_id=?1 OR code_id=?2 ORDER BY updated_at DESC,id DESC",
        rusqlite::params![document_id, code_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let memos: Vec<Value> = memos
        .into_iter()
        .map(|(id, title, doc, code)| json!({ "id": id, "title": title, "linkedToDocument": doc.is_some(), "linkedToCode": code.is_some() }))
        .collect();

    Ok(json!({
        "documentId": document_id, "documentName": document_name, "sourceFormat": source_format,
        "originalName": original_name, "folderPath": folders, "caseName": case_name,
        "start": start, "end": end,
        "before": text_slice(&chars, from, s_us),
        "quote": text_slice(&chars, s_us, shown_end),
        "after": text_slice(&chars, shown_end, to),
        "hasMoreBefore": from > 0, "hasMoreAfter": to < chars.len(), "quoteShortened": shown_end < e_us,
        "codes": codes, "annotations": annotations, "memos": memos
    }))
}

fn filter_text(filter: &Value, key: &str) -> Option<String> {
    filter.get(key).and_then(Value::as_str).map(str::to_string)
}

/// One page of research history, newest first. `filter` may hold `objectType`, `kind`,
/// `documentId`, `codeId`, `text`, `beforeId`, and `limit`. Returns `{events, hasMore}`.
pub fn history_list(conn: &Connection, filter: &Value) -> Result<Value> {
    let limit = filter.get("limit").and_then(Value::as_i64).unwrap_or(DEFAULT_LIMIT).clamp(1, crate::history::MAX_LIMIT - 1);
    let query = HistoryFilter {
        object_type: filter_text(filter, "objectType"),
        kind: filter_text(filter, "kind"),
        document_id: filter.get("documentId").and_then(Value::as_i64),
        code_id: filter.get("codeId").and_then(Value::as_i64),
        text: filter_text(filter, "text"),
        before_id: filter.get("beforeId").and_then(Value::as_i64),
        // One extra row tells whether another page exists.
        limit: Some(limit + 1),
    };
    let mut rows = list_events(conn, &query)?;
    let has_more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);

    let mut maps: HashMap<i64, Option<OffsetMap>> = HashMap::new();
    let mut events = Vec::with_capacity(rows.len());
    for r in rows {
        let (mut start, mut end) = (Value::Null, Value::Null);
        if let (true, Some(doc), Some(s), Some(e)) = (r.document_exists, r.document_id, r.start_index, r.end_index) {
            let map = maps.entry(doc).or_insert_with(|| get_content(conn, doc).ok().map(|c| OffsetMap::new(&c)));
            if let Some(map) = map.as_ref() {
                // A range that cannot be mapped is shown without navigation instead of failing the page.
                if let (Ok(a), Ok(b)) = (to_u16(map, s), to_u16(map, e)) {
                    start = Value::from(a);
                    end = Value::from(b);
                }
            }
        }
        events.push(json!({
            "id": r.id, "at": r.occurred_at, "kind": r.kind, "objectType": r.object_type, "objectId": r.object_id,
            "label": r.object_label, "summary": r.summary, "documentId": r.document_id, "codeId": r.code_id,
            "start": start, "end": end, "documentExists": r.document_exists, "codeExists": r.code_exists
        }));
    }
    Ok(json!({ "events": events, "hasMore": has_more }))
}

/// Reads a Framework Matrix request from the UI: `codeIds`, `includeChildren`, `caseIds`,
/// `categoryId`, `includeUnassigned`, `sort` (`name` or `total`).
pub fn framework_spec(v: &Value) -> Result<crate::framework::Spec> {
    let ids = |key: &str| -> Result<Option<Vec<i64>>> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Array(a)) => a.iter().map(|x| x.as_i64().ok_or_else(|| Error::Invalid("Daftar id tidak valid.".into()))).collect::<Result<Vec<_>>>().map(Some),
            Some(_) => invalid("Daftar id tidak valid."),
        }
    };
    let flag = |key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
    let sort = match v.get("sort").and_then(Value::as_str).unwrap_or("name") {
        "name" => crate::framework::Sort::Name,
        "total" => crate::framework::Sort::Total,
        _ => return invalid("Urutan matriks tidak dikenal."),
    };
    Ok(crate::framework::Spec {
        code_ids: ids("codeIds")?.unwrap_or_default(),
        include_children: flag("includeChildren"),
        case_ids: ids("caseIds")?,
        category_id: v.get("categoryId").and_then(Value::as_i64),
        include_unassigned: flag("includeUnassigned"),
        sort,
    })
}

fn cell_state_str(state: crate::framework::CellState) -> &'static str {
    match state {
        crate::framework::CellState::NoDocuments => "noDocuments",
        crate::framework::CellState::Empty => "empty",
        crate::framework::CellState::Filled => "filled",
    }
}

/// Grid overview: each cell carries only its state, excerpt count, and summary presence flag.
pub fn framework_json(conn: &Connection, request: &Value) -> Result<Value> {
    let fw = crate::framework::framework_overview(conn, &framework_spec(request)?)?;
    let rows: Vec<Value> = fw
        .rows
        .iter()
        .map(|row| {
            let cells: Vec<Value> = row
                .cells
                .iter()
                .map(|cell| {
                    json!({
                        "state": cell_state_str(cell.state),
                        "count": cell.count,
                        "hasSummary": cell.has_summary,
                    })
                })
                .collect();
            json!({
                "caseId": row.case_id,
                "name": row.name,
                "documents": row.documents,
                "total": row.total,
                "cells": cells,
            })
        })
        .collect();
    Ok(json!({
        "columns": fw.columns.iter().map(|c| json!({"codeId": c.0, "path": c.1})).collect::<Vec<_>>(),
        "rows": rows,
    }))
}

/// Full excerpts and summary for one cell, with UTF-16 offsets so the reader can jump to them.
pub fn framework_cell_json(conn: &Connection, case_id: Option<i64>, code_id: i64, include_children: bool) -> Result<Value> {
    let detail = crate::framework::framework_cell(conn, case_id, code_id, include_children)?;
    let mut maps: HashMap<i64, OffsetMap> = HashMap::new();
    let mut excerpts = Vec::with_capacity(detail.excerpts.len());
    for e in &detail.excerpts {
        if !maps.contains_key(&e.document_id) {
            maps.insert(e.document_id, OffsetMap::new(&get_content(conn, e.document_id)?));
        }
        let map = &maps[&e.document_id];
        excerpts.push(json!({
            "codingId": e.coding_id,
            "codeId": e.code_id,
            "documentId": e.document_id,
            "documentName": e.document_name,
            "quote": e.quote,
            "start": to_u16(map, e.start_index)?,
            "end": to_u16(map, e.end_index)?,
        }));
    }
    Ok(json!({
        "state": cell_state_str(detail.state),
        "summary": detail.summary,
        "excerpts": excerpts,
    }))
}

// ---------- M5 advanced analysis ----------

fn hits_json(conn: &Connection, result: &crate::query::QueryResult) -> Result<Vec<Value>> {
    let mut maps: HashMap<i64, OffsetMap> = HashMap::new();
    let mut hits = Vec::new();
    for h in &result.hits {
        if let std::collections::hash_map::Entry::Vacant(e) = maps.entry(h.document_id) {
            e.insert(OffsetMap::new(&get_content(conn, h.document_id)?));
        }
        let map = &maps[&h.document_id];
        hits.push(json!({
            "documentId": h.document_id, "documentName": h.document_name, "quote": h.quote,
            "start": to_u16(map, h.start_index)?, "end": to_u16(map, h.end_index)?,
        }));
    }
    Ok(hits)
}

/// `request` is a definition: `{expr, scope}`. Used for both ad hoc and saved queries.
pub fn expression_json(conn: &Connection, request: &Value) -> Result<Value> {
    let (result, summary) = crate::advanced::evaluate_definition(conn, request)?;
    Ok(json!({ "hits": hits_json(conn, &result)?, "total": result.total, "summary": summary }))
}

pub fn saved_run_json(conn: &Connection, query_id: i64) -> Result<Value> {
    expression_json(conn, &crate::advanced::saved_definition(conn, query_id)?)
}

pub fn excerpts_json(conn: &Connection, request: &Value) -> Result<Value> {
    let ids: Vec<i64> = match request.get("documentIds").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_i64).collect(),
        None => return invalid("Daftar dokumen tidak valid."),
    };
    let code_id = match request.get("codeId").and_then(Value::as_i64) {
        Some(id) => id,
        None => return invalid("Kode tidak valid."),
    };
    let include = request.get("includeChildren").and_then(Value::as_bool).unwrap_or(false);
    let result = crate::advanced::excerpts(conn, &ids, code_id, include)?;
    Ok(json!({ "hits": hits_json(conn, &result)?, "total": result.total }))
}
