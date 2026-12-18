//! The additive setup migration: first-boot setup links, invites, recovery codes.
//!
//! Runs after the rbac and webauthn migrations. Nothing is ever deleted: links and
//! invites are marked used (`used_ms`) and finished (`done_ms`); a regenerated recovery
//! set marks the old codes used with `replaced = 1`. Only tagged SHA-256 hashes of link
//! and invite tokens are stored; recovery codes are stored as argon2id hashes.

use lilith_store::migrate::Migration;

/// Migration owner id for the setup tables.
pub const PLUGIN: &str = "auth-setup";

const V1: &str = "CREATE TABLE IF NOT EXISTS setup_links (
    id TEXT PRIMARY KEY NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    used_ms INTEGER,
    user_id TEXT REFERENCES users (id),
    challenge_id TEXT UNIQUE,
    done_ms INTEGER
);
CREATE TABLE IF NOT EXISTS invites (
    id TEXT PRIMARY KEY NOT NULL,
    token_hash BLOB NOT NULL UNIQUE,
    role TEXT NOT NULL REFERENCES roles (name) CHECK (role <> 'owner'),
    created_by TEXT NOT NULL REFERENCES users (id),
    created_ms INTEGER NOT NULL,
    expires_ms INTEGER NOT NULL,
    used_ms INTEGER,
    user_id TEXT REFERENCES users (id),
    challenge_id TEXT UNIQUE,
    done_ms INTEGER
);
CREATE TABLE IF NOT EXISTS recovery_codes (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id),
    set_id TEXT NOT NULL,
    selector TEXT NOT NULL UNIQUE,
    salt BLOB NOT NULL,
    hash BLOB NOT NULL,
    kdf_m INTEGER NOT NULL,
    kdf_t INTEGER NOT NULL,
    created_ms INTEGER NOT NULL,
    used_ms INTEGER,
    replaced INTEGER NOT NULL DEFAULT 0 CHECK (replaced IN (0, 1))
);
CREATE INDEX IF NOT EXISTS recovery_codes_user_live ON recovery_codes (user_id)
    WHERE used_ms IS NULL;";

/// v2: owner recovery links live in `setup_links` too, flagged and bound at mint
/// (`user_id` set before use).
const V2: &str = "ALTER TABLE setup_links
    ADD COLUMN recovery INTEGER NOT NULL DEFAULT 0 CHECK (recovery IN (0, 1));";

/// v3 (co-owner): an owner invite is an `invites` row (role `member`, the CHECK above
/// stands) marked here; the user turns owner only when the passkey ceremony finishes.
/// `owner_removals`: one owner demoting another waits 24 h, cancellable by the target.
const V3: &str = "CREATE TABLE IF NOT EXISTS owner_invites (
    invite_id TEXT PRIMARY KEY NOT NULL REFERENCES invites (id),
    created_ms INTEGER NOT NULL,
    revoked_ms INTEGER,
    promoted_ms INTEGER
);
CREATE TABLE IF NOT EXISTS owner_removals (
    id TEXT PRIMARY KEY NOT NULL,
    actor TEXT NOT NULL REFERENCES users (id),
    target TEXT NOT NULL REFERENCES users (id),
    to_role TEXT NOT NULL REFERENCES roles (name) CHECK (to_role <> 'owner'),
    created_ms INTEGER NOT NULL,
    due_ms INTEGER NOT NULL,
    cancelled_ms INTEGER,
    cancelled_by TEXT REFERENCES users (id),
    done_ms INTEGER
);
CREATE INDEX IF NOT EXISTS owner_removals_open ON owner_removals (target)
    WHERE cancelled_ms IS NULL AND done_ms IS NULL;";

/// The setup migrations, in order (additive only). Run after `webauthn::migrations()`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![
        Migration::new(PLUGIN, 1, V1)?,
        Migration::new(PLUGIN, 2, V2)?,
        Migration::new(PLUGIN, 3, V3)?,
    ])
}
