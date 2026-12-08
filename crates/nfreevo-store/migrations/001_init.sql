PRAGMA foreign_keys = ON;
PRAGMA journal_mode = DELETE;
PRAGMA synchronous = FULL;
PRAGMA user_version = 1;

CREATE TABLE IF NOT EXISTS project (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    title TEXT NOT NULL,
    researcher TEXT,
    description TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS folder (
    id INTEGER PRIMARY KEY,
    parent_id INTEGER REFERENCES folder(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS document (
    id INTEGER PRIMARY KEY,
    folder_id INTEGER REFERENCES folder(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    source_format TEXT NOT NULL CHECK (source_format IN ('txt','docx','pdf')),
    original_name TEXT NOT NULL,
    content TEXT NOT NULL,
    content_length INTEGER NOT NULL CHECK (content_length >= 0),
    content_sha256 TEXT NOT NULL,
    imported_at TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK (content_length = length(content))
);

CREATE TRIGGER IF NOT EXISTS document_content_locked
BEFORE UPDATE OF content, content_length ON document
BEGIN
    SELECT RAISE(ABORT, 'Isi dokumen tidak boleh diubah.');
END;

CREATE TABLE IF NOT EXISTS code (
    id INTEGER PRIMARY KEY,
    parent_id INTEGER REFERENCES code(id) ON DELETE RESTRICT,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NOT NULL DEFAULT '',
    color TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE UNIQUE INDEX IF NOT EXISTS code_sibling_name
ON code (ifnull(parent_id, 0), name COLLATE NOCASE);

CREATE TABLE IF NOT EXISTS coding (
    id INTEGER PRIMARY KEY,
    document_id INTEGER NOT NULL REFERENCES document(id) ON DELETE CASCADE,
    code_id INTEGER NOT NULL REFERENCES code(id) ON DELETE CASCADE,
    start_index INTEGER NOT NULL CHECK (start_index >= 0),
    end_index INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK (end_index > start_index),
    UNIQUE (document_id, code_id, start_index, end_index)
);

CREATE INDEX IF NOT EXISTS coding_by_code
ON coding (code_id, document_id, start_index);
CREATE INDEX IF NOT EXISTS coding_by_doc
ON coding (document_id, start_index);

CREATE TRIGGER IF NOT EXISTS coding_in_range_insert
BEFORE INSERT ON coding
WHEN NEW.end_index > (SELECT content_length FROM document WHERE id = NEW.document_id)
BEGIN
    SELECT RAISE(ABORT, 'Rentang melewati panjang dokumen.');
END;

CREATE TRIGGER IF NOT EXISTS coding_in_range_update
BEFORE UPDATE OF document_id, start_index, end_index ON coding
WHEN NEW.end_index > (SELECT content_length FROM document WHERE id = NEW.document_id)
BEGIN
    SELECT RAISE(ABORT, 'Rentang melewati panjang dokumen.');
END;

CREATE TABLE IF NOT EXISTS annotation (
    id INTEGER PRIMARY KEY,
    document_id INTEGER NOT NULL REFERENCES document(id) ON DELETE CASCADE,
    start_index INTEGER NOT NULL CHECK (start_index >= 0),
    end_index INTEGER NOT NULL,
    body TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK (end_index > start_index)
);

CREATE TABLE IF NOT EXISTS memo (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    document_id INTEGER REFERENCES document(id) ON DELETE SET NULL,
    code_id INTEGER REFERENCES code(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CHECK (document_id IS NULL OR code_id IS NULL)
);

CREATE TABLE IF NOT EXISTS custom_stopword (
    word TEXT PRIMARY KEY COLLATE NOCASE
);

CREATE INDEX IF NOT EXISTS annotation_by_document
ON annotation (document_id, start_index, end_index);

CREATE TRIGGER IF NOT EXISTS annotation_in_range_insert
BEFORE INSERT ON annotation
WHEN NEW.end_index > (SELECT content_length FROM document WHERE id = NEW.document_id)
BEGIN
    SELECT RAISE(ABORT, 'Rentang anotasi melewati panjang dokumen.');
END;

CREATE TRIGGER IF NOT EXISTS annotation_in_range_update
BEFORE UPDATE OF document_id, start_index, end_index ON annotation
WHEN NEW.end_index > (SELECT content_length FROM document WHERE id = NEW.document_id)
BEGIN
    SELECT RAISE(ABORT, 'Rentang anotasi melewati panjang dokumen.');
END;
