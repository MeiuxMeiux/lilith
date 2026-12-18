-- Content v2 (C6-02): revision history. Additive only. Append-only by API: the plugin
-- has no statement that updates or removes a revision; restore appends a new one.
-- body is the JSON array of blocks; restored_from names the revision it copied.
CREATE TABLE IF NOT EXISTS content_revisions (
    node_id TEXT NOT NULL,
    rev INTEGER NOT NULL CHECK (rev >= 1),
    body TEXT NOT NULL,
    author TEXT NOT NULL DEFAULT '',
    restored_from INTEGER,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (node_id, rev)
);
