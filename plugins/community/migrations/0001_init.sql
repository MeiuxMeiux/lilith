-- Community v1 (N7-01 comments). Additive only (no DROP, RENAME or unscoped DELETE);
-- every table and index starts with "community_". Later changes go in new numbered files.
-- No foreign key into content: node_id is checked through the host's content port.
-- Comments are never deleted: soft delete scrubs body/mentions by UPDATE (tombstone).
CREATE TABLE IF NOT EXISTS community_comments (
    id TEXT PRIMARY KEY,
    node_id TEXT NOT NULL,
    parent_id TEXT REFERENCES community_comments (id),
    depth INTEGER NOT NULL CHECK (depth >= 1),
    author_id TEXT NOT NULL,
    body TEXT NOT NULL,
    mentions TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'visible' CHECK (status IN ('visible', 'held')),
    created_at INTEGER NOT NULL,
    edited_at INTEGER,
    deleted_at INTEGER
);
CREATE INDEX IF NOT EXISTS community_comments_node ON community_comments (node_id);
CREATE INDEX IF NOT EXISTS community_comments_parent ON community_comments (parent_id);
-- Append-only edit history: the body as it was before each edit.
CREATE TABLE IF NOT EXISTS community_revisions (
    comment_id TEXT NOT NULL REFERENCES community_comments (id),
    rev INTEGER NOT NULL,
    body TEXT NOT NULL,
    mentions TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (comment_id, rev)
);
-- Per-node switches (comments on/off); NULL value = inherit from the nearest ancestor.
CREATE TABLE IF NOT EXISTS community_node_settings (
    node_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (node_id, key)
);
-- Plugin-wide config (depth limit, edit window); no row = default.
CREATE TABLE IF NOT EXISTS community_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
