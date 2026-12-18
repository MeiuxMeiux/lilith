//! W3-02b2: POST /admin/api/auth/passphrase `{user, passphrase}`, the public passphrase
//! sign-in. Rate limited by the kernel limiter on the client IP AND the target account
//! (one IP cannot spray accounts, many IPs cannot hammer one): over [`LIMIT`] -> 429
//! `rate_limited`. The IP is the trusted-proxy client ([`crate::wire::anansi::limiter`]);
//! the account bucket keys on the parsed ULID, so case variants share one bucket.
//! On success it issues the normal `__Host-` session (a presented old session is revoked,
//! as with a passkey). A wrong phrase, an unknown, removed or unparseable user and a user
//! without a passphrase all answer 401 `bad_passphrase` after the same derivation; a
//! locked passphrase answers 429 `locked`; the owner's switch off answers 403.

use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use lilith_auth::webauthn::SignIn;
use lilith_kernel::limits::{AccountId, Limit, RateLimit};
use lilith_store::Ulid;
use serde::Deserialize;

use crate::hecate::phrase::{audit, refusal, service, too_many};
use crate::state::{err, internal, AppState};

/// Sign-in tries per client: a burst of 10, then one a minute.
pub const LIMIT: Limit = Limit {
    burst: 10,
    per_sec: 1.0 / 60.0,
};

pub fn routes() -> Router<AppState> {
    let rl = crate::wire::anansi::limiter(LIMIT);
    Router::new()
        .route("/admin/api/auth/passphrase", post(sign_in))
        .route_layer(from_fn_with_state(rl, limit))
}

/// Largest sign-in body (a 1024-character passphrase in 4-byte UTF-8 plus the id).
const MAX_BODY: usize = 8 * 1024;

/// The account bucket key: the canonical ULID of `user`, or `None` when it does not parse
/// (no real account to protect; such a try still pays the IP bucket and the derivation).
fn account_key(user: &str) -> Option<String> {
    user.trim().parse::<Ulid>().ok().map(|u| u.to_string())
}

/// Buffer the small body, name the target account (parsed `user`) in the kernel's
/// `AccountId` extension, then take one token from the IP and account buckets.
async fn limit(State(rl): State<RateLimit>, req: Request, next: Next) -> Response {
    let (mut parts, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return err(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    };
    let user = serde_json::from_slice::<serde_json::Value>(&bytes)
        .ok()
        .and_then(|v| account_key(v.get("user")?.as_str()?));
    if let Some(id) = user {
        parts.extensions.insert(AccountId(id));
    }
    let req = Request::from_parts(parts, Body::from(bytes));
    match rl.check(&req) {
        Ok(()) => next.run(req).await,
        Err(ms) => too_many(ms, "rate_limited"),
    }
}

#[derive(Deserialize)]
struct Sign {
    user: String,
    passphrase: String,
}

async fn sign_in(State(st): State<AppState>, h: HeaderMap, Json(b): Json<Sign>) -> Response {
    let p = match service(&st) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    // An unparseable id still pays the derivation (same shape, same cost).
    let user = b
        .user
        .trim()
        .parse::<Ulid>()
        .unwrap_or_else(|_| Ulid::new());
    if let Err(e) = p.verify(&st.store, user, &b.passphrase) {
        return refusal(e, p.policy.lock_ms);
    }
    // Sessions only reads `user`; no passkey started this one (no device link).
    let who = SignIn {
        user,
        passkey: Ulid::new(),
    };
    let prev = crate::auth::token(&h);
    match st
        .sessions
        .sign_in(&st.store, who, "passphrase", prev.as_deref())
    {
        Ok(i) => match audit(&st, user, "auth.passphrase_sign_in") {
            Ok(()) => crate::auth::issued(&i),
            Err(r) => *r,
        },
        Err(lilith_auth::session::Error::Unknown) => {
            err(StatusCode::UNAUTHORIZED, "bad_passphrase")
        }
        Err(e) => internal(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::ConnectInfo;
    use lilith_kernel::limits::{Salt, SystemClock};
    use std::net::SocketAddr;
    use std::sync::Arc;

    #[test]
    fn ulid_variants_share_one_account_bucket() {
        let id = Ulid::new().to_string();
        let one = Limit {
            burst: 1,
            per_sec: 1e-9,
        };
        let rl = RateLimit::new(Salt::generate(), Arc::new(SystemClock), one, 64);
        let try_as = |user: &str, ip: u8| {
            let mut req = Request::new(Body::empty());
            let peer = SocketAddr::from(([10, 0, 0, ip], 1));
            req.extensions_mut().insert(ConnectInfo(peer));
            req.extensions_mut()
                .insert(AccountId(account_key(user).unwrap()));
            rl.check(&req)
        };
        assert!(try_as(&id, 1).is_ok());
        for (n, v) in [id.to_lowercase(), format!("  {id}\n")].iter().enumerate() {
            assert_eq!(account_key(v).as_deref(), Some(id.as_str()));
            assert!(
                try_as(v, 2 + n as u8).is_err(),
                "variant {v:?} is a new bucket"
            );
        }
        assert!(try_as(&Ulid::new().to_string(), 9).is_ok());
        assert_eq!(account_key("not-a-ulid"), None);
    }
}
