//! Subtree roots (`rbac_scopes`, W3-04a): grants can only be scoped to a registered root.

use lilith_store::{params, Conn, Ulid};

use super::events::ScopeRef;
use super::grants::SCOPE;
use super::{authorize, AuditHook, Error, Event, Result};

fn valid_scope(kind: &str, id: &str) -> Result<()> {
    let bad_id = id.is_empty() || id.len() > 128 || id.chars().any(char::is_control);
    if !super::valid_name(kind, 1) || kind.contains('.') || bad_id {
        return Err(Error::Invalid(format!("scope {kind:?}/{id:?}")));
    }
    Ok(())
}

/// The scope must be a registered subtree root.
pub(super) fn must_scope(c: &Conn<'_>, scope: Option<(&str, &str)>) -> Result<ScopeRef> {
    let Some((kind, id)) = scope else {
        return Ok(None);
    };
    let q = "SELECT EXISTS (SELECT 1 FROM rbac_scopes WHERE kind = ?1 AND ref = ?2)";
    if !c.one::<(bool,)>(q, params![kind, id])?.0 {
        return Err(Error::Invalid(format!("unknown scope {kind:?}/{id:?}")));
    }
    Ok(Some((kind.into(), id.into())))
}

/// Register subtree root (`kind`, `id`) so grants can be scoped to it. Needs
/// `roles.scope`. Already registered: no-op.
pub fn define_scope(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    kind: &str,
    id: &str,
) -> Result<()> {
    authorize(c, actor, SCOPE)?;
    valid_scope(kind, id)?;
    let n = c.execute(
        "INSERT OR IGNORE INTO rbac_scopes (kind, ref, created_by) VALUES (?1, ?2, ?3)",
        params![kind, id, actor],
    )?;
    if n > 0 {
        let (kind, id) = (kind.into(), id.into());
        hook.record(c, &Event::ScopeDefined { actor, kind, id })?;
    }
    Ok(())
}
