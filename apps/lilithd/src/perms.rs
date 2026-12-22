//! W3-04b: every route but `/p/*`: `METHOD path perm:<id>|session:<why>|public:<why>` (tested).

use crate::state::{err, internal, AppState};
use axum::http::StatusCode;
use axum::response::Response;
use lilith_auth::rbac::{self, Error as E, Resource};
use lilith_store::{Conn, Ulid};

#[path = "perms_routes.rs"]
mod routes;
pub use routes::ROUTES;
/// DS-24 skin feedback rows (kept apart: `perms_routes.rs` is at its line cap).
pub const SKIN_ROUTES: &str = "\
GET /skin/feedback public:visitor CSRF token for flavor feedback (empty signed out)
POST /skin/feedback public:flavor feedback (same-origin; CSRF when signed in)
GET /admin/api/skin/feedback perm:settings.edit
POST /admin/api/skin/feedback/{id}/done perm:settings.edit";
/// DS-49 idea -> roadmap, DS-61 roadmap voting, DS-64 onboarding rows (same reason).
pub const ROADMAP_ROUTES: &str = "\
POST /admin/api/tickets/{id}/roadmap session:live perm tickets.triage, CSRF (plugin; 404 when off)
GET /admin/api/roadmap/items session:live perm roadmap.vote, private items with roadmap.manage (plugin; 404 when off)
POST /admin/api/roadmap/items/{id}/vote session:live perm roadmap.vote, CSRF, one per account (plugin; 404 when off)
PUT /admin/api/roadmap/items/{id}/public session:live perm roadmap.manage, CSRF (plugin; 404 when off)
GET /admin/api/roadmap/voting session:live perm roadmap.manage (plugin; 404 when off)
PUT /admin/api/roadmap/voting session:live perm roadmap.manage, CSRF (plugin; 404 when off)
GET /admin/api/onboarding session:live perm settings.edit sees steps (others none)
POST /admin/api/onboarding/dismiss session:live perm settings.edit, CSRF, own flag";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    Perm(String),
    Session(String),
    Public(String),
}
/// [`ROUTES`] parsed: `(METHOD, path, need)`; a malformed or blank line panics (a code bug).
pub fn table() -> Vec<(String, String, Need)> {
    let row = |l: &str| {
        let [m, p, n]: [&str; 3] = l.splitn(3, ' ').collect::<Vec<_>>().try_into().ok()?;
        let need = match n.split_once(':')? {
            ("perm", id) => Need::Perm(id.into()),
            ("session", why) => Need::Session(why.into()),
            ("public", why) => Need::Public(why.into()),
            _ => return None,
        };
        Some((m.to_string(), p.to_string(), need))
    };
    let bad = |l: &str| row(l).unwrap_or_else(|| panic!("bad route line: {l}"));
    let lines = ROUTES.lines().chain(SKIN_ROUTES.lines()); // `\` swallows the first newline
    let lines = lines
        .chain(ROADMAP_ROUTES.lines())
        .chain(crate::people::OWNER_ROUTES.lines())
        .chain(crate::people::REMOVE_ROUTES.lines())
        .chain(crate::wire::agents::AGENT_ROUTES.lines())
        .chain(crate::wire::invite_redeem::INVITE_ROUTES.lines())
        .chain(crate::wire::magic::MAGIC_ROUTES.lines())
        .chain(crate::wire::pay_stripe_routes::ROUTES.lines())
        .chain(crate::wire::readiness::ROUTES.lines())
        .chain(crate::admin::audit::ROUTES.lines())
        .chain(crate::auth::origins::ROUTES.lines())
        .chain(crate::auth::app_handoff::ROUTES.lines())
        .chain(crate::wire::hearth::ROUTES.lines());
    #[cfg(feature = "passphrase")]
    let lines = lines.chain(crate::hecate::PASSPHRASE_ROUTES.lines());
    #[cfg(feature = "content")]
    let lines = lines.chain(crate::plugins::starters::ROUTES.lines()); // HEARTH-04
    lines.map(bad).collect()
}
/// `rbac::can_on` on the global resource; an unregistered perm (a code bug) is logged.
pub fn allowed(c: &Conn<'_>, user: Ulid, perm: &str) -> rbac::Result<bool> {
    let d = rbac::can_on(c, user, perm, &Resource::global())?;
    if d == rbac::Decision::Deny(rbac::Reason::Unregistered) {
        tracing::error!(perm, "route permission is not registered");
    }
    Ok(d.is_allow())
}
/// The user's role when they hold `perm` now ([`allowed`]); else a boxed 403 (or 500).
pub fn role_with(st: &AppState, user: Ulid, perm: &str) -> Result<String, Box<Response>> {
    let r = st.store.read(|c| {
        Ok(allowed(c, user, perm).and_then(|ok| match ok {
            true => rbac::role_of(c, user),
            false => Err(E::Forbidden(perm.into())),
        }))
    });
    r.map_err(|e| Box::new(internal(e)))?.map_err(|e| match e {
        E::Forbidden(_) | E::UnknownUser(_) => Box::new(err(StatusCode::FORBIDDEN, "forbidden")),
        e => Box::new(internal(e)),
    })
}
