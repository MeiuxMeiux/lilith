-- Content v1. Additive only (no DROP, RENAME or unscoped DELETE); every table and
-- index starts with "content_". Later changes go in new numbered files.
-- parent_id '' = root. slug_key is the case-folded slug (unique per parent).
CREATE TABLE IF NOT EXISTS content_nodes (
    id TEXT PRIMARY KEY NOT NULL,
    parent_id TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL CHECK (kind IN ('area', 'page', 'section', 'post')),
    slug TEXT NOT NULL,
    slug_key TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    position INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'scheduled', 'published', 'archived')),
    publish_at INTEGER,
    published_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS content_nodes_slug ON content_nodes (parent_id, slug_key);
CREATE INDEX IF NOT EXISTS content_nodes_order ON content_nodes (parent_id, position);
CREATE INDEX IF NOT EXISTS content_nodes_due ON content_nodes (status, publish_at);
-- Per-node settings; value NULL = inherit from the nearest ancestor that sets it.
CREATE TABLE IF NOT EXISTS content_settings (
    node_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (node_id, key)
);
