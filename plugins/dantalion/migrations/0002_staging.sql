-- Dantalion v2 (W7-03). Additive only. Agent ingest lands here, never in
-- dantalion_items: a person or a rule promotes (or rejects) each row. `payload` is the
-- schema-checked item as JSON with `author_hash` in place of any name. Rows are kept.
CREATE TABLE IF NOT EXISTS dantalion_staging (
    seq INTEGER PRIMARY KEY,
    item_id TEXT NOT NULL,
    staged_by TEXT NOT NULL,
    payload TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'staged' CHECK (status IN ('staged', 'promoted', 'rejected')),
    reason TEXT NOT NULL DEFAULT '',
    staged_at INTEGER NOT NULL,
    decided_at INTEGER,
    decided_by TEXT
);
CREATE INDEX IF NOT EXISTS dantalion_staging_status ON dantalion_staging (status, seq);
