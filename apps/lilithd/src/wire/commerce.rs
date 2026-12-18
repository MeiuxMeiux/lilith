//! Commerce plugin wiring (W5-03c): the shop over the host store and the [`Host`] the
//! routes ask: session cookie + `x-csrf-token` + the session's 5-minute step-up, RBAC
//! read live, the plugin's saved settings on every request, a kernel token bucket for
//! public writes, and Anansi judging the public checkout form ([`bot`]).
//! The shop holds a walled store handle ([`walled`], SECURITY-REVIEW-1 P9); staff writes
//! land on the kernel audit chain in the same transaction. Payment stays
//! with the recorded/manual flow: no provider, no egress. Mounted at `/p/commerce/*`.

use std::sync::Arc;

use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap};
use lilith_anansi::Anansi;
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Sessions, CSRF_HEADER};
use lilith_kernel::config::Loaded;
use lilith_kernel::limits::{Limit, RateLimit, SystemClock};
use lilith_plugin_commerce::{Bot, Caller, CommerceWeb, Host};
use lilith_sdk::Plugin;
use lilith_store::{Store, Ulid};

#[path = "commerce_bot.rs"]
pub mod bot;
#[path = "commerce_receipt.rs"]
pub mod receipt;
#[path = "commerce_store.rs"]
pub mod walled;

pub use walled::shop;

/// Plugin id (also its table prefix, permission namespace and settings key).
pub const ID: &str = "commerce";
/// Public writes per client: a burst of 30, then one every 2 seconds.
pub const WRITE_LIMIT: Limit = Limit {
    burst: 30,
    per_sec: 0.5,
};

/// Host services for the commerce routes over lilithd's sessions and store.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct CommerceHost {
    sessions: Sessions,
    store: Store,
    limit: RateLimit,
    guard: Anansi,
}

impl CommerceHost {
    pub fn new(sessions: Sessions, store: Store) -> Result<Self, String> {
        let guard = bot::build(&store)?;
        let clock = Arc::new(SystemClock);
        let limit = crate::wire::anansi::limiter_on(clock, WRITE_LIMIT);
        Ok(Self {
            sessions,
            store,
            limit,
            guard,
        })
    }
}

impl Host for CommerceHost {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        let s = self.sessions.resolve(&self.store, token).ok()?;
        let csrf = head.get(CSRF_HEADER).and_then(|v| v.to_str().ok());
        Some(Caller {
            id: s.user.to_string(),
            csrf_ok: csrf.is_some_and(|c| ct_eq(c, &csrf_for(token))),
            stepped_up: s.stepped_up(),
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

    fn settings(&self) -> Option<String> {
        let q = "SELECT json FROM plugin_settings_revs WHERE plugin = ?1
                 ORDER BY rev DESC LIMIT 1";
        let row = self.store.read(|c| c.opt::<(String,)>(q, [ID]));
        row.ok().flatten().map(|r| r.0)
    }

    fn throttle(&self, req: &Request) -> Result<(), u64> {
        self.limit.check(req)
    }

    fn form(&self) -> Vec<(String, String)> {
        bot::form(&self.guard)
    }

    fn bot(&self, head: &Parts, fields: &[(String, String)]) -> Bot {
        bot::judge(&self.guard, head, fields)
    }

    fn token(&self) -> Option<String> {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).ok()?;
        Some(b.iter().map(|x| format!("{x:02x}")).collect())
    }
}

/// The commerce plugin over `store`, every route wired (bare migrations if the guard
/// cannot be built, which only a malformed embedded policy could cause). Paid and refund
/// receipts relay into mail after each write ([`receipt`], W5-04b).
pub fn plugin(
    store: &Store,
    sessions: &Sessions,
    wiring: &super::Wiring,
    loaded: &Loaded,
    listen: &str,
) -> Arc<dyn Plugin> {
    let shop = shop(store);
    match CommerceHost::new(sessions.clone(), store.clone()) {
        Ok(host) => {
            let rx = receipt::build(&shop, wiring, loaded, listen);
            receipt::wrap(Arc::new(CommerceWeb::new(shop, Arc::new(host))), rx)
        }
        Err(e) => {
            tracing::error!(error = %e, "commerce guard failed; routes off");
            Arc::new(lilith_plugin_commerce::CommercePlugin)
        }
    }
}
