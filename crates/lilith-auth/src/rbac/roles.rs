//! Custom roles: named permission sets. Create, grant, revoke; never hard-deleted.
//! An actor can only hand out permissions they hold themselves (no escalation).

use lilith_store::{params, Conn, Ulid};

use super::check::{can, must_role, role_kind};
use super::{authorize, valid_name, AuditHook, Error, Event, Result};

/// Permission needed to create and edit custom roles.
pub const MANAGE: &str = "roles.manage";

/// A grantable permission: dotted, not `*`, and held by the actor.
fn grantable(c: &Conn<'_>, actor: Ulid, perm: &str) -> Result<()> {
    if !valid_name(perm, 2) {
        return Err(Error::Invalid(format!("permission {perm:?}")));
    }
    if !can(c, actor, perm)? {
        return Err(Error::Forbidden(perm.into()));
    }
    Ok(())
}

/// The role must exist and be custom.
fn custom(c: &Conn<'_>, role: &str) -> Result<()> {
    if must_role(c, role)? {
        return Err(Error::BuiltinRole(role.into()));
    }
    Ok(())
}

/// Create a custom role holding `perms`. Needs `roles.manage`.
pub fn create_role(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    name: &str,
    perms: &[&str],
) -> Result<()> {
    authorize(c, actor, MANAGE)?;
    if !valid_name(name, 1) || name.contains('.') {
        return Err(Error::Invalid(format!("role name {name:?}")));
    }
    match role_kind(c, name)? {
        Some(true) => return Err(Error::BuiltinRole(name.into())),
        Some(false) => return Err(Error::RoleExists(name.into())),
        None => {}
    }
    let mut set: Vec<String> = Vec::new();
    for p in perms {
        grantable(c, actor, p)?;
        if !set.iter().any(|s| s == p) {
            set.push((*p).into());
        }
    }
    c.execute("INSERT INTO roles (name, builtin) VALUES (?1, 0)", [name])?;
    for p in &set {
        let sql = "INSERT INTO role_perms (role, perm) VALUES (?1, ?2)";
        c.execute(sql, params![name, p])?;
    }
    let ev = Event::RoleCreated {
        actor,
        role: name.into(),
        perms: set,
    };
    hook.record(c, &ev)?;
    Ok(())
}

/// Add (or re-activate) one permission on a custom role. Already active: no-op.
pub fn grant_perm(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    role: &str,
    perm: &str,
) -> Result<()> {
    authorize(c, actor, MANAGE)?;
    custom(c, role)?;
    grantable(c, actor, perm)?;
    let n = c.execute(
        "INSERT INTO role_perms (role, perm) VALUES (?1, ?2)
         ON CONFLICT (role, perm) DO UPDATE SET revoked_at = NULL
         WHERE revoked_at IS NOT NULL",
        params![role, perm],
    )?;
    if n > 0 {
        let ev = Event::PermGranted {
            actor,
            role: role.into(),
            perm: perm.into(),
        };
        hook.record(c, &ev)?;
    }
    Ok(())
}

/// Revoke one permission on a custom role (sets `revoked_at`). Not held: no-op.
pub fn revoke_perm(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    role: &str,
    perm: &str,
) -> Result<()> {
    authorize(c, actor, MANAGE)?;
    custom(c, role)?;
    let n = c.execute(
        "UPDATE role_perms SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE role = ?1 AND perm = ?2 AND revoked_at IS NULL",
        params![role, perm],
    )?;
    if n > 0 {
        let ev = Event::PermRevoked {
            actor,
            role: role.into(),
            perm: perm.into(),
        };
        hook.record(c, &ev)?;
    }
    Ok(())
}
