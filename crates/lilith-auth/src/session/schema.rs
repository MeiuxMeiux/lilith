//! The additive session migration: one row per signed-in device.
//!
//! Runs after the RBAC migration (`users` must exist). Rows are never deleted: a
//! rotation replaces `token_hash` (the old token stops matching), sign-out and revoke
//! set `revoked_ms`. Since v2 the replaced token hash is kept for a short grace
//! (`prev_token_hash`, `prev_until_ms`). Only a SHA-256 of the token is stored, never the token itself.

use lilith_store::migrate::Migration;

/// Migration owner id for the session table.
pub const PLUGIN: &str = "auth-session";

const V1: &str = "CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id),
    token_hash BLOB NOT NULL UNIQUE,
    privilege TEXT NOT NULL,
    label TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    rotated_ms INTEGER NOT NULL,
    last_seen_ms INTEGER NOT NULL,
    step_up_ms INTEGER,
    revoked_ms INTEGER,
    revoked_by TEXT REFERENCES users (id)
);
CREATE INDEX IF NOT EXISTS sessions_user_live ON sessions (user_id) WHERE revoked_ms IS NULL;";

/// SEC-A12: the token a rotation replaced keeps matching until `prev_until_ms` (grace).
const V2: &str = "ALTER TABLE sessions ADD COLUMN prev_token_hash BLOB;
ALTER TABLE sessions ADD COLUMN prev_until_ms INTEGER;
CREATE INDEX IF NOT EXISTS sessions_prev ON sessions (prev_token_hash)
    WHERE prev_token_hash IS NOT NULL;";

/// The session migrations, in order (additive only). Run after `rbac::migrations()`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![
        Migration::new(PLUGIN, 1, V1)?,
        Migration::new(PLUGIN, 2, V2)?,
    ])
}
