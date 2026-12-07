//! Read-only queries over the project: search, frequency, and coded excerpts.

use nfreevo_core::frequency::word_frequency;
use nfreevo_core::search::{context, find_phrase};
use rusqlite::Connection;

use crate::error::{invalid, query_all, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub document_id: i64,
    pub document_name: String,
    pub start_index: i64,
    pub end_index: i64,
    pub context: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingCount {
    pub code_id: i64,
    pub code_name: String,
    pub references: i64,
    pub documents: i64,
    pub coded_characters: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub coding_id: i64,
    pub code_id: i64,
    pub code_name: String,
    pub color: String,
    pub document_id: i64,
    pub document_name: String,
    pub start_index: i64,
    pub end_index: i64,
    pub quote: String,
}

/// Literal phrase search in one document or all of them. Ranges are code-point offsets.
pub fn search_documents(
    conn: &Connection,
    query: &str,
    document_id: Option<i64>,
    case_sensitive: bool,
    limit: usize,
) -> Result<Vec<SearchHit>> {
    let documents = query_all(
        conn,
        "SELECT id,name,content FROM document WHERE (?1 IS NULL OR id=?1) ORDER BY name COLLATE NOCASE,id",
        [document_id],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
    )?;
    let mut hits = Vec::new();
    for (id, name, content) in documents {
        for (start, end) in find_phrase(&content, query, case_sensitive, limit - hits.len()) {
            hits.push(SearchHit {
                document_id: id,
                document_name: name.clone(),
                start_index: start as i64,
                end_index: end as i64,
                context: context(&content, start, end, 60),
            });
        }
        if hits.len() >= limit {
            break;
        }
    }
    Ok(hits)
}

pub fn custom_stopwords(conn: &Connection) -> Result<Vec<String>> {
    query_all(conn, "SELECT word FROM custom_stopword ORDER BY word", [], |r| r.get(0))
}

/// Splits on whitespace, commas and semicolons and stores lowercase. Returns how many were new.
pub fn add_stopwords(conn: &Connection, input: &str) -> Result<usize> {
    let words: Vec<String> = input
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        return invalid("Tulis minimal satu kata.");
    }
    let tx = conn.unchecked_transaction()?;
    let mut added = 0;
    for w in &words {
        added += tx.execute("INSERT OR IGNORE INTO custom_stopword(word) VALUES(?1)", [w])?;
    }
    tx.commit()?;
    Ok(added)
}

pub fn remove_stopword(conn: &Connection, word: &str) -> Result<()> {
    if conn.execute("DELETE FROM custom_stopword WHERE word=?1", [word])? == 0 {
        return invalid("Stopword tidak ditemukan.");
    }
    Ok(())
}

/// Word frequency of one document, skipping the project's custom stopwords.
pub fn document_word_frequency(conn: &Connection, document_id: i64, limit: usize) -> Result<Vec<(String, usize)>> {
    let content = crate::documents::get_content(conn, document_id)?;
    Ok(word_frequency(&content, &custom_stopwords(conn)?, limit))
}

/// Per code: references, documents touched, and coded characters (all documents or one).
pub fn coding_frequency(conn: &Connection, document_id: Option<i64>) -> Result<Vec<CodingCount>> {
    query_all(
        conn,
        "SELECT k.id,k.name,COUNT(c.id),COUNT(DISTINCT c.document_id),COALESCE(SUM(c.end_index-c.start_index),0)
         FROM code k LEFT JOIN coding c ON c.code_id=k.id AND (?1 IS NULL OR c.document_id=?1)
         GROUP BY k.id,k.name ORDER BY COUNT(c.id) DESC,k.name COLLATE NOCASE",
        [document_id],
        |r| {
            Ok(CodingCount {
                code_id: r.get(0)?,
                code_name: r.get(1)?,
                references: r.get(2)?,
                documents: r.get(3)?,
                coded_characters: r.get(4)?,
            })
        },
    )
}

/// Coded excerpts of a code and/or a document, quoted from the immutable source text.
pub fn get_references(conn: &Connection, code_id: Option<i64>, document_id: Option<i64>) -> Result<Vec<Reference>> {
    let rows = query_all(
        conn,
        "SELECT c.id,c.code_id,k.name,k.color,c.document_id,d.name,d.content,c.start_index,c.end_index
         FROM coding c JOIN code k ON k.id=c.code_id JOIN document d ON d.id=c.document_id
         WHERE (?1 IS NULL OR c.code_id=?1) AND (?2 IS NULL OR c.document_id=?2)
         ORDER BY k.name COLLATE NOCASE,d.name COLLATE NOCASE,c.start_index,c.end_index",
        [code_id, document_id],
        |r| {
            Ok((
                r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?,
                r.get::<_, i64>(7)?, r.get::<_, i64>(8)?,
            ))
        },
    )?;
    let mut out = Vec::with_capacity(rows.len());
    for (coding_id, code_id, code_name, color, document_id, document_name, content, start, end) in rows {
        if start < 0 || end <= start || end > content.chars().count() as i64 {
            return invalid(&format!("Rentang coding tidak valid: {coding_id}"));
        }
        let quote = content.chars().skip(start as usize).take((end - start) as usize).collect();
        out.push(Reference {
            coding_id, code_id, code_name, color, document_id, document_name,
            start_index: start, end_index: end, quote,
        });
    }
    Ok(out)
}
