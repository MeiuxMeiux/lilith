//! Live permission checks, straight from the database on every call.

use lilith_store::{Conn, Ulid};

use super::decide::{can_on, now_ms};
use super::resource::Resource;
use super::{Error, Result};

/// Whether a live user holds `perm` right now, globally (removed and unknown users hold
/// nothing): [`can_on`] with [`Resource::global`], so scoped grants never count here.
/// An unregistered or inactive permission is held by nobody, the owner's `*` included.
pub fn can(c: &Conn<'_>, user: Ulid, perm: &str) -> Result<bool> {
    Ok(can_on(c, user, perm, &Resource::global())?.is_allow())
}

/// `Ok(())` if the user holds `perm` now, else [`Error::Forbidden`]. Never cached.
pub fn authorize(c: &Conn<'_>, user: Ulid, perm: &str) -> Result<()> {
    if can(c, user, perm)? {
        Ok(())
    } else {
        Err(Error::Forbidden(perm.into()))
    }
}

/// Every permission the live user holds now, sorted (owner: `*`). Same sources as
/// [`can`] (primary role + live global grants); inactive registry rows are dropped.
/// For listing only (the admin nav): a held `*` still loses inactive plugin perms in [`can`], which is the check that counts.
pub fn perms_of(c: &Conn<'_>, user: Ulid) -> Result<Vec<String>> {
    const SQL: &str = "WITH grants (r) AS (SELECT ur.role FROM user_roles ur
            JOIN users u ON u.id = ur.user_id AND u.deleted_at IS NULL
            WHERE ur.user_id = ?1 AND ur.revoked_at IS NULL AND ur.scope_kind IS NULL
              AND (ur.expires_ms IS NULL OR ur.expires_ms > ?2))
        SELECT DISTINCT p FROM (
            SELECT rp.perm AS p FROM users u JOIN role_perms rp ON rp.role = u.role
            WHERE u.id = ?1 AND u.deleted_at IS NULL AND rp.revoked_at IS NULL
            UNION
            SELECT g.perm FROM users u JOIN rbac_default_grants g ON g.role = u.role
            WHERE u.id = ?1 AND u.deleted_at IS NULL
            UNION SELECT rp.perm FROM grants JOIN role_perms rp
                ON rp.role = grants.r AND rp.revoked_at IS NULL
            UNION SELECT g.perm FROM grants JOIN rbac_default_grants g ON g.role = grants.r)
        WHERE p NOT IN (SELECT id FROM rbac_permissions WHERE active = 0)
        ORDER BY p";
    let rows = c.all::<(String,)>(SQL, lilith_store::params![user, now_ms()])?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

/// Every registered, active permission id, sorted (the role matrix rows). Disabled
/// plugin perms are excluded; the rows are kept, never deleted.
pub fn active_permissions(c: &Conn<'_>) -> Result<Vec<String>> {
    let sql = "SELECT id FROM rbac_permissions WHERE active = 1 ORDER BY id";
    Ok(c.all::<(String,)>(sql, [])?
        .into_iter()
        .map(|r| r.0)
        .collect())
}

/// Every role with its live permissions (role grants + default grants, inactive
/// registry rows dropped), built-in roles first, then by name. For the people screen.
pub fn roles(c: &Conn<'_>) -> Result<Vec<(String, Vec<String>)>> {
    let names: Vec<(String,)> = c.all("SELECT name FROM roles ORDER BY builtin DESC, name", [])?;
    let sql = "SELECT DISTINCT p FROM (
            SELECT perm AS p FROM role_perms WHERE role = ?1 AND revoked_at IS NULL
            UNION SELECT perm FROM rbac_default_grants WHERE role = ?1)
        WHERE p NOT IN (SELECT id FROM rbac_permissions WHERE active = 0) ORDER BY p";
    let mut out = Vec::with_capacity(names.len());
    for (n,) in names {
        let perms = c.all::<(String,)>(sql, [&n])?;
        out.push((n, perms.into_iter().map(|r| r.0).collect()));
    }
    Ok(out)
}

/// Live users as (id, display name, role), oldest first. Removed users are not listed.
pub fn live_users(c: &Conn<'_>) -> Result<Vec<(Ulid, String, String)>> {
    Ok(c.all(
        "SELECT id, display_name, role FROM users WHERE deleted_at IS NULL
         ORDER BY created_at, id",
        [],
    )?)
}

/// The live user's current role, or [`Error::UnknownUser`].
pub fn role_of(c: &Conn<'_>, user: Ulid) -> Result<String> {
    c.opt::<(String,)>(
        "SELECT role FROM users WHERE id = ?1 AND deleted_at IS NULL",
        [user],
    )?
    .map(|r| r.0)
    .ok_or(Error::UnknownUser(user))
}

/// Number of live owners.
pub(crate) fn owner_count(c: &Conn<'_>) -> Result<i64> {
    let sql = "SELECT COUNT(*) FROM users WHERE role = 'owner' AND deleted_at IS NULL";
    Ok(c.one::<(i64,)>(sql, [])?.0)
}

/// `Some(builtin)` for an existing role, `None` if there is no such role.
pub(crate) fn role_kind(c: &Conn<'_>, role: &str) -> Result<Option<bool>> {
    let r = c.opt::<(bool,)>("SELECT builtin FROM roles WHERE name = ?1", [role])?;
    Ok(r.map(|r| r.0))
}

/// The role must exist; returns whether it is built-in.
pub(crate) fn must_role(c: &Conn<'_>, role: &str) -> Result<bool> {
    role_kind(c, role)?.ok_or_else(|| Error::UnknownRole(role.into()))
}
