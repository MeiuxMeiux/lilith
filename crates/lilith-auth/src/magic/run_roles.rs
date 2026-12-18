//! Staff roles for scheduled runs (DD-16) over RBAC v3: seeded custom roles, and extra
//! grants scoped to one run's subtree that expire when the run day ends.
//!
//! The role table (names and permissions) is data owned by the runs plugin; this module
//! only applies it. Seeding is idempotent and additive: a missing role is created, a
//! missing permission granted; nothing is revoked. A permission that is not registered
//! and active yet (its plugin is off) is skipped and picked up by the next seed.

use lilith_store::{Conn, Ulid};

use crate::rbac::{
    self, active_permissions, assign_role, can_on, create_role, define_scope, grant_perm,
    AuditHook, Decision, Resource,
};

/// The RBAC v3 subtree kind of a run.
pub const RUN_SCOPE: &str = "run";

/// Create or top up each `(role, perms)`; returns the permissions skipped as inactive.
/// `actor` needs `roles.manage` and must hold every permission handed out.
pub fn seed_roles(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    table: &[(&str, &[&str])],
) -> rbac::Result<Vec<String>> {
    let active = active_permissions(c)?;
    let have: Vec<String> = rbac::roles(c)?.into_iter().map(|r| r.0).collect();
    let mut skipped = Vec::new();
    for (role, perms) in table {
        let (on, off): (Vec<&str>, Vec<&str>) =
            perms.iter().partition(|p| active.iter().any(|a| a == *p));
        skipped.extend(off.iter().map(|p| format!("{role}:{p}")));
        if have.iter().any(|h| h == role) {
            for p in on {
                grant_perm(c, hook, actor, role, p)?;
            }
        } else {
            create_role(c, hook, actor, role, &on)?;
        }
    }
    Ok(skipped)
}

/// Give `user` `role` on `run` only, until `until_ms` (the end of the run day, unix ms).
/// Registers the run's subtree root first. `actor` needs `roles.assign` + `roles.scope`.
pub fn grant_for_run(
    c: &Conn<'_>,
    hook: &dyn AuditHook,
    actor: Ulid,
    user: Ulid,
    role: &str,
    run: &str,
    until_ms: i64,
) -> rbac::Result<Ulid> {
    define_scope(c, hook, actor, RUN_SCOPE, run)?;
    assign_role(
        c,
        hook,
        actor,
        user,
        role,
        Some((RUN_SCOPE, run)),
        Some(until_ms),
    )
}

/// The resource for a check on `run` (a run is its own subtree root).
pub fn run_resource(run: &str) -> Resource {
    Resource::new(RUN_SCOPE, run, &[])
}

/// Live decision: may `user` use `perm` on `run` now?
pub fn on_run(c: &Conn<'_>, user: Ulid, perm: &str, run: &str) -> rbac::Result<Decision> {
    can_on(c, user, perm, &run_resource(run))
}
