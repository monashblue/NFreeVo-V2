//! M5 advanced analysis. Everything here only reads coding data, except saved
//! query definitions, which live in their own table. Ranges are code-point offsets.
//!
//! Semantics (see docs/M5_ADVANCED_ANALYSIS.md):
//! - Every code operand includes its sub-codes.
//! - `and`: stretches carried by both operands. `or`: stretches carried by either.
//!   `not`: whole left ranges that share no character with the right operand.
//!   `near`: whole left ranges whose gap to some right range is at most `distance`
//!   characters (0 = overlapping or touching).
//! - Operations work inside one document. They never join text across documents.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use nfreevo_core::intervals::{merge_intervals, Interval};
use nfreevo_core::querylogic::{both, either, near, without};
use rusqlite::Connection;
use serde_json::{json, Value};

use crate::codebook::{branch_ids, code_path};
use crate::documents::get_content;
use crate::error::{invalid, query_all, row_exists, unique_or, Error, Result};
use crate::query::{QueryHit, QueryResult};

const MAX_HITS: usize = 500;
const MAX_DISTANCE: i64 = 100_000;
const MAX_DEPTH: usize = 8;
const MAX_LEAVES: usize = 12;
const MAX_CODES: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Code(i64),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>, Box<Expr>),
    Near(Box<Expr>, Box<Expr>, i64),
}

type Leaves = HashMap<i64, BTreeMap<i64, Vec<Interval>>>;

fn operand(v: &Value, key: &str, depth: usize, leaves: &mut usize) -> Result<Box<Expr>> {
    match v.get(key) {
        Some(x) if x.is_object() => Ok(Box::new(Expr::parse_at(x, depth + 1, leaves)?)),
        _ => invalid("Operasi query kekurangan operan."),
    }
}

impl Expr {
    /// Reads `{"t":"code","id":N}` or `{"t":"and"|"or"|"not"|"near","a":..,"b":..,"distance":N}`.
    pub fn parse(v: &Value) -> Result<Expr> {
        let mut leaves = 0;
        Self::parse_at(v, 1, &mut leaves)
    }

    fn parse_at(v: &Value, depth: usize, leaves: &mut usize) -> Result<Expr> {
        if depth > MAX_DEPTH {
            return invalid("Query terlalu bersarang (maksimal 8 tingkat).");
        }
        let kind = v.get("t").and_then(Value::as_str).unwrap_or("");
        if kind == "code" {
            *leaves += 1;
            if *leaves > MAX_LEAVES {
                return invalid("Query memuat terlalu banyak kode (maksimal 12).");
            }
            return match v.get("id").and_then(Value::as_i64) {
                Some(id) => Ok(Expr::Code(id)),
                None => invalid("Kode dalam query tidak valid."),
            };
        }
        if !matches!(kind, "and" | "or" | "not" | "near") {
            return invalid("Jenis operasi query tidak dikenal.");
        }
        let a = operand(v, "a", depth, leaves)?;
        let b = operand(v, "b", depth, leaves)?;
        Ok(match kind {
            "and" => Expr::And(a, b),
            "or" => Expr::Or(a, b),
            "not" => Expr::Not(a, b),
            _ => {
                let d = v.get("distance").and_then(Value::as_i64).unwrap_or(0);
                if !(0..=MAX_DISTANCE).contains(&d) {
                    return invalid("Jarak harus antara 0 dan 100000 karakter.");
                }
                Expr::Near(a, b, d)
            }
        })
    }

    pub fn leaf_ids(&self, out: &mut Vec<i64>) {
        match self {
            Expr::Code(id) => out.push(*id),
            Expr::And(a, b) | Expr::Or(a, b) | Expr::Not(a, b) | Expr::Near(a, b, _) => {
                a.leaf_ids(out);
                b.leaf_ids(out);
            }
        }
    }

    fn inner(&self, names: &HashMap<i64, String>) -> String {
        let name = |e: &Expr| e.inner(names);
        match self {
            Expr::Code(id) => format!("\"{}\"", names.get(id).map(String::as_str).unwrap_or("?")),
            Expr::And(a, b) => format!("({} DAN {})", name(a), name(b)),
            Expr::Or(a, b) => format!("({} ATAU {})", name(a), name(b)),
            Expr::Not(a, b) => format!("({} KECUALI {})", name(a), name(b)),
            Expr::Near(a, b, d) => format!("({} DEKAT {}, jarak paling jauh {} karakter)", name(a), name(b), d),
        }
    }

    /// One-line description shown to the user next to the result.
    pub fn describe(&self, names: &HashMap<i64, String>) -> String {
        let text = self.inner(names);
        match self {
            Expr::Code(_) => text,
            _ => text[1..text.len() - 1].to_string(),
        }
    }

    fn eval(&self, doc: i64, leaves: &Leaves) -> Vec<Interval> {
        match self {
            Expr::Code(id) => {
                let mut v = leaves.get(id).and_then(|m| m.get(&doc)).cloned().unwrap_or_default();
                v.sort_unstable();
                v.dedup();
                v
            }
            Expr::And(a, b) => both(&a.eval(doc, leaves), &b.eval(doc, leaves)),
            Expr::Or(a, b) => either(&a.eval(doc, leaves), &b.eval(doc, leaves)),
            Expr::Not(a, b) => without(&a.eval(doc, leaves), &b.eval(doc, leaves)),
            Expr::Near(a, b, d) => near(&a.eval(doc, leaves), &b.eval(doc, leaves), *d),
        }
    }
}

fn id_list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn ids_of(v: &Value, key: &str) -> Result<Option<Vec<i64>>> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| x.as_i64().ok_or_else(|| Error::Invalid("Daftar id tidak valid.".into())))
            .collect::<Result<Vec<_>>>()
            .map(Some),
        Some(_) => invalid("Daftar id tidak valid."),
    }
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// Raw coding ranges of a code per document, with sub-codes when asked.
fn ranges_of(conn: &Connection, code_id: i64, include_children: bool) -> Result<BTreeMap<i64, Vec<Interval>>> {
    if !row_exists(conn, "code", code_id)? {
        return invalid("Kode tidak ditemukan.");
    }
    let ids = if include_children { branch_ids(conn, code_id)? } else { vec![code_id] };
    let rows: Vec<(i64, i64, i64)> = query_all(
        conn,
        &format!(
            "SELECT document_id,start_index,end_index FROM coding WHERE code_id IN ({}) ORDER BY document_id,start_index",
            id_list(&ids)
        ),
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut by_document: BTreeMap<i64, Vec<Interval>> = BTreeMap::new();
    for (document_id, start, end) in rows {
        by_document.entry(document_id).or_default().push((start, end));
    }
    Ok(by_document)
}

/// Documents allowed by `scope`, or `None` when nothing narrows the project.
/// Keys: `documentIds`, `caseIds`, `attribute: {id, value}`. Several keys intersect.
/// Attribute values are compared after trimming and ASCII case folding.
pub fn scope_documents(conn: &Connection, scope: Option<&Value>) -> Result<Option<BTreeSet<i64>>> {
    let s = match scope {
        Some(s) if s.is_object() => s,
        _ => return Ok(None),
    };
    let mut sets: Vec<BTreeSet<i64>> = Vec::new();
    if let Some(ids) = ids_of(s, "documentIds")? {
        sets.push(ids.into_iter().collect());
    }
    if let Some(ids) = ids_of(s, "caseIds")? {
        let found: Vec<i64> = if ids.is_empty() {
            Vec::new()
        } else {
            query_all(
                conn,
                &format!("SELECT document_id FROM case_document WHERE case_id IN ({})", id_list(&ids)),
                [],
                |r| r.get(0),
            )?
        };
        sets.push(found.into_iter().collect());
    }
    if let Some(attr) = s.get("attribute").filter(|a| a.is_object()) {
        let id = attr.get("id").and_then(Value::as_i64);
        let value = attr.get("value").and_then(Value::as_str).map(str::trim).unwrap_or("");
        let id = match id {
            Some(id) if !value.is_empty() => id,
            _ => return invalid("Filter atribut butuh atribut dan nilai."),
        };
        let found: Vec<i64> = query_all(
            conn,
            "SELECT cd.document_id FROM case_document cd JOIN case_attribute ca ON ca.case_id=cd.case_id \
             WHERE ca.attribute_id=?1 AND lower(trim(ca.value))=lower(?2)",
            rusqlite::params![id, value],
            |r| r.get(0),
        )?;
        sets.push(found.into_iter().collect());
    }
    let mut it = sets.into_iter();
    let first = match it.next() {
        Some(f) => f,
        None => return Ok(None),
    };
    Ok(Some(it.fold(first, |acc, s| acc.intersection(&s).copied().collect())))
}

fn missing_codes(conn: &Connection, expr: &Expr) -> Result<Vec<i64>> {
    let mut ids = Vec::new();
    expr.leaf_ids(&mut ids);
    ids.sort_unstable();
    ids.dedup();
    let mut missing = Vec::new();
    for id in ids {
        if !row_exists(conn, "code", id)? {
            missing.push(id);
        }
    }
    Ok(missing)
}

/// Runs a definition `{expr, scope}`. Fails with the missing code ids named when a code was deleted.
pub fn evaluate_definition(conn: &Connection, definition: &Value) -> Result<(QueryResult, String)> {
    let expr = Expr::parse(definition.get("expr").unwrap_or(&Value::Null))?;
    let missing = missing_codes(conn, &expr)?;
    if !missing.is_empty() {
        return Err(Error::Invalid(format!(
            "Query ini memakai kode yang sudah dihapus (id {}). Muat query ke pembangun, ganti kodenya, lalu simpan ulang.",
            id_list(&missing)
        )));
    }
    // Saved and ordinary expressions historically include sub-codes. Visualization requests
    // can set this explicitly so a bar opened for a direct-only pattern result stays direct-only.
    let include_children = definition
        .get("includeChildren")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let scope = scope_documents(conn, definition.get("scope"))?;
    let mut ids = Vec::new();
    expr.leaf_ids(&mut ids);
    ids.sort_unstable();
    ids.dedup();
    let mut leaves: Leaves = HashMap::new();
    let mut names: HashMap<i64, String> = HashMap::new();
    for id in ids {
        leaves.insert(id, ranges_of(conn, id, include_children)?);
        names.insert(id, code_path(conn, id)?);
    }
    let mut docs: BTreeSet<i64> = BTreeSet::new();
    for m in leaves.values() {
        docs.extend(m.keys().copied());
    }
    let mut result = QueryResult { hits: Vec::new(), total: 0 };
    for doc in docs {
        if scope.as_ref().is_some_and(|s| !s.contains(&doc)) {
            continue;
        }
        let found = expr.eval(doc, &leaves);
        result.total += found.len();
        if found.is_empty() || result.hits.len() >= MAX_HITS {
            continue;
        }
        let name: String = conn.query_row("SELECT name FROM document WHERE id=?1", [doc], |r| r.get(0))?;
        let content = get_content(conn, doc)?;
        for (start, end) in found {
            if result.hits.len() >= MAX_HITS {
                break;
            }
            let quote = content.chars().skip(start as usize).take((end - start) as usize).collect();
            result.hits.push(QueryHit { document_id: doc, document_name: name.clone(), start_index: start, end_index: end, quote });
        }
    }
    Ok((result, expr.describe(&names)))
}

struct Group {
    key: String,
    label: String,
    /// One entry per case (or per document). `cases` counts members with at least one reference.
    members: Vec<Vec<i64>>,
}

fn clean_codes(request: &Value, min: usize) -> Result<Vec<i64>> {
    let mut ids = ids_of(request, "codeIds")?.unwrap_or_default();
    let mut seen = BTreeSet::new();
    ids.retain(|id| seen.insert(*id));
    if ids.len() < min {
        return invalid(if min > 1 { "Pilih minimal dua kode." } else { "Pilih minimal satu kode." });
    }
    if ids.len() > MAX_CODES {
        return invalid("Pilih paling banyak 30 kode.");
    }
    Ok(ids)
}

fn code_info(conn: &Connection, ids: &[i64]) -> Result<Vec<Value>> {
    ids.iter().map(|&id| Ok(json!({"id": id, "path": code_path(conn, id)?}))).collect()
}

fn scoped_documents(conn: &Connection, scope: &Option<BTreeSet<i64>>) -> Result<Vec<(i64, String)>> {
    let all: Vec<(i64, String)> =
        query_all(conn, "SELECT id,name FROM document ORDER BY name COLLATE NOCASE,id", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(all.into_iter().filter(|d| scope.as_ref().is_none_or(|s| s.contains(&d.0))).collect())
}

/// Counts coding per group and code. `by` is `case`, `document` or `attribute` (needs `attributeId`).
/// Cells carry counts only. The excerpts behind a cell come from [`excerpts`].
pub fn compare(conn: &Connection, request: &Value) -> Result<Value> {
    let by = request.get("by").and_then(Value::as_str).unwrap_or("case");
    let codes = clean_codes(request, 1)?;
    let include_children = flag(request, "includeChildren");
    let scope = scope_documents(conn, request.get("scope"))?;
    let docs = scoped_documents(conn, &scope)?;
    let doc_ids: BTreeSet<i64> = docs.iter().map(|d| d.0).collect();

    let mut by_case: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for (case_id, doc_id) in query_all::<(i64, i64), _>(
        conn,
        "SELECT case_id,document_id FROM case_document ORDER BY case_id,document_id",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )? {
        if doc_ids.contains(&doc_id) {
            by_case.entry(case_id).or_default().push(doc_id);
        }
    }
    let cases: Vec<(i64, String)> =
        query_all(conn, "SELECT id,name FROM research_case ORDER BY name COLLATE NOCASE,id", [], |r| Ok((r.get(0)?, r.get(1)?)))?;

    let mut groups: Vec<Group> = Vec::new();
    match by {
        "document" => {
            for (id, name) in &docs {
                groups.push(Group { key: format!("d:{id}"), label: name.clone(), members: vec![vec![*id]] });
            }
        }
        "case" => {
            for (id, name) in &cases {
                if let Some(d) = by_case.get(id) {
                    groups.push(Group { key: format!("c:{id}"), label: name.clone(), members: vec![d.clone()] });
                }
            }
            let assigned: BTreeSet<i64> = by_case.values().flatten().copied().collect();
            let loose: Vec<i64> = docs.iter().map(|d| d.0).filter(|d| !assigned.contains(d)).collect();
            if !loose.is_empty() {
                groups.push(Group { key: "c:none".into(), label: "(Tanpa kasus)".into(), members: vec![loose] });
            }
        }
        "attribute" => {
            let attribute_id = match request.get("attributeId").and_then(Value::as_i64) {
                Some(id) if row_exists(conn, "attribute", id)? => id,
                _ => return invalid("Pilih atribut untuk pembanding."),
            };
            let values: HashMap<i64, String> = query_all::<(i64, String), _>(
                conn,
                "SELECT case_id,value FROM case_attribute WHERE attribute_id=?1",
                [attribute_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?
            .into_iter()
            .collect();
            let mut buckets: BTreeMap<String, (String, Vec<Vec<i64>>)> = BTreeMap::new();
            for (id, _) in &cases {
                let d = match by_case.get(id) {
                    Some(d) => d,
                    None => continue,
                };
                let raw = values.get(id).map(|v| v.trim()).unwrap_or("");
                let key = raw.to_lowercase();
                let label = if raw.is_empty() { "(Tanpa nilai)".to_string() } else { raw.to_string() };
                buckets.entry(key).or_insert_with(|| (label, Vec::new())).1.push(d.clone());
            }
            type AttrBucket = (String, (String, Vec<Vec<i64>>));
            let mut list: Vec<AttrBucket> = buckets.into_iter().collect();
            list.sort_by(|a, b| (a.0.is_empty(), &a.0).cmp(&(b.0.is_empty(), &b.0)));
            for (key, (label, members)) in list {
                groups.push(Group { key: format!("a:{key}"), label, members });
            }
        }
        _ => return invalid("Dasar pembanding tidak dikenal."),
    }

    let mut ranges = Vec::new();
    for &id in &codes {
        ranges.push(ranges_of(conn, id, include_children)?);
    }
    let mut out = Vec::new();
    for g in &groups {
        let mut document_ids: Vec<i64> = g.members.iter().flatten().copied().collect();
        document_ids.sort_unstable();
        document_ids.dedup();
        let mut cells = Vec::new();
        for r in &ranges {
            let (mut references, mut coded_chars, mut with_code) = (0i64, 0i64, 0i64);
            for member in &g.members {
                let mut member_refs = 0i64;
                for d in member {
                    if let Some(iv) = r.get(d) {
                        member_refs += iv.len() as i64;
                        coded_chars += merge_intervals(iv.iter().copied()).iter().map(|&(a, b)| b - a).sum::<i64>();
                    }
                }
                references += member_refs;
                if member_refs > 0 {
                    with_code += 1;
                }
            }
            cells.push(json!({"references": references, "codedChars": coded_chars, "cases": with_code}));
        }
        out.push(json!({
            "key": g.key, "label": g.label, "documentIds": document_ids,
            "caseTotal": g.members.len(), "cells": cells
        }));
    }
    Ok(json!({
        "by": by,
        "codes": code_info(conn, &codes)?,
        "groups": out,
        "note": "Angka ini menghitung rujukan coding, bukan seberapa penting atau seberapa umum sebuah tema. Dokumen yang lebih panjang atau lebih banyak dikode cenderung memuat lebih banyak rujukan."
    }))
}

/// Coded excerpts of one code inside the given documents, for tracing a comparison cell.
pub fn excerpts(conn: &Connection, document_ids: &[i64], code_id: i64, include_children: bool) -> Result<QueryResult> {
    let ranges = ranges_of(conn, code_id, include_children)?;
    let wanted: BTreeSet<i64> = document_ids.iter().copied().collect();
    let mut result = QueryResult { hits: Vec::new(), total: 0 };
    for (doc, list) in &ranges {
        if !wanted.contains(doc) {
            continue;
        }
        let mut list = list.clone();
        list.sort_unstable();
        list.dedup();
        result.total += list.len();
        if result.hits.len() >= MAX_HITS {
            continue;
        }
        let name: String = conn.query_row("SELECT name FROM document WHERE id=?1", [doc], |r| r.get(0))?;
        let content = get_content(conn, *doc)?;
        for (start, end) in list {
            if result.hits.len() >= MAX_HITS {
                break;
            }
            let quote = content.chars().skip(start as usize).take((end - start) as usize).collect();
            result.hits.push(QueryHit { document_id: *doc, document_name: name.clone(), start_index: start, end_index: end, quote });
        }
    }
    Ok(result)
}

/// For every pair of the chosen codes: documents carrying both, and stretches where they overlap.
/// Counts describe the coding only. They say nothing about strength or significance.
pub fn co_occurrence(conn: &Connection, request: &Value) -> Result<Value> {
    let codes = clean_codes(request, 2)?;
    let include_children = flag(request, "includeChildren");
    let scope = scope_documents(conn, request.get("scope"))?;
    let total_documents = scoped_documents(conn, &scope)?.len();
    let in_scope = |d: &i64| scope.as_ref().is_none_or(|s| s.contains(d));
    let mut ranges: Vec<BTreeMap<i64, Vec<Interval>>> = Vec::new();
    for &id in &codes {
        let mut m = ranges_of(conn, id, include_children)?;
        m.retain(|d, _| in_scope(d));
        ranges.push(m);
    }
    let mut per_code = Vec::new();
    for (i, &id) in codes.iter().enumerate() {
        let references: usize = ranges[i].values().map(Vec::len).sum();
        per_code.push(json!({"id": id, "path": code_path(conn, id)?, "documents": ranges[i].len(), "references": references}));
    }
    let mut pairs: Vec<(usize, usize, i64, i64)> = Vec::new();
    for i in 0..codes.len() {
        for j in (i + 1)..codes.len() {
            let (mut documents, mut overlaps) = (0i64, 0i64);
            for (doc, a) in &ranges[i] {
                if let Some(b) = ranges[j].get(doc) {
                    documents += 1;
                    let mut a = a.clone();
                    let mut b = b.clone();
                    a.sort_unstable();
                    b.sort_unstable();
                    overlaps += both(&a, &b).len() as i64;
                }
            }
            if documents > 0 {
                pairs.push((i, j, documents, overlaps));
            }
        }
    }
    pairs.sort_by(|x, y| (y.3, y.2, x.0, x.1).cmp(&(x.3, x.2, y.0, y.1)));
    let pairs_json: Vec<Value> = pairs
        .iter()
        .map(|&(i, j, documents, overlaps)| json!({"a": codes[i], "b": codes[j], "documents": documents, "overlaps": overlaps}))
        .collect();
    Ok(json!({
        "totalDocuments": total_documents,
        "codes": per_code,
        "pairs": pairs_json,
        "note": "Kode yang sering dipakai akan sering muncul bersama kode lain hanya karena jumlahnya banyak. Angka ini bukan ukuran kekuatan atau signifikansi hubungan. Baca kutipannya sebelum menarik kesimpulan."
    }))
}

// ---------- saved queries ----------

fn check_definition(conn: &Connection, definition: &Value) -> Result<()> {
    let expr = Expr::parse(definition.get("expr").unwrap_or(&Value::Null))?;
    if !missing_codes(conn, &expr)?.is_empty() {
        return invalid("Kode dalam query tidak ditemukan.");
    }
    match definition.get("scope") {
        None | Some(Value::Null) | Some(Value::Object(_)) => Ok(()),
        Some(_) => invalid("Cakupan query tidak valid."),
    }
}

pub fn save_query(conn: &Connection, query_id: Option<i64>, name: &str, description: &str, definition: &Value) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 {
        return invalid("Nama query harus 1 sampai 120 karakter.");
    }
    if description.chars().count() > 2000 {
        return invalid("Deskripsi query paling panjang 2000 karakter.");
    }
    check_definition(conn, definition)?;
    let body = json!({"expr": definition.get("expr"), "scope": definition.get("scope")}).to_string();
    match query_id {
        None => {
            conn.execute(
                "INSERT INTO saved_query (name,description,definition) VALUES (?1,?2,?3)",
                rusqlite::params![name, description, body],
            )
            .map_err(|e| unique_or(e, "Nama query sudah dipakai."))?;
            Ok(conn.last_insert_rowid())
        }
        Some(id) => {
            let n = conn
                .execute(
                    "UPDATE saved_query SET name=?1,description=?2,definition=?3,updated_at=datetime('now') WHERE id=?4",
                    rusqlite::params![name, description, body, id],
                )
                .map_err(|e| unique_or(e, "Nama query sudah dipakai."))?;
            if n == 0 {
                return invalid("Query tersimpan tidak ditemukan.");
            }
            Ok(id)
        }
    }
}

pub fn delete_saved(conn: &Connection, query_id: i64) -> Result<()> {
    if conn.execute("DELETE FROM saved_query WHERE id=?1", [query_id])? == 0 {
        return invalid("Query tersimpan tidak ditemukan.");
    }
    Ok(())
}

/// Saved queries with the ids of any codes that no longer exist (`missingCodes`).
pub fn list_saved(conn: &Connection) -> Result<Value> {
    let rows: Vec<(i64, String, String, String, String)> = query_all(
        conn,
        "SELECT id,name,description,definition,updated_at FROM saved_query ORDER BY name COLLATE NOCASE,id",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    let mut out = Vec::new();
    for (id, name, description, definition, updated_at) in rows {
        let def: Value = serde_json::from_str(&definition).unwrap_or(Value::Null);
        let (missing, unreadable) = match Expr::parse(def.get("expr").unwrap_or(&Value::Null)) {
            Ok(e) => (missing_codes(conn, &e)?, false),
            Err(_) => (Vec::new(), true),
        };
        out.push(json!({
            "id": id, "name": name, "description": description, "definition": def,
            "updatedAt": updated_at, "missingCodes": missing, "unreadable": unreadable
        }));
    }
    Ok(Value::Array(out))
}

pub fn saved_definition(conn: &Connection, query_id: i64) -> Result<Value> {
    let text: Option<String> = rusqlite::OptionalExtension::optional(
        conn.query_row("SELECT definition FROM saved_query WHERE id=?1", [query_id], |r| r.get::<_, String>(0)),
    )?;
    match text {
        Some(t) => serde_json::from_str(&t).or_else(|_| invalid("Definisi query tersimpan rusak.")),
        None => invalid("Query tersimpan tidak ditemukan."),
    }
}
