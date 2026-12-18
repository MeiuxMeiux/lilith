//! RBAC v2 (card A2-10): a permission registry and default grants to built-in roles.
//!
//! v1 is untouched (same checksum, same frozen-role triggers). Default grants live in
//! their own table, never in `role_perms`, so built-in role rows stay frozen.
//! - `rbac_permissions`: every known permission and its owner (`core` or a plugin id).
//!   `active` is the only mutable column, and only on plugin rows; rows never go away.
//! - `rbac_default_grants`: built-in role -> permission, append-only, never `owner`
//!   (owner already holds `*`).

use super::schema::BUILTIN;

/// Owner value of core permissions in `rbac_permissions`.
pub const CORE: &str = "core";

/// Core permissions added in v2, with the built-in roles they are granted to by default.
pub const CORE_V2: &[(&str, &[&str])] = &[("agents.manage", &["admin"])];

const V2: &str = "CREATE TABLE IF NOT EXISTS rbac_permissions (
    id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE IF NOT EXISTS rbac_default_grants (
    role TEXT NOT NULL REFERENCES roles (name) CHECK (role <> 'owner'),
    perm TEXT NOT NULL REFERENCES rbac_permissions (id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (role, perm)
);
CREATE INDEX IF NOT EXISTS rbac_permissions_owner ON rbac_permissions (owner);";

/// Created after the core seed, like v1's freeze.
const GUARD: &str = "CREATE TRIGGER IF NOT EXISTS rbac_permissions_keep_d
    BEFORE DELETE ON rbac_permissions
    BEGIN SELECT RAISE(ABORT, 'permissions are never deleted'); END;
CREATE TRIGGER IF NOT EXISTS rbac_permissions_keep_u BEFORE UPDATE ON rbac_permissions
    WHEN NEW.id IS NOT OLD.id OR NEW.owner IS NOT OLD.owner OR OLD.owner = 'core'
    BEGIN SELECT RAISE(ABORT, 'only a plugin permission''s active flag may change'); END;
CREATE TRIGGER IF NOT EXISTS rbac_default_grants_builtin_i
    BEFORE INSERT ON rbac_default_grants
    WHEN (SELECT builtin FROM roles WHERE name = NEW.role) IS NOT 1
    BEGIN SELECT RAISE(ABORT, 'default grants go to built-in roles only'); END;
CREATE TRIGGER IF NOT EXISTS rbac_default_grants_keep_u
    BEFORE UPDATE ON rbac_default_grants
    BEGIN SELECT RAISE(ABORT, 'default grants are append-only'); END;
CREATE TRIGGER IF NOT EXISTS rbac_default_grants_keep_d
    BEFORE DELETE ON rbac_default_grants
    BEGIN SELECT RAISE(ABORT, 'default grants are append-only'); END;";

/// v2 SQL: tables, core registry seed (constants only), then guards.
pub(super) fn sql() -> String {
    let mut sql = format!("{V2}\n");
    let v1 = BUILTIN
        .iter()
        .flat_map(|(_, ps)| ps.iter())
        .filter(|p| **p != "*");
    for p in v1.chain(CORE_V2.iter().map(|(p, _)| p)) {
        sql += &format!(
            "INSERT OR IGNORE INTO rbac_permissions (id, owner) VALUES ('{p}', '{CORE}');\n"
        );
    }
    for (p, roles) in CORE_V2 {
        for r in *roles {
            sql += &format!(
                "INSERT OR IGNORE INTO rbac_default_grants (role, perm) VALUES ('{r}', '{p}');\n"
            );
        }
    }
    sql + GUARD
}

/// First dotted segments of every core permission: plugins may not use these.
pub fn core_namespaces() -> Vec<&'static str> {
    let v1 = BUILTIN.iter().flat_map(|(_, ps)| ps.iter().copied());
    let mut ns: Vec<&str> = v1
        .chain(CORE_V2.iter().map(|(p, _)| *p))
        .chain(super::schema_v3::CORE_V3.iter().map(|(p, _)| *p))
        .chain(super::schema_v4::CORE_V4.iter().map(|(p, _)| *p))
        .filter(|p| *p != "*")
        .filter_map(|p| p.split('.').next())
        .collect();
    ns.sort_unstable();
    ns.dedup();
    ns
}
