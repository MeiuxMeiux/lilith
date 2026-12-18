//! User operations: create, change role, remove (soft). Checks first, then writes.

use lilith_store::{params, soft, Conn, Ulid};

use super::check::{must_role, owner_count, role_of};
use super::{authorize, AuditHook, Error, Event, Result, OWNER};

/// Permission needed to create users, change roles and remove users.
pub const MANAGE: &str = "users.manage";

fn valid_display(name: &str) -> Result<&str> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 128 || n.chars().any(char::is_control) {
        return Err(Error::Invalid(format!("display name {name:?}")));
    }
    Ok(n)
}

fn insert(c: &Conn<'_>, name: &str, role: &str) -> Result<Ulid> {
    let id = Ulid::new();
    c.execute(
        "INSERT INTO users (id, display_name, role) VALUES (?1, ?2, ?3)",
        params![id, name, role],
    )?;
    Ok(id)
}

/// The first owner of an empty install (first-boot setup, A2-05). Refused with
/// [`Error::NotEmpty`] once any user row exists, live or removed.
pub fn create_first_owner(c: &Conn<'_>, hook: &dyn AuditHook, name: &str) -> Result<Ulid> {
    let name = valid_display(name)?;
    if c.one::<(i64,)>("SELECT COUNT(*) FROM users", [])?.0 > 0 {
        return Err(Error::NotEmpty);
    }
    let user = insert(c, name, OWNER)?;
    let role = OWNER.into();
    hook.record(
        c,
        &Event::UserCreated {
            actor: None,
            user,
            role,
        },
    )?;
    Ok(user)
}

/// Create a user with `role`. Needs `users.manage`; an `owner` needs an owner actor.
pub fn create_user(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    name: &str,
    role: &str,
) -> Result<Ulid> {
    authorize(c, actor, MANAGE)?;
    let name = valid_display(name)?;
    must_role(c, role)?;
    if role == OWNER && role_of(c, actor)? != OWNER {
        return Err(Error::OwnerOnly);
    }
    let user = insert(c, name, role)?;
    let ev = Event::UserCreated {
        actor: Some(actor),
        user,
        role: role.into(),
    };
    hook.record(c, &ev)?;
    Ok(user)
}

/// Refuse touching an owner (`from`) or granting owner (`to`) unless the actor is an
/// owner, and refuse taking away the last owner.
fn owner_guard(c: &Conn<'_>, actor: Ulid, from: &str, to: Option<&str>) -> Result<()> {
    let touches = from == OWNER || to == Some(OWNER);
    if touches && role_of(c, actor)? != OWNER {
        return Err(Error::OwnerOnly);
    }
    if from == OWNER && to != Some(OWNER) && owner_count(c)? <= 1 {
        return Err(Error::LastOwner);
    }
    Ok(())
}

/// Change a user's role; applies on their next [`authorize`] call (no re-login).
/// Setting the role a user already has is a no-op with no event.
pub fn set_role(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    user: Ulid,
    role: &str,
) -> Result<()> {
    authorize(c, actor, MANAGE)?;
    must_role(c, role)?;
    let from = role_of(c, user)?;
    if from == role {
        return Ok(());
    }
    owner_guard(c, actor, &from, Some(role))?;
    c.execute(
        "UPDATE users SET role = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?1 AND deleted_at IS NULL",
        params![user, role],
    )?;
    hook.record(
        c,
        &Event::RoleChanged {
            actor,
            user,
            from,
            to: role.into(),
        },
    )?;
    Ok(())
}

/// Soft-delete a user (the row stays, `deleted_at` is set); they hold no permission
/// from the next call on. Owners: owner actor only, never the last one.
pub fn remove_user(c: &Conn<'_>, hook: &dyn AuditHook, actor: Ulid, user: Ulid) -> Result<()> {
    authorize(c, actor, MANAGE)?;
    let role = role_of(c, user)?;
    owner_guard(c, actor, &role, None)?;
    soft::delete(c, "users", user)?;
    hook.record(c, &Event::UserRemoved { actor, user, role })?;
    Ok(())
}
