-- M5: saved query definitions. Only the definition is stored, never its results.
-- Codes are referenced by id, so a renamed code keeps working and a deleted code
-- makes the query report which code is missing instead of returning a partial result.
CREATE TABLE IF NOT EXISTS saved_query (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (length(trim(name)) > 0),
    description TEXT NOT NULL DEFAULT '',
    definition TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE UNIQUE INDEX IF NOT EXISTS saved_query_name ON saved_query (name COLLATE NOCASE);

PRAGMA user_version = 6;
