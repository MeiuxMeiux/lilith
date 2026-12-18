//! SEC-A7: the kernel limiter on passkey sign-in and step-up. One token per request from
//! the client-IP bucket and from an account bucket keyed on who the request names: the
//! session user (step-up) or the assertion's `userHandle` (sign-in finish; begin is
//! anonymous, IP only). Over limit: 429 `rate_limited` + `Retry-After`. No proof of work:
//! a passkey ceremony is already a user gesture, and Anansi's `auth` kind adds the
//! per-IP/subnet/global caps above this one (wire/anansi.rs).

use std::net::SocketAddr;

use axum::body::{to_bytes, Body};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use lilith_auth::session::Session;
use lilith_kernel::limits::{AccountId, Limit, RateLimit};

use crate::state::err;

/// Tries per client and per account: a burst of 20 (10 begin+finish pairs), then one
/// every 30 seconds.
pub const LIMIT: Limit = Limit {
    burst: 20,
    per_sec: 1.0 / 30.0,
};

/// Anansi rows for these routes, appended to `wire::anansi::POLICY`: `auth` kind (size
/// cap + rate, an honest 413/429), caps above [`LIMIT`] so a single client meets the
/// kernel's answer first; the subnet and global caps bound a spread-out flood. Every row
/// sets all three: an omitted cap falls back to Anansi's form default (subnet 20).
pub const ANANSI: &str = r#"
[routes."/admin/api/auth/sign-in/begin"]
kind = "auth"
max_bytes = 4096
pad_ms = 0
rate = { ip = { burst = 40, per_sec = 0.1 }, subnet = { burst = 160, per_sec = 0.5 }, global = { burst = 1600, per_sec = 10.0 } }
[routes."/admin/api/auth/sign-in/finish"]
kind = "auth"
max_bytes = 65536
pad_ms = 0
rate = { ip = { burst = 40, per_sec = 0.1 }, subnet = { burst = 160, per_sec = 0.5 }, global = { burst = 1600, per_sec = 10.0 } }
[routes."/admin/api/auth/step-up/begin"]
kind = "auth"
max_bytes = 4096
pad_ms = 0
rate = { ip = { burst = 40, per_sec = 0.1 }, subnet = { burst = 160, per_sec = 0.5 }, global = { burst = 1600, per_sec = 10.0 } }
"#;

/// A fresh limiter (own salt) for one router.
pub fn rate() -> RateLimit {
    crate::wire::anansi::limiter(LIMIT)
}

/// Largest assertion body accepted on these routes.
const MAX_BODY: usize = 64 * 1024;

/// Name the account (session user, else `credential.response.userHandle`), then take a
/// token from the IP and account buckets.
pub async fn limit(State(rl): State<RateLimit>, req: Request, next: Next) -> Response {
    let (mut parts, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return err(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    };
    let account = match parts.extensions.get::<Session>() {
        Some(s) => Some(format!("user:{}", s.user)),
        None => serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|v| {
                let h = v.pointer("/credential/response/userHandle")?.as_str()?;
                Some(format!(
                    "handle:{}",
                    h.chars().take(128).collect::<String>()
                ))
            }),
    };
    if let Some(a) = account {
        parts.extensions.insert(AccountId(a));
    }
    let req = Request::from_parts(parts, Body::from(bytes));
    match rl.check(&req) {
        Ok(()) => next.run(req).await,
        Err(ms) => too_many("rate_limited", ms.div_ceil(1000).max(1)),
    }
}

/// A 429 with `Retry-After: secs`.
pub fn too_many(code: &'static str, secs: u64) -> Response {
    let mut res = err(StatusCode::TOO_MANY_REQUESTS, code);
    if let Ok(v) = secs.to_string().parse() {
        res.headers_mut().insert(header::RETRY_AFTER, v);
    }
    res
}

/// The challenge issuer for an anonymous sign-in: the client IP (Anansi has already
/// rewritten `ConnectInfo` to the trusted-proxy client); `ip:?` without one.
pub fn issuer_ip(c: Option<&ConnectInfo<SocketAddr>>) -> String {
    c.map_or_else(|| "ip:?".into(), |c| format!("ip:{}", c.0.ip()))
}
