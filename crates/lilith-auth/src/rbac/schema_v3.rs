//! RBAC v3 (card W3-04a, Ariadne): scoped, expiring extra role grants.
//!
//! v1 and v2 are untouched (same checksums). `users.role` stays the one global,
//! never-expiring role; `user_roles` adds grants on top of it:
//! - `scope_kind`/`scope_ref` NULL = global, else a registered `rbac_scopes` subtree root;
//! - `expires_ms` NULL = no expiry, else unix ms after which the grant holds nothing;
//! - `role` is plain text (no FK), so a grant naming an unknown role denies with a reason;
//!   it is never `owner` (owner is the primary role only).
//!
//! Rows are only inserted or updated (scope, `revoked_at`); triggers refuse DELETE.

/// Core permissions added in v3, with their default built-in roles. Granting a role and
/// scoping it are separate permissions.
pub const CORE_V3: &[(&str, &[&str])] =
    &[("roles.assign", &["admin"]), ("roles.scope", &["admin"])];

const V3: &str = "CREATE TABLE IF NOT EXISTS rbac_scopes (
    kind TEXT NOT NULL,
    ref TEXT NOT NULL,
    created_by TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (kind, ref)
);
CREATE TABLE IF NOT EXISTS user_roles (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL REFERENCES users (id),
    role TEXT NOT NULL CHECK (role <> 'owner'),
    scope_kind TEXT,
    scope_ref TEXT,
    expires_ms INTEGER,
    granted_by TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    revoked_at TEXT,
    CHECK ((scope_kind IS NULL) = (scope_ref IS NULL)),
    FOREIGN KEY (scope_kind, scope_ref) REFERENCES rbac_scopes (kind, ref)
);
CREATE INDEX IF NOT EXISTS user_roles_user ON user_roles (user_id) WHERE revoked_at IS NULL;";

const GUARD: &str = "CREATE TRIGGER IF NOT EXISTS user_roles_keep_d BEFORE DELETE ON user_roles
    BEGIN SELECT RAISE(ABORT, 'grants are revoked, never deleted'); END;
CREATE TRIGGER IF NOT EXISTS user_roles_keep_u BEFORE UPDATE ON user_roles
    WHEN NEW.id IS NOT OLD.id OR NEW.user_id IS NOT OLD.user_id OR NEW.role IS NOT OLD.role
    BEGIN SELECT RAISE(ABORT, 'a grant''s user and role never change'); END;
CREATE TRIGGER IF NOT EXISTS rbac_scopes_keep_d BEFORE DELETE ON rbac_scopes
    BEGIN SELECT RAISE(ABORT, 'scopes are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS rbac_scopes_keep_u BEFORE UPDATE ON rbac_scopes
    BEGIN SELECT RAISE(ABORT, 'scopes are append-only'); END;";

/// v3 SQL: tables, core registry seed (constants only), then guards.
pub(super) fn sql() -> String {
    let mut sql = format!("{V3}\n");
    for (p, roles) in CORE_V3 {
        sql += &format!(
            "INSERT OR IGNORE INTO rbac_permissions (id, owner) VALUES ('{p}', 'core');\n"
        );
        for r in *roles {
            sql += &format!(
                "INSERT OR IGNORE INTO rbac_default_grants (role, perm) VALUES ('{r}', '{p}');\n"
            );
        }
    }
    sql + GUARD
}
