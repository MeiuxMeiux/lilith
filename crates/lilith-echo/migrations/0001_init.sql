-- Echo v1. Additive only; every table and index starts with "echo_".
-- Share tokens: only the SHA-256 of the token is stored. Revoke sets revoked_at
-- (rows are never deleted); expired or revoked tokens resolve to nothing.
CREATE TABLE IF NOT EXISTS echo_shares (
    id TEXT PRIMARY KEY,
    token_hash TEXT NOT NULL UNIQUE,
    target TEXT NOT NULL,
    created_by TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    revoked_at INTEGER
);
CREATE INDEX IF NOT EXISTS echo_shares_by ON echo_shares (created_by, created_at);
