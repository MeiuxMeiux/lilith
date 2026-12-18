//! DD-12W Stripe routes over [`super::pay_stripe`]:
//! - GET /admin/api/pay/stripe -> {provider, enabled, test_mode, key, webhook, webhook_set}
//!   (perm settings.edit; names and flags only, never a value or a tail)
//! - POST /pay/stripe/webhook (public; the signature is the auth) -> {outcome}
//!   503 {error: stripe_off} until the mode's API key AND webhook secret are in the vault;
//!   otherwise lilith-pay's verdict: bad/stale/malformed signature 400 and nothing touched.
//!
//! Test mode unless the readiness switch [`LIVE`] is on, so an unkeyed or fresh install can
//! never reach a live key. The ledger is handed in ([`routes_with`]); checkout shares it.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_auth::session::http::RequireSession;
use lilith_pay::stripe::{webhook_name, MemSeen, Outcome, Seen, Webhook};
use lilith_pay::{Ledger, MemLedger};
use lilith_vault::Vault;
use serde_json::json;

use super::pay_stripe::{key_set, status, VaultSigner};
use super::Wiring;
use crate::perms::role_with;
use crate::state::{json as reply, AppState};
use crate::Booted;

/// Readiness switch that moves Stripe to live keys (absent or off = test mode).
pub const LIVE: &str = "pay.stripe.live";
pub const STATUS: &str = "/admin/api/pay/stripe";
pub const WEBHOOK: &str = "/pay/stripe/webhook";
const PERM: &str = "settings.edit";

/// Rows for `perms::table()` (to chain where the routes are mounted).
pub const ROUTES: &str = "\
GET /admin/api/pay/stripe session:live perm settings.edit
POST /pay/stripe/webhook public:Stripe webhook (the signature is the auth; 503 until keyed)";

#[derive(Clone)]
struct Pay {
    app: AppState,
    vault: Arc<Vault>,
    wiring: Wiring,
    ledger: Arc<dyn Ledger>,
    seen: Arc<dyn Seen>,
}

/// Test mode unless the owner turned the live switch on.
pub fn test_mode(st: &AppState) -> bool {
    !super::readiness::is_on(st, LIVE)
}

/// Mounted routes over an empty in-memory ledger (checkout supplies the shared one).
pub fn routes(b: &Booted) -> Router {
    routes_with(b, Arc::new(MemLedger::new()))
}

pub fn routes_with(b: &Booted, ledger: Arc<dyn Ledger>) -> Router {
    let p = Pay {
        app: b.state.clone(),
        vault: b.vault.clone(),
        wiring: b.wiring.clone(),
        ledger,
        seen: Arc::new(MemSeen::default()),
    };
    Router::new()
        .route(STATUS, get(admin_status))
        .route(WEBHOOK, post(webhook))
        .with_state(p)
}

async fn admin_status(State(p): State<Pay>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&p.app, s.user, PERM) {
        return *r;
    }
    let test = test_mode(&p.app);
    let mut v = status(&p.vault, test);
    let hook = webhook_name(test);
    v["webhook"] = json!(hook);
    v["webhook_set"] = json!(matches!(p.vault.meta(hook), Ok(Some(_))));
    reply(StatusCode::OK, v)
}

fn outcome(o: Outcome) -> &'static str {
    match o {
        Outcome::BadSignature => "bad_signature",
        Outcome::Stale => "stale",
        Outcome::Malformed => "malformed",
        Outcome::Duplicate => "duplicate",
        Outcome::Ignored => "ignored",
        Outcome::Applied => "applied",
        Outcome::Refused(_) => "refused",
    }
}

async fn webhook(State(p): State<Pay>, headers: HeaderMap, body: Bytes) -> Response {
    let test = test_mode(&p.app);
    let hook = webhook_name(test);
    let hook_set = matches!(p.vault.meta(hook), Ok(Some(_)));
    if !key_set(&p.vault, test) || !hook_set {
        return reply(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({"error": "stripe_off"}),
        );
    }
    let sig = headers
        .get("stripe-signature")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let signer = VaultSigner {
        wiring: p.wiring.clone(),
        name: hook,
    };
    let wh = Webhook {
        ledger: p.ledger.clone(),
        seen: p.seen.clone(),
        test_mode: test,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let v = wh.handle(&signer, sig, &body, now);
    let code = StatusCode::from_u16(v.status).unwrap_or(StatusCode::BAD_REQUEST);
    reply(code, json!({ "outcome": outcome(v.outcome) }))
}
