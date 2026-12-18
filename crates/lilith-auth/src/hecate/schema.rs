//! The additive Hecate migration: one passphrase row per user, never deleted.

use lilith_store::migrate::Migration;

/// Migration owner id for the Hecate tables.
pub const PLUGIN: &str = "auth-hecate";

const V1: &str = "CREATE TABLE IF NOT EXISTS passphrases (
    user_id TEXT PRIMARY KEY NOT NULL REFERENCES users (id),
    salt BLOB NOT NULL,
    hash BLOB NOT NULL,
    kdf_m INTEGER NOT NULL,
    kdf_t INTEGER NOT NULL,
    established_by TEXT NOT NULL,
    set_ms INTEGER NOT NULL,
    fails INTEGER NOT NULL DEFAULT 0,
    locked_until_ms INTEGER,
    removed_ms INTEGER
);";

pub(super) fn migrations() -> std::result::Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![Migration::new(PLUGIN, 1, V1)?])
}
