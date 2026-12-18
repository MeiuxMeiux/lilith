-- Calendar v1 (DS-15). Additive only.
-- Entries the ics-out feed publishes. Removing one cancels it (STATUS:CANCELLED with a
-- higher SEQUENCE) so subscribed apps drop it; rows are never deleted.
CREATE TABLE IF NOT EXISTS calendar_entries (
    uid TEXT PRIMARY KEY,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL CHECK (end_ms > start_ms),
    summary TEXT NOT NULL,
    place TEXT NOT NULL DEFAULT '',
    contact TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'confirmed' CHECK (status IN ('confirmed', 'cancelled')),
    seq INTEGER NOT NULL DEFAULT 0,
    updated_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS calendar_entries_end ON calendar_entries (end_ms);
-- Feed tokens: only the SHA-256 hex is kept; rotate revokes every live one.
CREATE TABLE IF NOT EXISTS calendar_feed_tokens (
    hash TEXT PRIMARY KEY,
    created_ms INTEGER NOT NULL,
    revoked_ms INTEGER
);
-- Import sources: the address is sealed by the host vault (never stored plain).
CREATE TABLE IF NOT EXISTS calendar_sources (
    id TEXT PRIMARY KEY,
    url_sealed BLOB,
    updated_ms INTEGER NOT NULL
);
-- Busy blocks per source and sync generation: start and end only, nothing else.
CREATE TABLE IF NOT EXISTS calendar_busy (
    source TEXT NOT NULL,
    gen INTEGER NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL CHECK (end_ms > start_ms)
);
CREATE INDEX IF NOT EXISTS calendar_busy_gen ON calendar_busy (source, gen, start_ms);
-- Sync state per source: the admin banner reads it; it never gates a decision.
CREATE TABLE IF NOT EXISTS calendar_sync (
    source TEXT PRIMARY KEY,
    last_try_ms INTEGER NOT NULL DEFAULT 0,
    last_good_ms INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NOT NULL DEFAULT '',
    gen INTEGER NOT NULL DEFAULT 0,
    count INTEGER NOT NULL DEFAULT 0
);
