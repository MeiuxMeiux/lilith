//! The additive app-handoff migration. Runs after the webauthn and device migrations.
//!
//! One row per started handoff: hashes of the request token, the code and the client IP,
//! and the public PKCE challenge. A row changes twice at most: approved once, burned once.

use lilith_store::migrate::Migration;

/// Migration owner id for the handoff table.
pub const PLUGIN: &str = "auth-app-handoff";

const V1: &str = "CREATE TABLE IF NOT EXISTS app_handoffs (
    id TEXT PRIMARY KEY NOT NULL,
    request_hash BLOB NOT NULL UNIQUE,
    challenge TEXT NOT NULL,
    ip_hash BLOB NOT NULL,
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    user_id TEXT REFERENCES users (id),
    passkey_id TEXT REFERENCES passkeys (id),
    code_hash BLOB UNIQUE,
    code_expires_ms INTEGER,
    used_ms INTEGER
);
CREATE INDEX IF NOT EXISTS app_handoffs_ip ON app_handoffs (ip_hash, created_ms);
CREATE TRIGGER IF NOT EXISTS app_handoffs_keep_d BEFORE DELETE ON app_handoffs
    BEGIN SELECT RAISE(ABORT, 'app handoffs are burned, never deleted'); END;
CREATE TRIGGER IF NOT EXISTS app_handoffs_keep_u BEFORE UPDATE ON app_handoffs
    WHEN OLD.used_ms IS NOT NULL OR NEW.id IS NOT OLD.id
      OR NEW.request_hash IS NOT OLD.request_hash OR NEW.challenge IS NOT OLD.challenge
      OR NEW.expires_ms IS NOT OLD.expires_ms
      OR (OLD.code_hash IS NOT NULL AND (NEW.code_hash IS NOT OLD.code_hash
        OR NEW.user_id IS NOT OLD.user_id OR NEW.passkey_id IS NOT OLD.passkey_id
        OR NEW.code_expires_ms IS NOT OLD.code_expires_ms))
    BEGIN SELECT RAISE(ABORT, 'an app handoff is approved once and burned once'); END;";

/// The handoff migrations, in order (additive only).
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![Migration::new(PLUGIN, 1, V1)?])
}
