-- Roadmap v1. Additive only (no DROP, RENAME or unscoped DELETE); every table,
-- index and trigger starts with "roadmap_". Later changes go in new numbered files.
-- Items: one per card file (source 'card', key = card id) or feature request
-- (source 'request', key = request id). Visibility defaults to private.
CREATE TABLE IF NOT EXISTS roadmap_items (
    id TEXT PRIMARY KEY,
    source TEXT NOT NULL CHECK (source IN ('card', 'request')),
    source_key TEXT NOT NULL,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'later'
        CHECK (status IN ('now', 'next', 'later', 'done', 'archived')),
    visibility TEXT NOT NULL DEFAULT 'private' CHECK (visibility IN ('private', 'public')),
    tags TEXT NOT NULL DEFAULT '',
    updated_at INTEGER NOT NULL,
    UNIQUE (source, source_key)
);
CREATE INDEX IF NOT EXISTS roadmap_items_status ON roadmap_items (visibility, status);
-- Feature requests (R11 intake wires later). Never deleted.
CREATE TABLE IF NOT EXISTS roadmap_requests (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    body TEXT NOT NULL DEFAULT '',
    member_id TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
-- One vote per member account per item (primary key refuses duplicates).
CREATE TABLE IF NOT EXISTS roadmap_votes (
    item_id TEXT NOT NULL REFERENCES roadmap_items (id),
    member_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (item_id, member_id)
);
-- Switches (key -> value); no row = default (voting off).
CREATE TABLE IF NOT EXISTS roadmap_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
