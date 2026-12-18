//! RBAC v4 (card W3-04b, Ariadne): core permissions named by the lilithd route table.
//!
//! Registry rows and default grants only (no new tables); v1-v3 keep their checksums.
//! - `anansi.moderate`: the held inbox (Anansi bot-check holds), moderator + admin.
//! - `settings.passphrase`: the passphrase sign-in switch; no default grant, so only the
//!   owner's `*` holds it until an owner grants it to a custom role.

/// Core permissions added in v4, with their default built-in roles.
pub const CORE_V4: &[(&str, &[&str])] = &[
    ("anansi.moderate", &["moderator", "admin"]),
    ("settings.passphrase", &[]),
];

/// v4 SQL: registry rows and default grants (constants only, never user input).
pub(super) fn sql() -> String {
    let mut sql = String::new();
    for (p, roles) in CORE_V4 {
        sql += &format!(
            "INSERT OR IGNORE INTO rbac_permissions (id, owner) VALUES ('{p}', 'core');\n"
        );
        for r in *roles {
            sql += &format!(
                "INSERT OR IGNORE INTO rbac_default_grants (role, perm) VALUES ('{r}', '{p}');\n"
            );
        }
    }
    sql
}
