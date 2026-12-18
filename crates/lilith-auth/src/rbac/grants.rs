//! Extra role grants (W3-04a): assign, scope to a subtree, revoke (roots: `scopes`).
//!
//! Granting a role (`roles.assign`) and scoping a grant (`roles.scope`) are separate
//! permissions. Owner is never an extra grant. An actor can only assign a role whose
//! permissions they hold themselves (no escalation). Checks first, then writes.

use lilith_store::{params, Conn, Ulid};

use super::check::{must_role, role_of};
use super::scopes::must_scope;
use super::{authorize, can, AuditHook, Error, Event, Result, OWNER};

/// Permission needed to add or revoke an extra role grant.
pub const ASSIGN: &str = "roles.assign";
/// Permission needed to define a subtree root or (re)scope a grant.
pub const SCOPE: &str = "roles.scope";

/// Give `user` an extra `role`, optionally scoped (also needs `roles.scope`) and
/// optionally expiring at `expires_ms` (unix ms). Returns the grant id.
pub fn assign_role(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    user: Ulid,
    role: &str,
    scope: Option<(&str, &str)>,
    expires_ms: Option<i64>,
) -> Result<Ulid> {
    authorize(c, actor, ASSIGN)?;
    if scope.is_some() {
        authorize(c, actor, SCOPE)?;
    }
    if role == OWNER {
        return Err(Error::OwnerOnly);
    }
    must_role(c, role)?;
    role_of(c, user)?;
    let q = "SELECT perm FROM role_perms WHERE role = ?1 AND revoked_at IS NULL
             UNION SELECT perm FROM rbac_default_grants WHERE role = ?1";
    for (p,) in c.all::<(String,)>(q, [role])? {
        if !can(c, actor, &p)? {
            return Err(Error::Forbidden(p));
        }
    }
    let scope = must_scope(c, scope)?;
    let grant = Ulid::new();
    let (k, r) = (scope.as_ref().map(|s| &s.0), scope.as_ref().map(|s| &s.1));
    c.execute(
        "INSERT INTO user_roles (id, user_id, role, scope_kind, scope_ref, expires_ms,
         granted_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![grant, user, role, k, r, expires_ms, actor],
    )?;
    let role = role.into();
    let ev = Event::GrantAssigned {
        actor,
        grant,
        user,
        role,
        scope,
        expires_ms,
    };
    hook.record(c, &ev)?;
    Ok(grant)
}

fn must_grant(c: &Conn<'_>, grant: Ulid) -> Result<()> {
    let q = "SELECT EXISTS (SELECT 1 FROM user_roles WHERE id = ?1 AND revoked_at IS NULL)";
    if !c.one::<(bool,)>(q, [grant])?.0 {
        return Err(Error::Invalid(format!("unknown or revoked grant {grant}")));
    }
    Ok(())
}

/// Scope a live grant to a registered subtree root, or make it global (`None`).
/// Needs `roles.scope` (`roles.assign` alone is not enough).
pub fn scope_grant(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    grant: Ulid,
    scope: Option<(&str, &str)>,
) -> Result<()> {
    authorize(c, actor, SCOPE)?;
    must_grant(c, grant)?;
    let scope = must_scope(c, scope)?;
    let (k, r) = (scope.as_ref().map(|s| &s.0), scope.as_ref().map(|s| &s.1));
    c.execute(
        "UPDATE user_roles SET scope_kind = ?2, scope_ref = ?3 WHERE id = ?1",
        params![grant, k, r],
    )?;
    hook.record(
        c,
        &Event::GrantScoped {
            actor,
            grant,
            scope,
        },
    )?;
    Ok(())
}

/// Revoke a grant (sets `revoked_at`; the row stays). Needs `roles.assign`.
pub fn revoke_grant(c: &Conn<'_>, hook: &dyn AuditHook, actor: Ulid, grant: Ulid) -> Result<()> {
    authorize(c, actor, ASSIGN)?;
    must_grant(c, grant)?;
    c.execute(
        "UPDATE user_roles SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?1 AND revoked_at IS NULL",
        [grant],
    )?;
    hook.record(c, &Event::GrantRevoked { actor, grant })?;
    Ok(())
}
