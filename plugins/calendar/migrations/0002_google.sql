-- Calendar v2 (DS-16): the google provider. Additive only.
-- The one connection: the vault NAME of the refresh token (never the token), the chosen
-- calendar and whether the OAuth client is in testing (refresh tokens lapse in 7 days).
CREATE TABLE IF NOT EXISTS calendar_google (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    client_id TEXT NOT NULL DEFAULT '',
    refresh_name TEXT NOT NULL DEFAULT '',
    calendar_id TEXT NOT NULL DEFAULT '',
    testing INTEGER NOT NULL DEFAULT 0,
    connected_ms INTEGER NOT NULL DEFAULT 0,
    access_until_ms INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NOT NULL DEFAULT '',
    updated_ms INTEGER NOT NULL DEFAULT 0
);
-- OAuth starts: state kept as SHA-256 hex, PKCE verifier single use, 10 minute life.
CREATE TABLE IF NOT EXISTS calendar_google_pending (
    state_hash TEXT PRIMARY KEY,
    verifier TEXT NOT NULL,
    redirect TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    used_ms INTEGER
);
-- One remote event per booked entry. `maybe` is set BEFORE a write so a lost answer is
-- cleaned up by reconcile; `deleted` rows are kept (never removed).
CREATE TABLE IF NOT EXISTS calendar_google_events (
    uid TEXT PRIMARY KEY,
    event_id TEXT NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL CHECK (end_ms > start_ms),
    state TEXT NOT NULL CHECK (state IN ('maybe', 'synced', 'deleted')),
    error TEXT NOT NULL DEFAULT '',
    updated_ms INTEGER NOT NULL
);
