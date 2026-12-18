//! Live privilege fingerprint (A1). Not secret, never used to authorize; any change
//! only forces rotation and clears step-up on the next request.
//!
//! Inputs: the primary role; the user's live extra grants (role, scope, expiry; revoked
//! and expired grants drop out at `now`); and, for every role involved, its live
//! `role_perms` plus its `rbac_default_grants`. Changes to roles the user does not hold
//! leave the fingerprint alone.

use std::collections::BTreeSet;

use lilith_store::{params, Conn, Ulid};

use super::Result;

type Grant = (String, Option<String>, Option<String>, Option<i64>);

fn perms_of(c: &Conn<'_>, role: &str) -> Result<String> {
    let q = "SELECT perm FROM role_perms WHERE role = ?1 AND revoked_at IS NULL
             UNION SELECT perm FROM rbac_default_grants WHERE role = ?1 ORDER BY 1";
    let perms: Vec<(String,)> = c.all(q, [role])?;
    Ok(perms.into_iter().map(|p| p.0).collect::<Vec<_>>().join(","))
}

/// The fingerprint of `user`'s privileges at `now`, or `None` for a removed user.
pub(super) fn privilege(c: &Conn<'_>, user: Ulid, now: i64) -> Result<Option<String>> {
    let Some((role,)) = c.opt::<(String,)>(
        "SELECT role FROM users WHERE id = ?1 AND deleted_at IS NULL",
        [user],
    )?
    else {
        return Ok(None);
    };
    let grants: Vec<Grant> = c.all(
        "SELECT role, scope_kind, scope_ref, expires_ms FROM user_roles
         WHERE user_id = ?1 AND revoked_at IS NULL AND (expires_ms IS NULL OR expires_ms > ?2)
         ORDER BY role, scope_kind, scope_ref, expires_ms",
        params![user, now],
    )?;
    let mut roles = BTreeSet::from([role.clone()]);
    let mut out = format!("{role}|");
    for (r, kind, root, exp) in &grants {
        let scope = kind.as_deref().zip(root.as_deref());
        let scope = scope.map(|(k, r)| format!("{k}={r}")).unwrap_or_default();
        let exp = exp.map(|e| e.to_string()).unwrap_or_default();
        out += &format!("{r}@{scope}@{exp};");
        roles.insert(r.clone());
    }
    for r in &roles {
        out += &format!("|{r}:{}", perms_of(c, r)?);
    }
    Ok(Some(out))
}
