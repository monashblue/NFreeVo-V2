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
use crate::cases::{case_documents, case_values, delete_attribute, delete_case, list_attributes, list_cases};
use crate::codebook::{code_delete_impact, create_code, delete_code, list_codes, rename_code, DEFAULT_COLOR};
use crate::coding::{add_coding, code_in_vivo, uncode, CodingUndoManager};
use crate::documents::{add_document, get_content, list_documents, NewDocument};
use crate::error::{invalid, query_all, row_exists, Error, Result};
use crate::db::{backup_database, list_backups, prune_backups};
use crate::export::{codebook_csv, codebook_xlsx, references_csv, references_docx, references_xlsx};
use crate::import::{docx_text, pdf_text};
use crate::folders::{delete_folder, folder_delete_impact, list_folders};
use crate::memos::{create_memo, delete_memo, list_memos, update_memo, MemoFields};
use crate::project::{get_project_properties, warn_if_cloud_synced};
use crate::query::{code_document_matrix, run_query};

const SEARCH_LIMIT: usize = 200;
const WORD_LIMIT: usize = 30;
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

pub fn document_view(conn: &Connection, document_id: i64) -> Result<Value> {
    let content = get_content(conn, document_id)?;
    let map = OffsetMap::new(&content);
    let rows: Vec<(i64, i64, i64, i64)> = query_all(
        conn,
        "SELECT id,code_id,start_index,end_index FROM coding WHERE document_id=?1 ORDER BY start_index,end_index",
        [document_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let mut codings = Vec::with_capacity(rows.len());
    for (id, code_id, s, e) in rows {
        codings.push(json!({"id": id, "codeId": code_id, "start": to_u16(&map, s)?, "end": to_u16(&map, e)?}));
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
        if !maps.contains_key(&h.document_id) {
            maps.insert(h.document_id, OffsetMap::new(&get_content(conn, h.document_id)?));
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
        if !maps.contains_key(&h.document_id) {
            maps.insert(h.document_id, OffsetMap::new(&get_content(conn, h.document_id)?));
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
