-- Mail v5 (M8-05a): broadcast drafts for the admin API. Additive only; names start "mail_".
-- A draft targets one list; send enqueues one outbox row per recipient (idem key
-- "bcast:<id>:<sub>") and moves status draft -> queued. Rows are never deleted.
CREATE TABLE IF NOT EXISTS mail_broadcasts (
    id INTEGER PRIMARY KEY,
    list_slug TEXT NOT NULL,
    subject TEXT NOT NULL,
    text_body TEXT NOT NULL,
    html_body TEXT,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'queued')),
    created_by TEXT NOT NULL,
    queued_by TEXT,
    queued_count INTEGER,
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS mail_broadcasts_status ON mail_broadcasts (status, id);
CREATE TRIGGER IF NOT EXISTS mail_broadcasts_keep BEFORE DELETE ON mail_broadcasts
BEGIN SELECT RAISE(ABORT, 'mail broadcasts are never deleted') WHERE OLD.id IS NOT NULL; END;
