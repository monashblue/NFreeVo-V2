CREATE TABLE IF NOT EXISTS research_case (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE UNIQUE INDEX IF NOT EXISTS research_case_name
ON research_case (name COLLATE NOCASE);

-- A document belongs to at most one case.
CREATE TABLE IF NOT EXISTS case_document (
    document_id INTEGER PRIMARY KEY REFERENCES document(id) ON DELETE CASCADE,
    case_id INTEGER NOT NULL REFERENCES research_case(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS case_document_by_case ON case_document (case_id);

CREATE TABLE IF NOT EXISTS attribute (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0)
);

CREATE UNIQUE INDEX IF NOT EXISTS attribute_name ON attribute (name COLLATE NOCASE);

CREATE TABLE IF NOT EXISTS case_attribute (
    case_id INTEGER NOT NULL REFERENCES research_case(id) ON DELETE CASCADE,
    attribute_id INTEGER NOT NULL REFERENCES attribute(id) ON DELETE CASCADE,
    value TEXT NOT NULL,
    PRIMARY KEY (case_id, attribute_id)
);

PRAGMA user_version = 2;
