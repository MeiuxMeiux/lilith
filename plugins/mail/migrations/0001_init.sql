-- Mail v1. Additive only (no DROP, RENAME or unscoped DELETE); every table,
-- index and trigger starts with "mail_". Later changes go in new numbered files.
-- Outbox rows are never deleted: status moves queued -> sending -> sent|failed|held.
CREATE TABLE IF NOT EXISTS mail_outbox (
    id INTEGER PRIMARY KEY,
    idem_key TEXT NOT NULL UNIQUE,
    stream TEXT NOT NULL CHECK (stream IN ('transactional', 'broadcast')),
    to_addr TEXT NOT NULL,
    from_addr TEXT NOT NULL,
    subject TEXT NOT NULL,
    text_body TEXT NOT NULL,
    html_body TEXT,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'sending', 'sent', 'failed', 'held')),
    attempts INTEGER NOT NULL DEFAULT 0,
    provider_id TEXT,
    last_error TEXT,
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL,
    sent_ms INTEGER
);
CREATE INDEX IF NOT EXISTS mail_outbox_status ON mail_outbox (status, id);
CREATE INDEX IF NOT EXISTS mail_outbox_sent ON mail_outbox (sent_ms);
CREATE TRIGGER IF NOT EXISTS mail_outbox_keep BEFORE DELETE ON mail_outbox
BEGIN SELECT RAISE(ABORT, 'mail outbox rows are never deleted') WHERE OLD.id IS NOT NULL; END;
-- Settings read live on every send (kill_switch = 'on' stops the drain).
CREATE TABLE IF NOT EXISTS mail_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_ms INTEGER NOT NULL
);
