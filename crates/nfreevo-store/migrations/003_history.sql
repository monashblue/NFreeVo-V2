-- Research history: an append-only log of what changed in the project.
-- Rows keep ids and labels but have no foreign keys, so an event outlives the
-- object it describes. Document text, memo bodies, and annotation bodies are
-- never copied here.
CREATE TABLE IF NOT EXISTS history_event (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    occurred_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%d %H:%M:%f', 'now')),
    kind TEXT NOT NULL CHECK (length(kind) > 0),
    object_type TEXT NOT NULL CHECK (object_type IN ('project','code','coding','memo','annotation','case','document')),
    object_id INTEGER,
    object_label TEXT NOT NULL DEFAULT '',
    document_id INTEGER,
    code_id INTEGER,
    start_index INTEGER,
    end_index INTEGER,
    summary TEXT NOT NULL DEFAULT ''
);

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

-- Every event below is written by a trigger, so it commits or rolls back in the
-- same statement as the change it records. Coding events are written by the
-- store because a coding edit rewrites rows and needs one event per operation.

CREATE TRIGGER IF NOT EXISTS history_code_create
AFTER INSERT ON code
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, code_id, summary)
    VALUES ('code.create', 'code', NEW.id, NEW.name, NEW.id,
            CASE WHEN NEW.parent_id IS NULL THEN 'Kode dibuat.' ELSE 'Subkode dibuat.' END);
END;

CREATE TRIGGER IF NOT EXISTS history_code_update
AFTER UPDATE OF name, description, color, parent_id ON code
WHEN NEW.name IS NOT OLD.name OR NEW.description IS NOT OLD.description
  OR NEW.color IS NOT OLD.color OR NEW.parent_id IS NOT OLD.parent_id
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, code_id, summary)
    VALUES ('code.update', 'code', NEW.id, NEW.name, NEW.id,
        trim(
            CASE WHEN NEW.name IS NOT OLD.name THEN 'Nama diubah dari "' || OLD.name || '" menjadi "' || NEW.name || '". ' ELSE '' END ||
            CASE WHEN NEW.color IS NOT OLD.color THEN 'Warna diubah dari ' || OLD.color || ' menjadi ' || NEW.color || '. ' ELSE '' END ||
            CASE WHEN NEW.parent_id IS NOT OLD.parent_id THEN 'Induk kode dipindahkan. ' ELSE '' END ||
            CASE WHEN NEW.description IS NOT OLD.description THEN 'Deskripsi diubah. ' ELSE '' END
        ));
END;

CREATE TRIGGER IF NOT EXISTS history_code_delete
BEFORE DELETE ON code
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, code_id, summary)
    VALUES ('code.delete', 'code', OLD.id, OLD.name, OLD.id,
            'Kode dihapus bersama ' ||
            (SELECT count(*) FROM coding WHERE code_id = OLD.id) || ' rentang coding.');
END;

CREATE TRIGGER IF NOT EXISTS history_memo_create
AFTER INSERT ON memo
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, code_id, summary)
    VALUES ('memo.create', 'memo', NEW.id, NEW.title, NEW.document_id, NEW.code_id, 'Memo dibuat.');
END;

CREATE TRIGGER IF NOT EXISTS history_memo_update
AFTER UPDATE OF title, body, document_id, code_id ON memo
WHEN NEW.title IS NOT OLD.title OR NEW.body IS NOT OLD.body
  OR NEW.document_id IS NOT OLD.document_id OR NEW.code_id IS NOT OLD.code_id
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, code_id, summary)
    VALUES ('memo.update', 'memo', NEW.id, NEW.title, NEW.document_id, NEW.code_id,
        trim(
            CASE WHEN NEW.title IS NOT OLD.title THEN 'Judul diubah dari "' || OLD.title || '" menjadi "' || NEW.title || '". ' ELSE '' END ||
            CASE WHEN NEW.body IS NOT OLD.body THEN 'Isi memo diubah. ' ELSE '' END ||
            CASE WHEN NEW.document_id IS NOT OLD.document_id OR NEW.code_id IS NOT OLD.code_id THEN 'Keterkaitan memo diubah. ' ELSE '' END
        ));
END;

CREATE TRIGGER IF NOT EXISTS history_memo_delete
BEFORE DELETE ON memo
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, code_id, summary)
    VALUES ('memo.delete', 'memo', OLD.id, OLD.title, OLD.document_id, OLD.code_id, 'Memo dihapus.');
END;

CREATE TRIGGER IF NOT EXISTS history_annotation_create
AFTER INSERT ON annotation
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, start_index, end_index, summary)
    VALUES ('annotation.create', 'annotation', NEW.id,
            (SELECT name FROM document WHERE id = NEW.document_id),
            NEW.document_id, NEW.start_index, NEW.end_index, 'Anotasi dibuat.');
END;

CREATE TRIGGER IF NOT EXISTS history_annotation_update
AFTER UPDATE OF body ON annotation
WHEN NEW.body IS NOT OLD.body
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, start_index, end_index, summary)
    VALUES ('annotation.update', 'annotation', NEW.id,
            (SELECT name FROM document WHERE id = NEW.document_id),
            NEW.document_id, NEW.start_index, NEW.end_index, 'Isi anotasi diubah.');
END;

-- A document that is going away takes its annotations with it; only the
-- document event is written then.
CREATE TRIGGER IF NOT EXISTS history_annotation_delete
BEFORE DELETE ON annotation
WHEN EXISTS (SELECT 1 FROM document WHERE id = OLD.document_id)
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, start_index, end_index, summary)
    VALUES ('annotation.delete', 'annotation', OLD.id,
            (SELECT name FROM document WHERE id = OLD.document_id),
            OLD.document_id, OLD.start_index, OLD.end_index, 'Anotasi dihapus.');
END;

CREATE TRIGGER IF NOT EXISTS history_case_create
AFTER INSERT ON research_case
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('case.create', 'case', NEW.id, NEW.name, 'Kasus dibuat.');
END;

CREATE TRIGGER IF NOT EXISTS history_case_update
AFTER UPDATE OF name, description ON research_case
WHEN NEW.name IS NOT OLD.name OR NEW.description IS NOT OLD.description
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('case.update', 'case', NEW.id, NEW.name,
        trim(
            CASE WHEN NEW.name IS NOT OLD.name THEN 'Nama diubah dari "' || OLD.name || '" menjadi "' || NEW.name || '". ' ELSE '' END ||
            CASE WHEN NEW.description IS NOT OLD.description THEN 'Deskripsi diubah. ' ELSE '' END
        ));
END;

CREATE TRIGGER IF NOT EXISTS history_case_delete
BEFORE DELETE ON research_case
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('case.delete', 'case', OLD.id, OLD.name, 'Kasus dihapus.');
END;

CREATE TRIGGER IF NOT EXISTS history_case_value_set
AFTER INSERT ON case_attribute
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('case.update', 'case', NEW.case_id,
            ifnull((SELECT name FROM research_case WHERE id = NEW.case_id), ''),
            'Nilai atribut "' || ifnull((SELECT name FROM attribute WHERE id = NEW.attribute_id), '') || '" ditetapkan.');
END;

CREATE TRIGGER IF NOT EXISTS history_case_value_change
AFTER UPDATE OF value ON case_attribute
WHEN NEW.value IS NOT OLD.value
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, summary)
    VALUES ('case.update', 'case', NEW.case_id,
            ifnull((SELECT name FROM research_case WHERE id = NEW.case_id), ''),
            'Nilai atribut "' || ifnull((SELECT name FROM attribute WHERE id = NEW.attribute_id), '') || '" diubah.');
END;

CREATE TRIGGER IF NOT EXISTS history_case_assign
AFTER INSERT ON case_document
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, summary)
    VALUES ('case.assign', 'case', NEW.case_id,
            ifnull((SELECT name FROM research_case WHERE id = NEW.case_id), ''),
            NEW.document_id,
            'Dokumen "' || ifnull((SELECT name FROM document WHERE id = NEW.document_id), '') || '" dimasukkan ke kasus.');
END;

CREATE TRIGGER IF NOT EXISTS history_case_unassign
BEFORE DELETE ON case_document
WHEN EXISTS (SELECT 1 FROM document WHERE id = OLD.document_id)
 AND EXISTS (SELECT 1 FROM research_case WHERE id = OLD.case_id)
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, summary)
    VALUES ('case.unassign', 'case', OLD.case_id,
            (SELECT name FROM research_case WHERE id = OLD.case_id),
            OLD.document_id,
            'Dokumen "' || (SELECT name FROM document WHERE id = OLD.document_id) || '" dikeluarkan dari kasus.');
END;

CREATE TRIGGER IF NOT EXISTS history_document_import
AFTER INSERT ON document
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, summary)
    VALUES ('document.import', 'document', NEW.id, NEW.name, NEW.id,
            'Dokumen diimpor dari "' || NEW.original_name || '" (' || NEW.source_format || ', ' ||
            NEW.content_length || ' karakter).');
END;

CREATE TRIGGER IF NOT EXISTS history_document_rename
AFTER UPDATE OF name ON document
WHEN NEW.name IS NOT OLD.name
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, summary)
    VALUES ('document.rename', 'document', NEW.id, NEW.name, NEW.id,
            'Nama diubah dari "' || OLD.name || '" menjadi "' || NEW.name || '".');
END;

CREATE TRIGGER IF NOT EXISTS history_document_delete
BEFORE DELETE ON document
BEGIN
    INSERT INTO history_event(kind, object_type, object_id, object_label, document_id, summary)
    VALUES ('document.delete', 'document', OLD.id, OLD.name, OLD.id,
            'Dokumen dihapus bersama ' ||
            (SELECT count(*) FROM coding WHERE document_id = OLD.id) || ' rentang coding dan ' ||
            (SELECT count(*) FROM annotation WHERE document_id = OLD.id) || ' anotasi.');
END;

INSERT INTO history_event(kind, object_type, summary)
SELECT 'history.start', 'project',
       'Pencatatan riwayat dimulai. Aktivitas sebelum titik ini tidak tercatat.'
WHERE NOT EXISTS (SELECT 1 FROM history_event WHERE kind = 'history.start');

PRAGMA user_version = 3;
