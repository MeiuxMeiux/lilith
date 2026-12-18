-- Curtain v1. Additive only; every table and index starts with "curtain_".
-- The switch is append-only history: the newest row is the current state (no row = off).
CREATE TABLE IF NOT EXISTS curtain_switch (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    is_on INTEGER NOT NULL CHECK (is_on IN (0, 1)),
    teaser TEXT NOT NULL,
    actor TEXT NOT NULL,
    at INTEGER NOT NULL
);
-- Preview links: only the SHA-256 hex of the token is kept. Revoked rows stay.
CREATE TABLE IF NOT EXISTS curtain_links (
    id TEXT PRIMARY KEY,
    token_hash TEXT NOT NULL UNIQUE,
    label TEXT NOT NULL,
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    revoked_at INTEGER,
    last_used_at INTEGER,
    uses INTEGER NOT NULL DEFAULT 0
);
