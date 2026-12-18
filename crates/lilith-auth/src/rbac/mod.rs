//! Users, roles and permissions (card A2-01).
//!
//! - Users: ULID id, one role each, soft delete (`deleted_at`).
//! - Roles: built-in `owner admin editor moderator support member`, seeded by an additive
//!   migration and read-only (code + triggers). Custom roles are named permission sets:
//!   create, grant, revoke (`revoked_at`); never hard-deleted.
//! - Permissions are dotted strings (`content.edit`). `*` belongs to `owner` only.
//! - v2 (A2-10): permission registry + default grants to built-in roles (own tables);
//!   plugin `<id>.*` perms go inert on disable ([`set_plugin_active`]), never deleted.
//! - v3 (W3-04a, Ariadne): extra grants in `user_roles`, scoped to a subtree and/or
//!   expiring; [`can_on`] answers `Allow | Deny(Reason)`, fail-closed; [`can`] is
//!   `can_on` on [`Resource::global`].
//! - W3-04c: a permission with no registry row is denied for every role, owner's `*`
//!   included ([`Reason::Unregistered`]); the owner holds every registered active perm.
//! - [`authorize`] reads the database on every call: no cache, nothing baked into a
//!   token, so a role change applies on the very next request.
//! - Owner safety: only an owner grants, demotes or removes an owner, and the last live
//!   owner can never be demoted or removed.
//! - Every change emits an [`Event`] through [`AuditHook`] on the same connection, so
//!   the audit row commits or rolls back with the change.
//!
//! Every operation runs all its checks before its first write. Use [`in_tx`] to run one
//! in a write transaction that rolls back on any error.

mod check;
mod decide;
mod events;
mod grants;
mod ops;
mod plugin_perms;
mod resource;
mod roles;
mod schema;
mod schema_v2;
mod schema_v3;
mod schema_v4;
mod scopes;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_roles;
#[cfg(test)]
mod tests_v2;
#[cfg(test)]
mod tests_v2_life;
#[cfg(test)]
mod tests_v3;
#[cfg(test)]
mod tests_v3_scope;

use lilith_store::{Conn, Store, Ulid};

pub use check::{active_permissions, authorize, can, live_users, perms_of, role_of, roles};
pub use decide::{can_on, Decision, Reason};
pub use events::{AuditHook, Event, ScopeRef};
pub use grants::{assign_role, revoke_grant, scope_grant, ASSIGN, SCOPE};
pub use ops::{create_first_owner, create_user, remove_user, set_role};
pub use plugin_perms::{
    plugin_namespace, plugin_perms, register_plugin, set_plugin_active, PermDecl,
};
pub use resource::Resource;
pub use roles::{create_role, grant_perm, revoke_perm};
pub use schema::{migrations, BUILTIN, PLUGIN};
pub use schema_v2::{core_namespaces, CORE, CORE_V2};
pub use schema_v3::CORE_V3;
pub use schema_v4::CORE_V4;
pub use scopes::define_scope;

/// The owner role name.
pub const OWNER: &str = "owner";

/// RBAC errors. Every refusal is typed; `Store` wraps database failures.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("forbidden: missing permission {0}")]
    Forbidden(String),
    #[error("only an owner can grant, demote or remove an owner")]
    OwnerOnly,
    #[error("the last owner cannot be demoted or removed")]
    LastOwner,
    #[error("built-in role {0} cannot be edited or deleted")]
    BuiltinRole(String),
    #[error("role {0} already exists")]
    RoleExists(String),
    #[error("unknown role {0}")]
    UnknownRole(String),
    #[error("unknown or removed user {0}")]
    UnknownUser(Ulid),
    #[error("bad name or permission: {0}")]
    Invalid(String),
    #[error("permission {0} is core, foreign or outside the plugin's namespace")]
    PermNotYours(String),
    #[error("first owner refused: users already exist")]
    NotEmpty,
}

/// RBAC result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Run `f` in a write transaction; any error (refusal or store) rolls everything back.
pub fn in_tx<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut refused = None;
    let out = store.write(|c| match f(c) {
        Ok(v) => Ok(v),
        Err(Error::Store(e)) => Err(e),
        Err(e) => {
            refused = Some(e);
            Err(lilith_store::Error::Refused("rbac refusal".into()))
        }
    });
    match (out, refused) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}

/// Lowercase dotted name: `[a-z][a-z0-9_]*` segments joined by `.`, <= 64 chars.
/// `min_segments` is 1 for role names and 2 for permissions.
pub(crate) fn valid_name(s: &str, min_segments: usize) -> bool {
    let segs: Vec<&str> = s.split('.').collect();
    s.len() <= 64
        && segs.len() >= min_segments
        && segs.iter().all(|g| {
            let mut ch = g.chars();
            matches!(ch.next(), Some('a'..='z'))
                && ch.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
        })
}
