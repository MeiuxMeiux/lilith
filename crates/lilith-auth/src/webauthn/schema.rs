//! The additive passkey migration: user handles, credentials, challenges.
//!
//! Runs after the RBAC migration (`users` must exist). Nothing is ever deleted:
//! passkeys are revoked (`revoked_at`, A2-03), challenges are marked consumed and
//! their state blanked.

use lilith_store::migrate::Migration;

/// Migration owner id for the passkey tables.
pub const PLUGIN: &str = "auth-webauthn";

const V1: &str = "CREATE TABLE IF NOT EXISTS passkey_handles (
    user_id TEXT PRIMARY KEY NOT NULL REFERENCES users (id),
    handle TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE IF NOT EXISTS passkeys (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id),
    label TEXT NOT NULL,
    credential_id BLOB NOT NULL UNIQUE,
    credential TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    last_used_at TEXT,
    revoked_at TEXT
);
CREATE INDEX IF NOT EXISTS passkeys_user_live ON passkeys (user_id) WHERE revoked_at IS NULL;
CREATE TABLE IF NOT EXISTS webauthn_challenges (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('register', 'sign_in')),
    user_id TEXT REFERENCES users (id),
    state TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    consumed_ms INTEGER
);";

/// W3-02b1: who established each passkey (session id, setup token id or
/// `recovery:<set id>`), carried from the challenge that started it. NULL = legacy.
/// `bound_to` names what a live register challenge reserves (a recovery code id): at
/// most one live (unconsumed, unexpired) challenge per value.
const V2: &str = "ALTER TABLE webauthn_challenges ADD COLUMN established_by TEXT;
ALTER TABLE webauthn_challenges ADD COLUMN bound_to TEXT;
CREATE INDEX IF NOT EXISTS webauthn_challenges_bound ON webauthn_challenges (bound_to)
    WHERE bound_to IS NOT NULL;
ALTER TABLE passkeys ADD COLUMN established_by TEXT;";

/// SEC-A7: `issued_to` = tagged hash of who asked for an outstanding sign-in challenge
/// (client IP or step-up user), so a caller caps how many live ones each may hold.
/// Blanked when the challenge is consumed; rows are never deleted (no-wipe).
const V3: &str = "ALTER TABLE webauthn_challenges ADD COLUMN issued_to TEXT;
CREATE INDEX IF NOT EXISTS webauthn_challenges_issued ON webauthn_challenges
    (issued_to, expires_ms) WHERE issued_to IS NOT NULL AND consumed_ms IS NULL;";

/// HEARTH-01: extra addresses, each its own relying party. Never deleted (no-wipe).
const V4: &str = "CREATE TABLE IF NOT EXISTS rp_origins (
    origin TEXT PRIMARY KEY NOT NULL,
    rp_id TEXT NOT NULL,
    added_by TEXT NOT NULL,
    added_ms INTEGER NOT NULL
);";

/// The passkey migrations, in order (additive only). Run after `rbac::migrations()`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![
        Migration::new(PLUGIN, 1, V1)?,
        Migration::new(PLUGIN, 2, V2)?,
        Migration::new(PLUGIN, 3, V3)?,
        Migration::new(PLUGIN, 4, V4)?,
    ])
}
