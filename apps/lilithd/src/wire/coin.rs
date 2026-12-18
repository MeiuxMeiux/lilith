//! Coin plugin wiring (DS-88, rest of DS-23): the service over a store handle walled to
//! `coin_` and audited to the kernel chain, and the [`CoinHost`]: session cookie, live
//! RBAC, the session's step-up, and the plugin's scoped egress built per call from the
//! late-bound [`Wiring`] (secret refs swapped host-side; only hosts the egress registry
//! lists for `coin:repoint` are reachable, none by default, so a repoint answers 502 and
//! nothing leaves). Every `/p/coin` route sits behind a kernel token bucket per client
//! IP ([`LIMIT`], 429 + `Retry-After`). Off by default; a product turns on feature `coin`.
#![cfg(feature = "coin")]

use std::sync::Arc;

use axum::http::{header, HeaderMap};
use axum::Router;
use lilith_auth::session::{from_cookie_header, Session, Sessions};
use lilith_kernel::limits::{Limit, RateLimit};
use lilith_kernel::plugins::ports::SecretEgress;
use lilith_plugin_coin::{CoinWeb, Coins, Host};
use lilith_sdk::caps::{EgressPort, HttpFuture, HttpRequest};
use lilith_sdk::{Manifest, MigrationSrc, Plugin};
use lilith_store::{PluginStore, Store, Ulid};

use super::Wiring;

pub mod fill; // DS-89: coin blocks on site pages get their public face

/// Coin's table prefix (its plugin id plus `_`).
pub const PREFIX: &str = "coin_";
/// Per client IP over every coin route: a burst of 30, then one call per 2 s.
pub const LIMIT: Limit = Limit {
    burst: 30,
    per_sec: 0.5,
};

/// The plugin's egress, scoped to its manifest on each call (the host attaches late).
struct LateEgress(Wiring, Manifest);

impl EgressPort for LateEgress {
    fn send(&self, req: HttpRequest) -> HttpFuture<'_> {
        Box::pin(async move {
            let (_, h) = self.0.get()?;
            let scoped = SecretEgress::new(&h.egress, Some(&h.secrets.0), &h.audit, &self.1);
            scoped.send(req).await
        })
    }
}

/// Host services for the coin routes over lilithd's sessions, store and egress.
#[allow(missing_debug_implementations)] // holds service handles, never printed
pub struct CoinHost {
    sessions: Sessions,
    store: Store,
    egress: LateEgress,
}

impl CoinHost {
    fn session(&self, head: &HeaderMap) -> Option<Session> {
        let cookie = head.get(header::COOKIE)?.to_str().ok()?;
        let token = from_cookie_header(cookie)?;
        self.sessions.resolve(&self.store, token).ok()
    }
}

impl Host for CoinHost {
    fn who(&self, head: &HeaderMap) -> Option<String> {
        self.session(head).map(|s| s.user.to_string())
    }

    fn can(&self, member: &str, perm: &str) -> bool {
        let Ok(user) = member.parse::<Ulid>() else {
            return false;
        };
        self.store
            .read(|c| Ok(crate::perms::allowed(c, user, perm).unwrap_or(false)))
            .unwrap_or(false)
    }

    fn stepped_up(&self, head: &HeaderMap) -> bool {
        self.session(head).is_some_and(|s| s.stepped_up())
    }

    fn egress(&self) -> &dyn EgressPort {
        &self.egress
    }
}

/// The coin plugin with its routes behind the rate limiter.
#[allow(missing_debug_implementations)] // holds service handles
pub struct Limited(CoinWeb, RateLimit);

impl Plugin for Limited {
    fn manifest(&self) -> &'static str {
        self.0.manifest()
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        self.0.migrations()
    }
    fn panels(&self) -> Vec<lilith_sdk::Panel> {
        self.0.panels() // DS-95: li-admin-coin
    }
    fn routes(&self) -> Option<Router> {
        self.0.routes().map(|r| self.1.apply(r))
    }
}

/// The coin plugin over `store`, every route wired and limited.
pub fn plugin(store: &Store, sessions: &Sessions, wiring: &Wiring) -> Arc<dyn Plugin> {
    // PREFIX is a valid constant identifier, so this cannot fail.
    let handle = PluginStore::new(store.clone(), PREFIX).expect("coin prefix");
    let audit: lilith_store::AuditSink =
        Arc::new(|c, e| crate::audit::append_on(c, &e.actor, &e.action, &e.target, &e.data));
    let svc = Coins::new(handle.with_audit(audit), Arc::new(super::now_ms));
    // The manifest is compiled in and checked by the plugin's contract test.
    let (m, _) = Manifest::parse(CoinWeb::default().manifest()).expect("coin manifest");
    let host = CoinHost {
        sessions: sessions.clone(),
        store: store.clone(),
        egress: LateEgress(wiring.clone(), m),
    };
    let web = CoinWeb::new(svc, Arc::new(host));
    Arc::new(Limited(web, super::anansi::limiter(LIMIT)))
}
