-- M4 follow-up: category events in the research history, and researcher summaries for matrix cells.
-- 003 limited history_event.object_type with a CHECK, and SQLite cannot widen a CHECK in place.
-- The table is rebuilt with every row kept under its old id. Nothing else changes in 003.

PRAGMA legacy_alter_table = ON;

CREATE TABLE history_event_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    occurred_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f', 'now')),
    kind TEXT NOT NULL CHECK (length(kind) > 0),
    object_type TEXT NOT NULL CHECK (object_type IN ('project','code','coding','memo','annotation','case','document','category')),
    object_id INTEGER,
    object_label TEXT NOT NULL DEFAULT '',
    document_id INTEGER,
    code_id INTEGER,
    start_index INTEGER,
    end_index INTEGER,
    summary TEXT NOT NULL DEFAULT ''
);

INSERT INTO history_event_new
SELECT id, occurred_at, kind, object_type, object_id, object_label, document_id, code_id, start_index, end_index, summary
FROM history_event;

DROP TABLE history_event;
ALTER TABLE history_event_new RENAME TO history_event;

PRAGMA legacy_alter_table = OFF;

CREATE INDEX IF NOT EXISTS history_by_type ON history_event (object_type, id);
CREATE INDEX IF NOT EXISTS history_by_document ON history_event (document_id, id);
CREATE INDEX IF NOT EXISTS history_by_code ON history_event (code_id, id);

CREATE TRIGGER IF NOT EXISTS history_no_update
BEFORE UPDATE ON history_event
BEGIN
    SELECT RAISE(ABORT, 'Riwayat tidak boleh diubah.');
END;

CREATE TRIGGER IF NOT EXISTS history_no_delete
BEFORE DELETE ON history_event
BEGIN
    SELECT RAISE(ABORT, 'Riwayat tidak boleh dihapus.');
END;

CREATE TRIGGER IF NOT EXISTS history_category_create
AFTER INSERT ON category
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('category.create', 'category', NEW.id, NEW.name,
            CASE WHEN NEW.parent_id IS NULL THEN 'Kategori dibuat.' ELSE 'Subkategori dibuat.' END);
END;

CREATE TRIGGER IF NOT EXISTS history_category_update
AFTER UPDATE OF name, description, parent_id ON category
WHEN NEW.name IS NOT OLD.name OR NEW.description IS NOT OLD.description OR NEW.parent_id IS NOT OLD.parent_id
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('category.update', 'category', NEW.id, NEW.name,
        trim(
            CASE WHEN NEW.name IS NOT OLD.name THEN 'Nama diubah dari "' || OLD.name || '" menjadi "' || NEW.name || '". ' ELSE '' END ||
            CASE WHEN NEW.parent_id IS NOT OLD.parent_id THEN 'Induk kategori dipindahkan. ' ELSE '' END ||
            CASE WHEN NEW.description IS NOT OLD.description THEN 'Deskripsi diubah. ' ELSE '' END
        ));
END;

CREATE TRIGGER IF NOT EXISTS history_category_delete
BEFORE DELETE ON category
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('category.delete', 'category', OLD.id, OLD.name,
            'Kategori dihapus dengan ' ||
            (SELECT count(*) FROM category_case WHERE category_id = OLD.id) || ' kasus dan ' ||
            (SELECT count(*) FROM category_document WHERE category_id = OLD.id) || ' dokumen di dalamnya.');
END;

CREATE TRIGGER IF NOT EXISTS history_category_case_add
AFTER INSERT ON category_case
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('category.assign', 'category', NEW.category_id,
            ifnull((SELECT name FROM category WHERE id = NEW.category_id), ''),
            'Kasus "' || ifnull((SELECT name FROM research_case WHERE id = NEW.case_id), '') || '" dimasukkan ke kategori.');
END;

-- A cascade from a deleted category or case is already covered by that object's own event.
CREATE TRIGGER IF NOT EXISTS history_category_case_remove
BEFORE DELETE ON category_case
WHEN EXISTS (SELECT 1 FROM category WHERE id = OLD.category_id)
 AND EXISTS (SELECT 1 FROM research_case WHERE id = OLD.case_id)
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('category.unassign', 'category', OLD.category_id,
            (SELECT name FROM category WHERE id = OLD.category_id),
            'Kasus "' || (SELECT name FROM research_case WHERE id = OLD.case_id) || '" dikeluarkan dari kategori.');
END;

CREATE TRIGGER IF NOT EXISTS history_category_document_add
AFTER INSERT ON category_document
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, summary)
    VALUES ('category.assign', 'category', NEW.category_id,
            ifnull((SELECT name FROM category WHERE id = NEW.category_id), ''), NEW.document_id,
            'Dokumen "' || ifnull((SELECT name FROM document WHERE id = NEW.document_id), '') || '" dimasukkan ke kategori.');
END;

CREATE TRIGGER IF NOT EXISTS history_category_document_remove
BEFORE DELETE ON category_document
WHEN EXISTS (SELECT 1 FROM category WHERE id = OLD.category_id)
 AND EXISTS (SELECT 1 FROM document WHERE id = OLD.document_id)
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, summary)
    VALUES ('category.unassign', 'category', OLD.category_id,
            (SELECT name FROM category WHERE id = OLD.category_id), OLD.document_id,
            'Dokumen "' || (SELECT name FROM document WHERE id = OLD.document_id) || '" dikeluarkan dari kategori.');
END;

-- Researcher-written summary of one Framework Matrix cell. It sits beside the excerpts and
-- never replaces them. Only real cases have cells with summaries, so case_id is required.
CREATE TABLE IF NOT EXISTS framework_summary (
    case_id INTEGER NOT NULL REFERENCES research_case(id) ON DELETE CASCADE,
    code_id INTEGER NOT NULL REFERENCES code(id) ON DELETE CASCADE,
    body TEXT NOT NULL CHECK (length(trim(body)) > 0),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (case_id, code_id)
);

CREATE INDEX IF NOT EXISTS framework_summary_by_code ON framework_summary (code_id);

-- The summary text stays out of the history, as with memo bodies.
CREATE TRIGGER IF NOT EXISTS history_summary_set
AFTER INSERT ON framework_summary
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, code_id, summary)
    VALUES ('case.summary', 'case', NEW.case_id,
            ifnull((SELECT name FROM research_case WHERE id = NEW.case_id), ''), NEW.code_id,
            'Ringkasan sel ditulis untuk kode "' || ifnull((SELECT name FROM code WHERE id = NEW.code_id), '') || '".');
END;

CREATE TRIGGER IF NOT EXISTS history_summary_change
AFTER UPDATE OF body ON framework_summary
WHEN NEW.body IS NOT OLD.body
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, code_id, summary)
    VALUES ('case.summary', 'case', NEW.case_id,
            ifnull((SELECT name FROM research_case WHERE id = NEW.case_id), ''), NEW.code_id,
            'Ringkasan sel diubah untuk kode "' || ifnull((SELECT name FROM code WHERE id = NEW.code_id), '') || '".');
END;

CREATE TRIGGER IF NOT EXISTS history_summary_remove
BEFORE DELETE ON framework_summary
WHEN EXISTS (SELECT 1 FROM research_case WHERE id = OLD.case_id)
 AND EXISTS (SELECT 1 FROM code WHERE id = OLD.code_id)
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, code_id, summary)
    VALUES ('case.summary', 'case', OLD.case_id,
            (SELECT name FROM research_case WHERE id = OLD.case_id), OLD.code_id,
            'Ringkasan sel dihapus untuk kode "' || (SELECT name FROM code WHERE id = OLD.code_id) || '".');
END;

PRAGMA user_version = 5;
