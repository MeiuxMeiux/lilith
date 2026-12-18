//! The additive RBAC migration: users, roles, role permissions, built-in seed.
//!
//! Built-in roles and their permissions are guarded twice: in code
//! ([`super::Error::BuiltinRole`]) and by triggers that abort any UPDATE or DELETE.

use lilith_store::migrate::Migration;

/// Migration owner id for the RBAC tables.
pub const PLUGIN: &str = "auth-rbac";

const V1: &str = "CREATE TABLE IF NOT EXISTS roles (
    name TEXT PRIMARY KEY NOT NULL,
    builtin INTEGER NOT NULL DEFAULT 0 CHECK (builtin IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE TABLE IF NOT EXISTS role_perms (
    role TEXT NOT NULL REFERENCES roles (name),
    perm TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    PRIMARY KEY (role, perm)
);
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    role TEXT NOT NULL REFERENCES roles (name),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    deleted_at TEXT
);
CREATE INDEX IF NOT EXISTS users_role_live ON users (role) WHERE deleted_at IS NULL;";

/// Triggers run after the seed, so the seed itself is not refused.
const FREEZE: &str = "CREATE TRIGGER IF NOT EXISTS roles_builtin_frozen_u BEFORE UPDATE ON roles
    WHEN OLD.builtin = 1 BEGIN SELECT RAISE(ABORT, 'built-in role is read-only'); END;
CREATE TRIGGER IF NOT EXISTS roles_builtin_frozen_d BEFORE DELETE ON roles
    WHEN OLD.builtin = 1 BEGIN SELECT RAISE(ABORT, 'built-in role is read-only'); END;
CREATE TRIGGER IF NOT EXISTS role_perms_builtin_frozen_i BEFORE INSERT ON role_perms
    WHEN (SELECT builtin FROM roles WHERE name = NEW.role) = 1
    BEGIN SELECT RAISE(ABORT, 'built-in role is read-only'); END;
CREATE TRIGGER IF NOT EXISTS role_perms_builtin_frozen_u BEFORE UPDATE ON role_perms
    WHEN (SELECT builtin FROM roles WHERE name = OLD.role) = 1
    BEGIN SELECT RAISE(ABORT, 'built-in role is read-only'); END;
CREATE TRIGGER IF NOT EXISTS role_perms_builtin_frozen_d BEFORE DELETE ON role_perms
    WHEN (SELECT builtin FROM roles WHERE name = OLD.role) = 1
    BEGIN SELECT RAISE(ABORT, 'built-in role is read-only'); END;";

/// Built-in roles and their permissions. `*` (every permission) is owner-only.
pub const BUILTIN: &[(&str, &[&str])] = &[
    ("owner", &["*"]),
    (
        "admin",
        &[
            "users.view",
            "users.invite",
            "users.manage",
            "roles.manage",
            "content.view",
            "content.edit",
            "content.publish",
            "comments.moderate",
            "support.view",
            "support.reply",
            "settings.edit",
            "audit.view",
            "plugins.manage",
        ],
    ),
    (
        "editor",
        &["content.view", "content.edit", "content.publish"],
    ),
    (
        "moderator",
        &["content.view", "comments.moderate", "users.view"],
    ),
    ("support", &["users.view", "support.view", "support.reply"]),
    ("member", &["content.view"]),
];

/// Seed SQL for the built-in roles (constants only, never user input).
fn seed() -> String {
    let mut sql = String::new();
    for (role, perms) in BUILTIN {
        sql += &format!("INSERT OR IGNORE INTO roles (name, builtin) VALUES ('{role}', 1);\n");
        for p in *perms {
            sql += &format!(
                "INSERT OR IGNORE INTO role_perms (role, perm) VALUES ('{role}', '{p}');\n"
            );
        }
    }
    sql
}

/// The RBAC migrations, in order (additive only). v1 is frozen; v2-v4 in `schema_v*`.
pub fn migrations() -> Result<Vec<Migration>, lilith_store::migrate::Error> {
    Ok(vec![
        Migration::new(PLUGIN, 1, &format!("{V1}\n{}{FREEZE}", seed()))?,
        Migration::new(PLUGIN, 2, &super::schema_v2::sql())?,
        Migration::new(PLUGIN, 3, &super::schema_v3::sql())?,
        Migration::new(PLUGIN, 4, &super::schema_v4::sql())?,
    ])
}
