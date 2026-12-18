//! Vault tables, as additive lilith-store migrations (plugin id `vault`).
//!
//! - `vault_keys`: one row per data key version, the key wrapped by the master key.
//!   Append-only (no update, no delete): old versions stay so old rows still open.
//! - `vault_secrets`: one row per named secret, ciphertext only. Never deleted;
//!   replace and re-wrap update the row in place, and the key version never goes down.
//!   Fingerprint and last four are the only readable metadata.
//! - `vault_sent` (v2): permanent "sent to client" tags; see [`crate::sent`].

use lilith_store::migrate::{self, Migration, Report};
use std::path::Path;

/// Migration plugin id.
pub const PLUGIN: &str = "vault";

const V1: &str = "
CREATE TABLE vault_keys (
    version INTEGER PRIMARY KEY CHECK (version >= 1),
    nonce BLOB NOT NULL CHECK (length(nonce) = 24),
    wrapped BLOB NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE TRIGGER vault_keys_no_update BEFORE UPDATE ON vault_keys
BEGIN SELECT RAISE(ABORT, 'vault keys are append-only'); END;
CREATE TRIGGER vault_keys_no_delete BEFORE DELETE ON vault_keys
BEGIN SELECT RAISE(ABORT, 'vault keys are append-only'); END;
CREATE TABLE vault_secrets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    key_version INTEGER NOT NULL REFERENCES vault_keys (version),
    nonce BLOB NOT NULL CHECK (length(nonce) = 24),
    ciphertext BLOB NOT NULL,
    fingerprint TEXT NOT NULL,
    last4 TEXT NOT NULL,
    created_ms INTEGER NOT NULL,
    updated_ms INTEGER NOT NULL
);
CREATE INDEX vault_secrets_version ON vault_secrets (key_version);
CREATE TRIGGER vault_secrets_no_delete BEFORE DELETE ON vault_secrets
BEGIN SELECT RAISE(ABORT, 'vault secrets are never deleted'); END;
CREATE TRIGGER vault_secrets_immutable BEFORE UPDATE ON vault_secrets
WHEN NEW.id IS NOT OLD.id OR NEW.name IS NOT OLD.name
  OR NEW.created_ms IS NOT OLD.created_ms OR NEW.key_version < OLD.key_version
BEGIN SELECT RAISE(ABORT, 'vault secret id, name and key version are fixed'); END;
";

/// The vault's migrations, in order. The host runs them with the rest of its plugins.
pub fn migrations() -> Vec<Migration> {
    vec![
        Migration::new(PLUGIN, 1, V1).expect("vault v1 migration is additive"),
        Migration::new(PLUGIN, 2, crate::sent::V2).expect("vault v2 migration is additive"),
    ]
}

/// Apply the vault migrations to the database file at `db` (snapshot first).
pub fn install(db: &Path) -> Result<Report, migrate::Error> {
    migrate::run(db, &migrations())
}
