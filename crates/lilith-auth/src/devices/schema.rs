//! The additive devices migration: which passkey started each session, and the
//! cross-device add links.
//!
//! Runs after the rbac, webauthn and session migrations. Nothing is ever deleted:
//! links are reserved (`claimed_ms`) then marked used (`used_ms`); a removed passkey is revoked (`passkeys.revoked_at`)
//! and its sessions get `revoked_ms`. Only a tagged SHA-256 of a link token is stored.

use lilith_store::migrate::Migration;

/// Migration owner id for the devices tables.
pub const PLUGIN: &str = "auth-devices";

const V1: &str = "CREATE TABLE IF NOT EXISTS device_sessions (
    session_id TEXT PRIMARY KEY NOT NULL REFERENCES sessions (id),
    passkey_id TEXT NOT NULL REFERENCES passkeys (id),
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS device_sessions_passkey ON device_sessions (passkey_id);
CREATE TABLE IF NOT EXISTS device_add_links (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id),
    created_by TEXT NOT NULL REFERENCES users (id),
    token_hash BLOB NOT NULL UNIQUE,
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    used_ms INTEGER,
    challenge_id TEXT UNIQUE
);";

/// W3-02b1: a redeem reserves a link (`claimed_ms`, bound to `challenge_id`) and only a
/// successful finish spends it (`used_ms`). `created_session` is the session that
/// minted it; the new passkey's `established_by`. NULL on legacy rows.
const V2: &str = "ALTER TABLE device_add_links ADD COLUMN claimed_ms INTEGER;
ALTER TABLE device_add_links ADD COLUMN created_session TEXT;";

/// The devices migrations, in order (additive only). Run after `session::migrations()`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![
        Migration::new(PLUGIN, 1, V1)?,
        Migration::new(PLUGIN, 2, V2)?,
    ])
}
