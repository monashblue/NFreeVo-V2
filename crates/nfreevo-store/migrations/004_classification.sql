-- Classification (M3): categories are separate from thematic codes.
-- A category may have one parent. Cases and documents can sit in many categories.
CREATE TABLE IF NOT EXISTS category (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NOT NULL DEFAULT '',
    parent_id INTEGER REFERENCES category(id) ON DELETE RESTRICT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- A name is unique among siblings, ignoring case.
CREATE UNIQUE INDEX IF NOT EXISTS category_sibling_name
ON category (ifnull(parent_id, 0), name COLLATE NOCASE);

CREATE INDEX IF NOT EXISTS category_by_parent ON category (parent_id);

CREATE TABLE IF NOT EXISTS category_case (
    category_id INTEGER NOT NULL REFERENCES category(id) ON DELETE CASCADE,
    case_id INTEGER NOT NULL REFERENCES research_case(id) ON DELETE CASCADE,
    PRIMARY KEY (category_id, case_id)
);

CREATE INDEX IF NOT EXISTS category_case_by_case ON category_case (case_id);

CREATE TABLE IF NOT EXISTS category_document (
    category_id INTEGER NOT NULL REFERENCES category(id) ON DELETE CASCADE,
    document_id INTEGER NOT NULL REFERENCES document(id) ON DELETE CASCADE,
    PRIMARY KEY (category_id, document_id)
);

CREATE INDEX IF NOT EXISTS category_document_by_document ON category_document (document_id);

-- Last line of defence against hierarchy cycles; the Rust code reports a friendlier message first.
CREATE TRIGGER IF NOT EXISTS category_no_cycle_insert
BEFORE INSERT ON category
WHEN NEW.parent_id IS NOT NULL AND NEW.id IS NOT NULL AND NEW.parent_id = NEW.id
BEGIN
    SELECT RAISE(ABORT, 'Kategori tidak boleh menjadi induk dirinya sendiri.');
END;

CREATE TRIGGER IF NOT EXISTS category_no_cycle_update
BEFORE UPDATE OF parent_id ON category
WHEN NEW.parent_id IS NOT NULL AND (
    NEW.parent_id = NEW.id OR EXISTS (
        WITH RECURSIVE up(id) AS (
            SELECT NEW.parent_id
            UNION
            SELECT c.parent_id FROM category c JOIN up ON c.id = up.id WHERE c.parent_id IS NOT NULL
        )
        SELECT 1 FROM up WHERE id = NEW.id
    )
)
BEGIN
    SELECT RAISE(ABORT, 'Perubahan hierarki akan membentuk siklus.');
END;

PRAGMA user_version = 4;
