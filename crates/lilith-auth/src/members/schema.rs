//! The additive members migration: the live sign-up switch, member profiles, sign-ups.
//!
//! Runs after the rbac, webauthn and session migrations. Nothing is ever deleted:
//! deletion sets `status = 'deleted'`; the scrub job then UPDATEs the PII columns to
//! NULL (and the user's display name to a placeholder), keeping every row so content
//! attribution still resolves to "deleted user".

use lilith_store::migrate::Migration;

/// Migration owner id for the members tables.
pub const PLUGIN: &str = "auth-members";

const V1: &str = "CREATE TABLE IF NOT EXISTS member_settings (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    signups_open INTEGER NOT NULL DEFAULT 0 CHECK (signups_open IN (0, 1)),
    updated_ms INTEGER,
    updated_by TEXT REFERENCES users (id)
);
INSERT OR IGNORE INTO member_settings (id) VALUES (1);
CREATE TABLE IF NOT EXISTS member_profiles (
    user_id TEXT PRIMARY KEY NOT NULL REFERENCES users (id),
    handle TEXT UNIQUE,
    skeleton TEXT UNIQUE,
    email TEXT,
    bio TEXT,
    avatar_key TEXT,
    status TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'active', 'abandoned', 'deleted', 'scrubbed')),
    created_ms INTEGER NOT NULL,
    deleted_ms INTEGER,
    scrubbed_ms INTEGER
);
CREATE INDEX IF NOT EXISTS member_profiles_status ON member_profiles (status);
CREATE TABLE IF NOT EXISTS member_signups (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id),
    challenge_id TEXT UNIQUE,
    created_ms INTEGER NOT NULL,
    done_ms INTEGER
);";

/// The members migrations, in order (additive only). Run after `session::migrations()`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![Migration::new(PLUGIN, 1, V1)?])
}
