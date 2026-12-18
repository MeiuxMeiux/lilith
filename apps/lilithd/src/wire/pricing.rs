//! Pricing plugin wiring (W5-01b): the revision store over a handle walled to `pricing_`
//! (SECURITY-REVIEW-1 P9; each PUT audited on the kernel chain in the same transaction),
//! and the [`PricingHost`] the routes ask: session cookie + `x-csrf-token`, `pricing.edit`
//! read live from RBAC, a kernel token bucket for `POST /quote` (client IP; 429 + `Retry-After`).
//! Routes mount at `/p/pricing/*` through the kernel gate: disabled = 404, rows kept.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::{header, HeaderMap};
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_kernel::limits::{Limit, RateLimit};
use lilith_plugin_pricing::{Books, Caller, Host, Pricing};
use lilith_sdk::Plugin;
use lilith_store::{AuditSink, PluginStore, Store, Ulid};

/// Plugin id (also its permission namespace).
pub const ID: &str = "pricing";
/// Pricing's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "pricing_";
/// Quotes per client: a burst of 20, then one every 3 seconds.
pub const QUOTE_LIMIT: Limit = Limit {
    burst: 20,
    per_sec: 1.0 / 3.0,
};

/// Host services for the pricing routes over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct PricingHost {
    sessions: Sessions,
    store: Store,
    limit: RateLimit,
}

impl PricingHost {
    pub fn new(sessions: Sessions, store: Store, limit: Limit) -> Self {
        let limit = crate::wire::anansi::limiter(limit);
        Self {
            sessions,
            store,
            limit,
        }
    }
}

impl Host for PricingHost {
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

    fn throttle(&self, req: &Request) -> Result<(), u64> {
        self.limit.check(req)
    }

    fn now_ms(&self) -> i64 {
        super::now_ms()
    }
}

/// The audit sink: one kernel chain event on the put's own write connection, after the
/// walled insert (the plugin already sends JSON data).
pub fn audit() -> AuditSink {
    Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data))
}

/// The revision store over `store`: walled to [`PREFIX`], audited to the kernel chain.
pub fn books(store: &Store) -> Books {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("pricing prefix");
    Books::new(handle.with_audit(audit()))
}

/// The pricing plugin over `store`, every route wired.
pub fn plugin(store: &Store, sessions: &Sessions) -> Arc<dyn Plugin> {
    let books = books(store);
    let host = PricingHost::new(sessions.clone(), store.clone(), QUOTE_LIMIT);
    Arc::new(Pricing::new(books, Arc::new(host)))
}
