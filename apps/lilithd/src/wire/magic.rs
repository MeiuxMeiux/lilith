//! DD-16: member magic-link sign-in over `lilith_auth::magic` (non-`/p/` routes).
//! - `POST /admin/api/auth/magic` `{email}`: kernel limiter on the trusted client IP, then
//!   the per-address + per-IP limits in the table (429 `rate_limited`). Every allowed
//!   request answers 202 with the same [`NEUTRAL`] text; only a real member's link is
//!   queued as transactional mail (mail's own test mode still holds it).
//! - `POST /admin/api/auth/magic/redeem` `{token}`: one use; a presented session is
//!   revoked and a new `__Host-` session issued; any failure is 401 `bad_link`.
//! - The link carries the token in the fragment (`/sign-in#<token>`), so it never
//!   reaches a server log or a Referer; that page POSTs it to `redeem`.
//! - [`seed_staff_roles`]: dispatcher/supervisor/helper from the runs plugin's table.
//!
//! Mounted beside members (lib.rs); [`member_migrations`] in boot; [`seed_boot`] after boot.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Json, Router};
use lilith_auth::magic::{Error, Link, Magic, Policy, NEUTRAL};
use lilith_auth::webauthn::SystemClock;
use serde::Deserialize;
use serde_json::json;

use crate::account_gate::{limit, LIMIT};
use crate::state::{err, internal, json as reply, AppState};
use crate::wire::Wiring;

type St = (AppState, Wiring);

/// The magic-link service over the app's sessions.
pub fn service(st: &AppState) -> Magic {
    Magic::new(
        Policy::default(),
        Arc::new(SystemClock),
        st.sessions.clone(),
    )
}

#[path = "magic_boot.rs"]
mod boot;
pub use boot::{member_migrations, seed_boot, MAGIC_ROUTES};

pub fn routes(b: &crate::Booted) -> Router {
    let (st, w) = (b.state.clone(), b.wiring.clone());
    let rl = crate::wire::anansi::limiter(LIMIT);
    Router::new()
        .route("/admin/api/auth/magic", post(request))
        .route("/admin/api/auth/magic/redeem", post(redeem))
        .route_layer(from_fn_with_state(rl, limit))
        .with_state((st, w))
}

#[derive(Deserialize)]
struct Ask {
    email: String,
}

#[derive(Deserialize)]
struct Redeem {
    token: String,
}

async fn request(
    State((st, w)): State<St>,
    ci: Option<Extension<ConnectInfo<SocketAddr>>>,
    Json(b): Json<Ask>,
) -> Response {
    let ip = crate::auth::gate::issuer_ip(ci.as_ref().map(|e| &e.0)); // "ip:?" in-process
    match service(&st).request(&st.store, &b.email, &ip) {
        Ok(r) => {
            if let Some(l) = r.link {
                if let Err(e) = send(&w, &st.origin, &b.email, &l) {
                    tracing::warn!(error = %e, "magic link mail not queued");
                }
            }
            reply(
                StatusCode::ACCEPTED,
                json!({ "ok": true, "message": NEUTRAL }),
            )
        }
        Err(Error::Limited) => err(StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
        Err(Error::BadAddress) => err(StatusCode::BAD_REQUEST, "bad_address"),
        Err(e) => internal(e),
    }
}

async fn redeem(State((st, _)): State<St>, h: HeaderMap, Json(b): Json<Redeem>) -> Response {
    let prev = crate::auth::token(&h);
    match service(&st).redeem(&st.store, b.token.trim(), "link", prev.as_deref()) {
        Ok(i) => crate::auth::issued(&i),
        Err(Error::Invalid) => err(StatusCode::UNAUTHORIZED, "bad_link"),
        Err(e) => internal(e),
    }
}

#[cfg(not(feature = "mail"))]
fn send(_: &Wiring, _: &str, _: &str, _: &Link) -> Result<(), String> {
    Err("mail is not compiled in".into())
}

/// Queue the link (transactional, idem key = link expiry + user; never the token).
#[cfg(feature = "mail")]
fn send(w: &Wiring, origin: &str, to: &str, l: &Link) -> Result<(), String> {
    use lilith_plugin_mail::lists::VaultSealer;
    use lilith_plugin_mail::send::outbox::insert;
    use lilith_plugin_mail::send::{Message, Status, Stream};
    let (plugins, host) = w.get()?;
    let scoped = plugins
        .scoped(crate::wire::mail::ID, host)
        .map_err(|e| format!("mail off: {e}"))?;
    let ctx = scoped.ctx();
    let sealer = VaultSealer::from_ctx(&ctx).map_err(|e| e.to_string())?;
    let domain = lilith_plugin_mail::send::from::domain(&ctx).map_err(|e| e.to_string())?;
    let text = format!(
        "Use this link within 15 minutes to sign in. It works once.\n\n\
         {origin}/sign-in#{}\n\nDid not ask for it? Ignore this mail.\n",
        l.token
    );
    let m = Message {
        idem_key: format!("auth.magic.{}.{}", l.user, l.expires_ms),
        stream: Stream::Transactional,
        to: to.trim().to_string(),
        from: format!("no-reply@{}", domain.as_deref().unwrap_or("localhost")),
        subject: "Your sign-in link".into(),
        text,
        html: None,
        headers: Vec::new(),
        unsub: None,
    };
    let now = l.expires_ms - Policy::default().ttl_ms;
    insert(&ctx, &sealer, &m, (Status::Queued, None), now).map_err(|e| e.to_string())?;
    Ok(())
}

/// Seed staff roles (`lilith_plugin_runs::roles::ROLES`: dispatcher, supervisor, helper)
/// as `owner`, idempotent. Returns the permissions skipped until their plugin registers.
pub fn seed_staff_roles(
    st: &AppState,
    owner: lilith_store::Ulid,
    table: &[(&str, &[&str])],
) -> Result<Vec<String>, String> {
    use lilith_auth::magic::run_roles::seed_roles;
    let hook = crate::audit::ChainHook;
    lilith_auth::rbac::in_tx(&st.store, |c| seed_roles(c, &hook, owner, table))
        .map_err(|e| e.to_string())
}
