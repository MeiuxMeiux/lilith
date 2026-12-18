//! G9-MOUNT handlers (feature `genart`, OFF by default). Every request: session
//! (extractor) -> plugin enabled (else 404 `genart_off`) -> `genart.use` read live ->
//! CSRF. Agent tokens carry no session cookie and no agent scope names genart, so they
//! never reach these; nothing here reads a secret or touches a cap.
//! - `local`: a procedural background (G9-04) in the product's skin palette (the admin
//!   default the public site wears, dark/default variant; [`palette`]), re-encoded PNG,
//!   $0 and no ledger row (the local path has no `Spend`: nothing to hold or settle).
//! - `generate`: the paid path asks the ledger first (`check`, holds nothing); with no
//!   `<product>.art` cap (missing month cap = $0) it answers 402 with genart's raise hint.
//!   With a cap set it still answers 501 `paid_unwired`: no provider is mounted yet, so no
//!   key is read and no request leaves.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use genart::budget::{art_scope, hint, Spend, SpendError};
use genart::local::background::background;
use genart::local::{Background, Palette};
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_auth::session::Session;
use serde::Deserialize;
use serde_json::json;

use super::genart_routes::{ID, USE};
use super::genart_spend::LedgerSpend;
use crate::perms::role_with;
use crate::skin::settings::{current, Base};
use crate::state::{err, internal, json as reply, AppState};

/// Longest side the HTTP route renders (the plugin allows more; this bounds a request).
pub const MAX_SIDE: u32 = 2048;

type Csrf = Result<CsrfGuard, Refusal>;

/// Enabled, then the live permission, then CSRF; else the response to send
/// (boxed so `Result` stays small, clippy `result_large_err`).
fn gate(st: &AppState, s: &Session, csrf: Csrf) -> Result<(), Box<Response>> {
    if !st.plugins.is_enabled(ID).unwrap_or(false) {
        return Err(Box::new(err(StatusCode::NOT_FOUND, "genart_off")));
    }
    role_with(st, s.user, USE)?;
    csrf.map(drop).map_err(|r| Box::new(r.into_response()))
}

/// The admin default skin's colour tokens as a genart palette: a pack's default variant,
/// or DIY seeds solved dark (as the site sheet). Unreadable settings, an unknown pack or
/// unsolvable seeds fall back to `Palette::default()`; a missing token keeps its default.
pub fn palette(st: &AppState) -> Palette {
    let Ok((settings, _)) = st.store.read(current) else {
        return Palette::default();
    };
    let tokens = match settings.default {
        Base::Pack(id) => crate::skin::fonts()
            .and_then(|f| crate::skin::by_id(&id, &f))
            .ok()
            .map(|p| p.tokens),
        Base::Seeds(seeds) => crate::skin::css::derive_both(&seeds).ok().map(|(dark, _)| {
            let t = dark.tokens.into_iter();
            t.map(|(k, v)| (k.to_string(), v)).collect()
        }),
    };
    tokens.map_or_else(Palette::default, |t| Palette::from_tokens(&t))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocalReq {
    kind: String,
    width: u32,
    height: u32,
    #[serde(default)]
    seed: u64,
}

/// POST /admin/api/genart/local `{kind: gradient|noise|mesh, width, height, seed?}`.
pub async fn local(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    csrf: Csrf,
    body: Bytes,
) -> Response {
    if let Err(r) = gate(&st, &s, csrf) {
        return *r;
    }
    let Ok(q) = serde_json::from_slice::<LocalReq>(&body) else {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "bad_request");
    };
    let kind = match q.kind.as_str() {
        "gradient" => Background::Gradient,
        "noise" => Background::Noise { seed: q.seed },
        "mesh" => Background::Mesh,
        _ => return err(StatusCode::UNPROCESSABLE_ENTITY, "bad_kind"),
    };
    if q.width.max(q.height) > MAX_SIDE {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "too_large");
    }
    let (w, h, p) = (q.width, q.height, palette(&st));
    let png = tokio::task::spawn_blocking(move || background(kind, w, h, &p));
    match png.await {
        Ok(Ok(png)) => {
            let hs = [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "no-store"),
            ];
            (StatusCode::OK, hs, png).into_response()
        }
        Ok(Err(_)) => err(StatusCode::UNPROCESSABLE_ENTITY, "bad_size"),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct GenReq {
    kind: String,
}

/// POST /admin/api/genart/generate `{kind: image|text, ..}`: the paid path.
pub async fn generate(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    csrf: Csrf,
    body: Bytes,
) -> Response {
    if let Err(r) = gate(&st, &s, csrf) {
        return *r;
    }
    let kind = serde_json::from_slice::<GenReq>(&body).map(|q| q.kind);
    if !matches!(kind.as_deref(), Ok("image" | "text")) {
        return err(StatusCode::UNPROCESSABLE_ENTITY, "bad_kind");
    }
    let scope = art_scope(&st.product);
    match LedgerSpend::new(st.ledger.clone()).check(&scope, 0) {
        Err(SpendError::Cap(c)) => reply(
            StatusCode::PAYMENT_REQUIRED,
            json!({ "error": "capped", "scope": scope, "hint": hint(&c), "sent": false }),
        ),
        Err(SpendError::Ledger(e)) => internal(e),
        Ok(()) => err(StatusCode::NOT_IMPLEMENTED, "paid_unwired"),
    }
}
