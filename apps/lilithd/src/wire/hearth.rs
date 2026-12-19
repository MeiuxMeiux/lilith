//! HEARTH-02: the pre-owner wizard gate. The first-run wizard is never a public page:
//! it exists only when the tray started lilithd with `--hearth` (main mints a per-boot
//! token, memory only, printed once to the tray's pipe), only while no owner exists
//! (checked live in the database on every request), only from a loopback peer with no
//! proxy or tunnel headers, and only with that token in `x-hearth-token`. Any miss is a
//! plain 404, so a probe cannot tell "off" from "wrong token" from "owner exists".
//! The setup link stays the fallback for headless installs.

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::state::AppState;

#[path = "hearth_owner.rs"]
mod owner;

/// The request header carrying this boot's wizard token.
pub const HEADER: &str = "x-hearth-token";

/// Headers a reverse proxy or tunnel adds: their presence means "not the local tray".
const PROXIED: [&str; 5] = [
    "forwarded",
    "x-forwarded-for",
    "x-real-ip",
    "cf-connecting-ip",
    "true-client-ip",
];

/// This boot's gate. Default = off (every wizard route is a 404). Holds only the token's
/// SHA-256, never the token; a new boot is a new gate, so an old boot's token fails.
#[derive(Clone, Default)]
pub struct Gate(Arc<OnceLock<([u8; 32], String)>>);

impl std::fmt::Debug for Gate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let on = self.0.get().is_some();
        f.debug_struct("Gate").field("on", &on).finish()
    }
}

fn digest(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

impl Gate {
    /// Turn the wizard on for this boot (`listen` = the bound address, for the doctor rows).
    /// The token is in the returned string only: hand it to the tray once, never log it.
    /// `Ok(None)` = already on (the first token stands).
    pub fn enable(&self, listen: &str) -> Result<Option<String>, String> {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(|e| format!("hearth token: {e}"))?;
        let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
        let set = self.0.set((digest(&token), listen.to_string()));
        Ok(set.is_ok().then_some(token))
    }

    /// Constant-time match of a presented token; always false while the gate is off.
    fn admits(&self, presented: Option<&str>) -> bool {
        let (Some((want, _)), Some(t)) = (self.0.get(), presented) else {
            return false;
        };
        let got = digest(t);
        want.iter()
            .zip(got.iter())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0
    }
}

fn local(req: &Request) -> bool {
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>();
    peer.is_some_and(|c| c.0.ip().is_loopback())
}

fn proxied(h: &HeaderMap) -> bool {
    PROXIED.iter().any(|p| h.contains_key(*p))
}

/// Cheap checks first; the owner lookup (fails closed on a store error) runs last.
fn admitted(st: &AppState, gate: &Gate, req: &Request) -> bool {
    let token = req.headers().get(HEADER).and_then(|v| v.to_str().ok());
    local(req)
        && !proxied(req.headers())
        && gate.admits(token)
        && st.setup.needs_setup(&st.store).unwrap_or(false)
}

async fn guard(State((st, gate)): State<(AppState, Gate)>, req: Request, next: Next) -> Response {
    if !admitted(&st, &gate, &req) {
        return StatusCode::NOT_FOUND.into_response();
    }
    next.run(req).await
}

/// The wizard's state probe; HEARTH-03 adds the screens' API under the same gate.
async fn state() -> Response {
    Json(json!({ "wizard": "open", "owner": false })).into_response()
}

/// HEARTH-06: step 0's readiness rows; `ok` = nothing failed (warnings may continue).
async fn doctor(State((st, gate)): State<(AppState, Gate)>) -> Response {
    let listen = gate.0.get().map(|(_, l)| l.as_str()).unwrap_or_default();
    let rows = super::hearth_doctor::rows(listen, &st.data);
    let ok = rows.iter().all(|r| r.status != "fail");
    Json(json!({ "ok": ok, "checks": rows })).into_response()
}

/// Rows for `perms::table()`: no session exists yet; the gate is the whole check, and it
/// answers 404 to every method while closed (route_perms skips its 405 probe on these).
pub const ROUTES: &str = "\
GET /hearth/api/state public:hearth token, loopback, no proxy headers, no owner (else 404)
GET /hearth/api/doctor public:hearth token, loopback, no proxy headers, no owner (else 404)
POST /hearth/api/owner public:hearth token, loopback, no proxy headers, no owner (else 404)";

/// Wizard routes under `/hearth/api`, every one behind [`guard`].
pub fn routes(b: &crate::Booted) -> Router {
    let gate = (b.state.clone(), b.wiring.hearth().clone());
    let link = owner::token_of(b.setup_link.as_deref());
    Router::new()
        .route(
            "/hearth/api/owner",
            post(move || async move { owner::reply(link.as_deref()) }),
        )
        .route("/hearth/api/state", get(state))
        .route("/hearth/api/doctor", get(doctor))
        .route_layer(from_fn_with_state(gate.clone(), guard))
        .with_state(gate)
}
