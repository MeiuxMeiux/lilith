//! The additive agent-token migration. Runs after the rbac migration.
//!
//! Only the lookup prefix (public) and a tagged SHA-256 of the full token are stored.
//! Nothing is deleted: revoke sets `revoked_ms`, expiry is judged at use time.

use lilith_store::migrate::Migration;

/// Migration owner id for the agent-token table.
pub const PLUGIN: &str = "auth-agent";

const V1: &str = "CREATE TABLE IF NOT EXISTS agent_tokens (
    id TEXT PRIMARY KEY NOT NULL,
    prefix TEXT NOT NULL UNIQUE,
    token_hash BLOB NOT NULL,
    label TEXT NOT NULL,
    scopes TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users (id),
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    last_used_ms INTEGER,
    last_audit_ms INTEGER,
    revoked_ms INTEGER,
    revoked_by TEXT REFERENCES users (id)
);";

/// The agent-token migrations, in order (additive only). Run after `rbac::migrations()`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![Migration::new(PLUGIN, 1, V1)?])
}
