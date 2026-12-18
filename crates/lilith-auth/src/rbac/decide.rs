//! Ariadne's one question: may `user` do `perm` on `resource`? Allow or Deny(reason).
//!
//! Sources, read live on every call: the user's primary role (`users.role`, global, no
//! expiry) and their extra `user_roles` grants (optionally scoped to a subtree, optionally
//! expiring). A role holds a perm through `role_perms` (incl. owner `*`) or a default
//! grant. A perm with no registry row, or an inactive one, is held by nobody, owner
//! included: the owner's `*` covers registered active permissions only.
//! Anything not proven allowed is denied (fail-closed).

use std::time::{SystemTime, UNIX_EPOCH};

use lilith_store::{params, Conn, Ulid};

use super::resource::Resource;
use super::Result;

/// Why a check was denied, most specific first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// No `rbac_permissions` row: denied for every role, owner included.
    Unregistered,
    UnknownRole,
    Inactive,
    Expired,
    OutOfScope,
    NoGrant,
}

/// The answer of [`can_on`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(Reason),
}

impl Decision {
    pub fn is_allow(self) -> bool {
        self == Decision::Allow
    }
}

/// `Some(holds)` for an existing role, `None` for an unknown one.
fn role_holds(c: &Conn<'_>, role: &str, perm: &str) -> Result<Option<bool>> {
    const SQL: &str = "SELECT EXISTS (SELECT 1 FROM roles WHERE name = ?1), EXISTS (
            SELECT 1 FROM role_perms WHERE role = ?1 AND revoked_at IS NULL
              AND (perm = ?2 OR perm = '*')
            UNION ALL SELECT 1 FROM rbac_default_grants WHERE role = ?1 AND perm = ?2)";
    let (known, holds) = c.one::<(bool, bool)>(SQL, params![role, perm])?;
    Ok(known.then_some(holds))
}

pub(super) fn now_ms() -> i64 {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    i64::try_from(d.as_millis()).unwrap_or(i64::MAX)
}

/// May the live `user` do `perm` on `res` right now? Never cached.
pub fn can_on(c: &Conn<'_>, user: Ulid, perm: &str, res: &Resource) -> Result<Decision> {
    decide_at(c, user, perm, res, now_ms())
}

type Grant = (String, Option<String>, Option<String>, Option<i64>);

pub(super) fn decide_at(
    c: &Conn<'_>,
    user: Ulid,
    perm: &str,
    res: &Resource,
    now: i64,
) -> Result<Decision> {
    use Reason::*;
    let q = "SELECT active FROM rbac_permissions WHERE id = ?1";
    match c.opt::<(bool,)>(q, [perm])? {
        None => return Ok(Decision::Deny(Unregistered)),
        Some((false,)) => return Ok(Decision::Deny(Inactive)),
        Some((true,)) => {}
    }
    let q = "SELECT role FROM users WHERE id = ?1 AND deleted_at IS NULL";
    let Some((primary,)) = c.opt::<(String,)>(q, [user])? else {
        return Ok(Decision::Deny(NoGrant));
    };
    if role_holds(c, &primary, perm)? == Some(true) {
        return Ok(Decision::Allow);
    }
    let q = "SELECT role, scope_kind, scope_ref, expires_ms FROM user_roles
             WHERE user_id = ?1 AND revoked_at IS NULL ORDER BY id";
    let grants = c.all::<Grant>(q, [user])?;
    let (mut expired, mut out, mut unknown_role) = (false, false, false);
    for (role, kind, root, expires) in grants {
        let holds = role_holds(c, &role, perm)?;
        unknown_role |= holds.is_none();
        if holds != Some(true) {
            continue;
        }
        let scope = kind.as_deref().zip(root.as_deref());
        if !scope.is_none_or(|(k, r)| res.under(k, r)) {
            out = true;
        } else if expires.is_some_and(|e| e <= now) {
            expired = true;
        } else {
            return Ok(Decision::Allow);
        }
    }
    let reason = if expired {
        Expired
    } else if out {
        OutOfScope
    } else if unknown_role {
        UnknownRole
    } else {
        NoGrant
    };
    Ok(Decision::Deny(reason))
}
