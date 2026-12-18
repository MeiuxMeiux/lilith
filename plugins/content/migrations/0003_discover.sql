-- Content v3 (C6-06): discover. Additive only. The FTS5 tables content_fts_<n> are
-- created by the plugin (sync/rebuild), never dropped; this row names the live one.
CREATE TABLE IF NOT EXISTS content_fts_ptr (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    version INTEGER NOT NULL CHECK (version >= 1),
    swapped_at INTEGER NOT NULL
);
-- Tags on nodes; untag sets active = 0 (rows are never removed).
CREATE TABLE IF NOT EXISTS content_tags (
    node_id TEXT NOT NULL,
    tag_key TEXT NOT NULL,
    tag TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (node_id, tag_key)
);
CREATE INDEX IF NOT EXISTS content_tags_key ON content_tags (tag_key, active);
