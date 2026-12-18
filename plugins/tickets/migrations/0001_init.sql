-- Tickets v1. Additive only (no DROP, RENAME or unscoped DELETE); every table,
-- index and trigger starts with "tickets_". Later changes go in new numbered files.
-- Nothing is ever deleted: spam is status 'wontfix' plus hidden = 1.
CREATE TABLE IF NOT EXISTS tickets_tickets (
    id TEXT PRIMARY KEY,
    number INTEGER NOT NULL UNIQUE,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('bug', 'question', 'idea')),
    status TEXT NOT NULL DEFAULT 'new'
        CHECK (status IN ('new', 'triaged', 'in_progress', 'resolved', 'wontfix')),
    hidden INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    reporter_kind TEXT NOT NULL CHECK (reporter_kind IN ('user', 'anon')),
    reporter TEXT NOT NULL,
    page_url TEXT,
    user_agent TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS tickets_tickets_status ON tickets_tickets (hidden, status);
CREATE INDEX IF NOT EXISTS tickets_tickets_reporter ON tickets_tickets (reporter_kind, reporter);
CREATE TABLE IF NOT EXISTS tickets_comments (
    id TEXT PRIMARY KEY,
    ticket_id TEXT NOT NULL REFERENCES tickets_tickets (id),
    author TEXT NOT NULL,
    body TEXT NOT NULL,
    internal INTEGER NOT NULL DEFAULT 0 CHECK (internal IN (0, 1)),
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS tickets_comments_ticket ON tickets_comments (ticket_id, created_at);
-- media_key is the lilith-media manifest key of the re-encoded original (never a URL).
CREATE TABLE IF NOT EXISTS tickets_attachments (
    id TEXT PRIMARY KEY,
    ticket_id TEXT NOT NULL REFERENCES tickets_tickets (id),
    media_key TEXT NOT NULL,
    mime TEXT NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    bytes INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS tickets_attachments_ticket ON tickets_attachments (ticket_id);
-- Append-only: code only ever INSERTs here (status, comment, attach, hide).
CREATE TABLE IF NOT EXISTS tickets_events (
    id INTEGER PRIMARY KEY,
    ticket_id TEXT NOT NULL REFERENCES tickets_tickets (id),
    kind TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT '',
    actor TEXT NOT NULL,
    at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS tickets_events_ticket ON tickets_events (ticket_id, id);
