-- Nocturne Notes v1. Additive only (no DROP, RENAME or unscoped DELETE); every table,
-- index and trigger starts with "nocturne_notes_". Later changes go in new numbered files.
CREATE TABLE IF NOT EXISTS nocturne_notes_items (
    id INTEGER PRIMARY KEY,
    body TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS nocturne_notes_items_body ON nocturne_notes_items (body);
