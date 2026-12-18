//! The additive magic-link migration. Runs after the members migrations.
//!
//! One row per request (known address or not): only hashes of the token, the address and
//! the IP. Rows are only inserted and burned (`used_ms`); triggers refuse DELETE and any
//! change but the burn, so the rate-limit history and the audit trail stay.

use lilith_store::migrate::Migration;

/// Migration owner id for the magic-link table.
pub const PLUGIN: &str = "auth-magic";

const V1: &str = "CREATE TABLE IF NOT EXISTS magic_links (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT REFERENCES users (id),
    token_hash BLOB NOT NULL UNIQUE,
    addr_hash BLOB NOT NULL,
    ip_hash BLOB NOT NULL,
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    used_ms INTEGER
);
CREATE INDEX IF NOT EXISTS magic_links_addr ON magic_links (addr_hash, created_ms);
CREATE INDEX IF NOT EXISTS magic_links_ip ON magic_links (ip_hash, created_ms);
CREATE TRIGGER IF NOT EXISTS magic_links_keep_d BEFORE DELETE ON magic_links
    BEGIN SELECT RAISE(ABORT, 'magic links are burned, never deleted'); END;
CREATE TRIGGER IF NOT EXISTS magic_links_keep_u BEFORE UPDATE ON magic_links
    WHEN OLD.used_ms IS NOT NULL OR NEW.id IS NOT OLD.id OR NEW.user_id IS NOT OLD.user_id
      OR NEW.token_hash IS NOT OLD.token_hash OR NEW.expires_ms IS NOT OLD.expires_ms
    BEGIN SELECT RAISE(ABORT, 'a magic link only changes once: when it is burned'); END;";

/// The magic-link migrations, in order (additive only). Run after `members::migrations()`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![Migration::new(PLUGIN, 1, V1)?])
}
