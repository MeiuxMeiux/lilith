//! Live wiring for Ariadne spaces (W3-05a): one `rbac::can_on` per gated panel (never a
//! token claim), the user's role preset, and their own re-pinned landing space.
//!
//! A panel is the resource `admin/<panel id>` under its space (`ancestors = [space]`),
//! so a grant scoped to `admin/<space>` opens that whole space and one scoped to
//! `admin/<panel>` opens that panel only. Pins are revisions in the additive
//! `admin_nav_landing` (insert only; the newest row per user is live).

use lilith_auth::rbac::{self, Resource};
use lilith_store::migrate::{Error as MigrateError, Migration};
use lilith_store::{params, Conn, Ulid};
use serde_json::Value;

use super::spaces::{view, Catalog, View};
use crate::state::AppState;

/// RBAC scope kind of admin panels and spaces.
pub const SCOPE_KIND: &str = "admin";

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS admin_nav_landing (
    user TEXT NOT NULL,
    rev INTEGER NOT NULL,
    space TEXT NOT NULL,
    saved_ms INTEGER NOT NULL,
    PRIMARY KEY (user, rev)
);";

/// Additive: per-user landing pins as revisions.
pub fn migration() -> Result<Migration, MigrateError> {
    Migration::new("lilithd-nav", 1, SCHEMA)
}

/// The RBAC resource of a nav panel.
pub fn resource(panel: &Value) -> Resource {
    let id = panel["id"].as_str().unwrap_or("");
    let space = panel["space"].as_str().unwrap_or("");
    Resource::new(SCOPE_KIND, id, &[space])
}

/// May `user` open `panel` right now? Ungated panels: any user (the caller decides
/// whether they have a shell at all).
pub fn may(c: &Conn<'_>, user: Ulid, panel: &Value) -> rbac::Result<bool> {
    let Some(perm) = panel["perm"].as_str().filter(|p| !p.is_empty()) else {
        return Ok(true);
    };
    Ok(rbac::can_on(c, user, perm, &resource(panel))?.is_allow())
}

/// The user's newest pinned landing space, if any.
pub fn pin(c: &Conn<'_>, user: Ulid) -> rbac::Result<Option<String>> {
    let q = "SELECT space FROM admin_nav_landing WHERE user = ?1 ORDER BY rev DESC LIMIT 1";
    Ok(c.opt::<(String,)>(q, [user.to_string()])?.map(|r| r.0))
}

/// Record a new pin revision (never updates or deletes a row).
pub fn set_pin(c: &Conn<'_>, user: Ulid, space: &str) -> rbac::Result<()> {
    let q = "INSERT INTO admin_nav_landing (user, rev, space, saved_ms)
        VALUES (?1, (SELECT COALESCE(MAX(rev), 0) + 1 FROM admin_nav_landing WHERE user = ?1),
        ?2, CAST(unixepoch('subsec') * 1000 AS INTEGER))";
    c.execute(q, params![user.to_string(), space])?;
    Ok(())
}

/// The user's view of `cat`, every gated panel checked live. A check that errors fails
/// the whole view (never silently allowed or hidden).
pub fn view_for(c: &Conn<'_>, user: Ulid, cat: &Catalog) -> rbac::Result<View> {
    let role = rbac::role_of(c, user)?;
    let pinned = pin(c, user)?;
    let mut failed = None;
    let v = view(
        cat,
        |p| match may(c, user, p) {
            Ok(ok) => ok,
            Err(e) => {
                failed.get_or_insert(e);
                false
            }
        },
        &role,
        pinned.as_deref(),
    );
    failed.map_or(Ok(v), Err)
}

/// The `/admin` page gate: does `user` have at least one space? Errors refuse.
pub fn has_shell(st: AppState) -> crate::ui::Gate {
    std::sync::Arc::new(move |user| {
        let Ok(cat) = super::catalog(&st) else {
            return false;
        };
        let v = st.store.read(|c| Ok(view_for(c, user, &cat)));
        matches!(v, Ok(Ok(View::Shell(_))))
    })
}
