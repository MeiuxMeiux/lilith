//! DD-16 mount helpers for [`super`]: the route lines, the migration order, the boot seed.

use lilith_store::migrate::Migration;

use crate::state::AppState;

/// The routes, for the [`crate::perms::ROUTES`] chain (one line in perms.rs).
pub const MAGIC_ROUTES: &str = "\
POST /admin/api/auth/magic public:member sign-in link request (neutral 202, rate-limited)
POST /admin/api/auth/magic/redeem public:one-use sign-in link redeem (new session)";

/// The members migrations, then the magic-link and app-handoff tables (both reference `users`).
pub fn member_migrations() -> Result<Vec<Migration>, String> {
    let s = |e: lilith_store::migrate::Error| e.to_string();
    let mut m = lilith_auth::members::migrations().map_err(s)?;
    m.extend(lilith_auth::magic::migrations().map_err(s)?);
    m.extend(lilith_auth::app_handoff::migrations().map_err(s)?);
    Ok(m)
}

/// Seed the staff roles as the oldest live owner, once setup is done (before that: next
/// boot). Idempotent; a failure is logged and never stops the boot.
#[cfg(feature = "runs")]
pub fn seed_boot(st: &AppState) {
    let sql = "SELECT id FROM users WHERE role = ?1 AND deleted_at IS NULL ORDER BY id LIMIT 1";
    let owner: Result<Option<(lilith_store::Ulid,)>, _> =
        st.store.read(|c| c.opt(sql, [lilith_auth::rbac::OWNER]));
    let table = lilith_plugin_runs::roles::ROLES;
    match owner {
        Ok(Some((o,))) => match super::seed_staff_roles(st, o, table) {
            Ok(skipped) if !skipped.is_empty() => {
                tracing::info!(?skipped, "staff roles: permissions waiting on their plugin")
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "staff roles not seeded"),
        },
        Ok(None) => {}
        Err(e) => tracing::warn!(error = %e, "staff roles: owner lookup failed"),
    }
}

/// Without the runs plugin there are no staff roles to seed.
#[cfg(not(feature = "runs"))]
pub fn seed_boot(_: &AppState) {}
