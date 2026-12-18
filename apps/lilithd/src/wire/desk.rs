//! Desk plugin wiring (W4-09b): the editorial workflow over a store handle walled to
//! `desk_` (SECURITY-REVIEW-1 P9). [`HostGate`] resolves the session cookie and
//! `x-csrf-token`; [`ports`] answers `desk.*` permissions live from RBAC on every call;
//! [`audit`] is the handle's sink, appending on the change's own connection after the
//! walled closure (move + log + audit commit together). Publish writes through content's public API.
//! Routes mount at `/p/desk/*` through the kernel gate: disabled = 404, rows kept.

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_plugin_content::tree::system_clock;
use lilith_plugin_content::Revisions;
use lilith_plugin_desk::{Caller, Desk, DeskPlugin, Gate, Ports};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

/// Plugin id (also its table prefix and permission namespace).
pub const ID: &str = "desk";

/// The desk [`Gate`] over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct HostGate {
    sessions: Sessions,
    store: Store,
}

impl HostGate {
    pub fn new(sessions: Sessions, store: Store) -> Self {
        Self { sessions, store }
    }
}

impl Gate for HostGate {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        let csrf_ok = csrf.is_some_and(|c| ct_eq(c, &csrf_for(token)));
        Some(Caller {
            id: s.user.to_string(),
            csrf_ok,
        })
    }
}

/// Desk's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "desk_";

/// The audit sink: one kernel chain event on the change's own write connection.
pub fn audit() -> AuditSink {
    Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data))
}

/// Live ports over `store`: wall clock, RBAC read per call.
pub fn ports(store: &Store) -> Ports {
    let rs = store.clone();
    Ports {
        clock: Arc::new(super::now_ms),
        can: Arc::new(move |member: &str, perm: &str| {
            let Ok(user) = member.parse::<Ulid>() else {
                return false;
            };
            rs.read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
                .unwrap_or(false)
        }),
    }
}

/// The desk over `store` (content's tree and revisions on the system clock; its
/// publishes feed the W4-05d IndexNow queue like content's own).
pub fn desk(store: &Store, index: &super::Index) -> Desk {
    let tree = super::content::tree(store, index);
    let revs = Revisions::new(store.clone(), system_clock());
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("desk prefix");
    Desk::new(handle.with_audit(audit()), ports(store), tree, revs)
}

/// The desk plugin over `store`, its routes behind [`HostGate`].
pub fn plugin(store: &Store, sessions: &Sessions, index: &super::Index) -> Arc<dyn Plugin> {
    let gate = HostGate::new(sessions.clone(), store.clone());
    Arc::new(DeskPlugin::new(desk(store, index), Arc::new(gate)))
}
