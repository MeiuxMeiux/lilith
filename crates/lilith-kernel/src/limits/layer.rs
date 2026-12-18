//! The axum layer: one token per request from the client-IP bucket and, when an
//! [`AccountId`] extension is set, from the account bucket. Over limit: 429 with
//! `Retry-After` in whole seconds. Nothing about the client is logged.
//!
//! The client IP is the `ConnectInfo<SocketAddr>` peer (serve with
//! `into_make_service_with_connect_info`). `X-Forwarded-For` counts only when that peer
//! is in [`Proxies`] (see [`RateLimit::with_proxies`]; default empty = header ignored).
//! Without a peer, all requests share one "unknown" bucket (fails closed).

use super::bucket::{Buckets, Limit};
use super::clock::Clock;
use super::key::{Hashed, Salt};
use super::proxy::{forwarded, Proxies};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{from_fn_with_state, Next},
    response::{IntoResponse, Response},
    Router,
};
use std::{
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
};

/// Request extension naming the signed-in account; set by auth before this layer runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountId(pub String);

struct Inner {
    salt: Salt,
    proxies: Proxies,
    clock: Arc<dyn Clock>,
    ip: Mutex<Buckets>,
    account: Mutex<Buckets>,
}

/// Shared rate-limit state; clones share buckets.
#[derive(Clone)]
pub struct RateLimit(Arc<Inner>);

impl RateLimit {
    /// Same `limit` for IP and account buckets, each capped at `max_keys` keys.
    pub fn new(salt: Salt, clock: Arc<dyn Clock>, limit: Limit, max_keys: usize) -> Self {
        Self::with_proxies(salt, clock, limit, max_keys, Proxies::default())
    }

    /// As [`RateLimit::new`], keying on the client [`Proxies::client`] resolves: the
    /// peer, or the rightmost untrusted `X-Forwarded-For` hop when the peer is trusted.
    pub fn with_proxies(
        salt: Salt,
        clock: Arc<dyn Clock>,
        limit: Limit,
        max_keys: usize,
        proxies: Proxies,
    ) -> Self {
        Self(Arc::new(Inner {
            salt,
            proxies,
            clock,
            ip: Mutex::new(Buckets::new(limit, max_keys)),
            account: Mutex::new(Buckets::new(limit, max_keys)),
        }))
    }

    /// Mount on `router`'s routes; wrap the result in `http::with_layers` afterwards
    /// so 429s still carry the security headers and a request id.
    pub fn apply(&self, router: Router) -> Router {
        router.layer(from_fn_with_state(self.clone(), limit))
    }

    /// Take a token for this request; `Err(ms)` until the next free token.
    pub fn check(&self, req: &Request) -> Result<(), u64> {
        let now = self.0.clock.now_ms();
        let ip = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map_or_else(
                || Hashed(self.0.salt.digest("ip?", b"")),
                |c| self.0.salt.hash_ip(self.client(c.0.ip(), req)),
            );
        take(&self.0.ip, ip, now)?;
        if let Some(AccountId(id)) = req.extensions().get::<AccountId>() {
            take(&self.0.account, self.0.salt.hash_account(id), now)?;
        }
        Ok(())
    }

    fn client(&self, peer: IpAddr, req: &Request) -> IpAddr {
        if !self.0.proxies.trusts(peer) {
            return peer;
        }
        self.0
            .proxies
            .client(peer, forwarded(req.headers()).as_deref())
    }
}

fn take(b: &Mutex<Buckets>, key: Hashed, now: u64) -> Result<(), u64> {
    match b.lock() {
        Ok(mut g) => g.take(key, now),
        Err(_) => Err(1000),
    }
}

async fn limit(State(rl): State<RateLimit>, req: Request, next: Next) -> Response {
    match rl.check(&req) {
        Ok(()) => next.run(req).await,
        Err(ms) => {
            let secs = ms.div_ceil(1000).max(1);
            let mut res = StatusCode::TOO_MANY_REQUESTS.into_response();
            if let Ok(v) = HeaderValue::from_str(&secs.to_string()) {
                res.headers_mut().insert(header::RETRY_AFTER, v);
            }
            res
        }
    }
}

impl std::fmt::Debug for RateLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RateLimit").finish_non_exhaustive()
    }
}
