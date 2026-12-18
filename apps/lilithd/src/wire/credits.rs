//! Credits plugin wiring (W5-05b): the service over a store handle walled to `credits_`
//! (SECURITY-REVIEW-1 P9), and the [`Host`] the
//! routes ask: session cookie + `x-csrf-token`, `credits.grant` read live from RBAC,
//! membership from lilith-auth, the plugin's saved settings read on every request (caps
//! and daily grants; no route raises one). Admin grants land on the kernel audit chain
//! in the same transaction. Routes mount at `/p/credits/*` through the kernel gate:
//! disabled = 404, rows kept.

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use lilith_auth::rbac;
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_plugin_credits::{Caller, Config, Credits, CreditsWeb, Host};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

/// Plugin id (also its table prefix, permission namespace and settings key).
pub const ID: &str = "credits";

/// Host services for the credits routes over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct CreditsHost {
    sessions: Sessions,
    store: Store,
}

impl CreditsHost {
    pub fn new(sessions: Sessions, store: Store) -> Self {
        Self { sessions, store }
    }
}

impl Host for CreditsHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        Some(Caller {
            id: s.user.to_string(),
            csrf_ok: csrf.is_some_and(|c| ct_eq(c, &csrf_for(token))),
        })
    }

    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }

    fn is_member(&self, id: &str) -> bool {
        let Ok(user) = id.parse::<Ulid>() else {
            return false;
        };
        matches!(
            self.store.read(|c| Ok(rbac::role_of(c, user).is_ok())),
            Ok(true)
        )
    }

    fn settings(&self) -> Option<String> {
        let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1
                 ORDER BY rev DESC LIMIT 1";
        self.store
            .read(|c| c.opt::<(String,)>(q, [ID]))
            .ok()
            .flatten()
            .map(|r| r.0)
    }
}

/// Credits' table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "credits_";

/// The audit sink: one kernel chain event on the grant's own write connection, after
/// the walled change (the plugin already sends JSON data).
pub fn audit() -> AuditSink {
    Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data))
}

/// The service over `store`: walled to [`PREFIX`], audited to the kernel chain.
pub fn service(store: &Store) -> Credits {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("credits prefix");
    Credits::new(handle.with_audit(audit()), Config::default())
}

/// The credits plugin over `store`, every route wired.
pub fn plugin(store: &Store, sessions: &Sessions) -> Arc<dyn Plugin> {
    let host = CreditsHost::new(sessions.clone(), store.clone());
    Arc::new(CreditsWeb::new(service(store), Arc::new(host)))
}
