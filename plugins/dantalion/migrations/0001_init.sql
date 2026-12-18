-- Dantalion v1. Additive only (no DROP, RENAME or unscoped DELETE); every table, index
-- and trigger starts with "dantalion_". Later changes go in new numbered files.
-- Watch list: one row per community. Removing a watch pauses it; rows are kept.
CREATE TABLE IF NOT EXISTS dantalion_watches (
    community TEXT PRIMARY KEY,
    since INTEGER NOT NULL,
    source TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    paused INTEGER NOT NULL DEFAULT 0,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
-- One backfill cursor per (community, kind). A pass walks newest to oldest: `before`
-- (exclusive, NULL = newest) moves down page by page until `floor`; `top` is the newest
-- seen this pass and becomes `head` when the pass ends. Saved in the page's transaction.
CREATE TABLE IF NOT EXISTS dantalion_cursors (
    community TEXT NOT NULL REFERENCES dantalion_watches (community),
    kind TEXT NOT NULL CHECK (kind IN ('post', 'comment')),
    before INTEGER,
    floor INTEGER NOT NULL,
    top INTEGER,
    head INTEGER,
    done_at INTEGER,
    retry_at INTEGER NOT NULL DEFAULT 0,
    failures INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NOT NULL DEFAULT '',
    pages INTEGER NOT NULL DEFAULT 0,
    items INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (community, kind)
);
-- Polite throttle: when each source was last asked (ms), kept across restarts.
CREATE TABLE IF NOT EXISTS dantalion_throttle (
    source TEXT PRIMARY KEY,
    last_at INTEGER NOT NULL
);
-- Posts and comments. `seq` is the stable FTS rowid; `id` is the source's id.
-- `author_hash` is SHA-256 hex of the lower-cased name; the name itself is never kept.
CREATE TABLE IF NOT EXISTS dantalion_items (
    seq INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('post', 'comment')),
    community TEXT NOT NULL,
    thread_id TEXT,
    parent_id TEXT,
    author_hash TEXT,
    title TEXT NOT NULL DEFAULT '',
    body TEXT NOT NULL DEFAULT '',
    score INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    fetched_at INTEGER NOT NULL,
    source TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS dantalion_items_community ON dantalion_items (community, created_at);
CREATE INDEX IF NOT EXISTS dantalion_items_thread ON dantalion_items (thread_id, created_at);
-- Full text over title + body, external content kept in step by triggers.
CREATE VIRTUAL TABLE IF NOT EXISTS dantalion_fts USING fts5(title, body,
    content = 'dantalion_items', content_rowid = 'seq',
    tokenize = 'unicode61 remove_diacritics 2');
CREATE TRIGGER IF NOT EXISTS dantalion_items_ai AFTER INSERT ON dantalion_items BEGIN
    INSERT INTO dantalion_fts (rowid, title, body) VALUES (new.seq, new.title, new.body);
END;
CREATE TRIGGER IF NOT EXISTS dantalion_items_au AFTER UPDATE OF title, body ON dantalion_items BEGIN
    INSERT INTO dantalion_fts (dantalion_fts, rowid, title, body)
        VALUES ('delete', old.seq, old.title, old.body);
    INSERT INTO dantalion_fts (rowid, title, body) VALUES (new.seq, new.title, new.body);
END
