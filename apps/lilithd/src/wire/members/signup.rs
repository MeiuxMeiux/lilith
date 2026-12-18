//! Public sign-up. `begin` is a public form: Anansi (full stack, see `wire::anansi`) runs
//! first, then the kernel limiter; a trap or spam gets Anansi's fake `{"ok":true}` (no
//! challenge, so nothing to finish). CSRF only when a session rides along.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use lilith_auth::members::{signups_open, SignUp};
use lilith_auth::webauthn::RegisterPublicKeyCredential;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use super::{refused, service, Hook};
use crate::account_gate::{limit, CsrfIfSession, LIMIT};
use crate::state::{err, internal, json, AppState};
use crate::wire::anansi::GUARD_HEADER;

pub(super) fn routes() -> Router<AppState> {
    let rl = crate::wire::anansi::limiter(LIMIT);
    Router::new()
        .route("/admin/api/auth/sign-up/begin", get(fields).post(begin))
        .route("/admin/api/auth/sign-up/finish", post(finish))
        .route_layer(from_fn_with_state(rl, limit))
}

/// 404 unless sign-up is open right now.
fn closed(st: &AppState) -> Option<Response> {
    match st.store.read(|c| Ok(signups_open(c))) {
        Ok(Ok(true)) => None,
        Ok(Ok(false)) => Some(err(StatusCode::NOT_FOUND, "not_found")),
        Ok(Err(e)) => Some(refused(e)),
        Err(e) => Some(internal(e)),
    }
}

/// The hidden fields the form must post back (`_t`, `_n`, empty honeypot `website`).
async fn fields(State(st): State<AppState>, h: HeaderMap) -> Response {
    if let Some(r) = closed(&st) {
        return r;
    }
    let raw = h
        .get(GUARD_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let mut f: serde_json::Map<String, serde_json::Value> = form_urlencoded::parse(raw.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned().into()))
        .collect();
    f.insert("website".into(), "".into());
    json(StatusCode::OK, json!({ "fields": f }))
}

async fn begin(State(st): State<AppState>, _c: CsrfIfSession, body: Bytes) -> Response {
    if let Some(r) = closed(&st) {
        return r;
    }
    let mut form = SignUp::default();
    for (k, v) in form_urlencoded::parse(&body) {
        match &*k {
            "handle" => form.handle = v.into_owned(),
            "display_name" => form.display_name = v.into_owned(),
            "email" if !v.trim().is_empty() => form.email = Some(v.into_owned()),
            _ => {}
        }
    }
    match service(&st).start_signup(&st.store, &Hook, &form) {
        Ok((id, ccr)) => json(
            StatusCode::OK,
            json!({ "ok": true, "challenge": id.to_string(), "options": ccr }),
        ),
        Err(e) => refused(e),
    }
}

#[derive(Deserialize)]
struct Finish {
    challenge: String,
    credential: RegisterPublicKeyCredential,
    #[serde(default)]
    label: String,
}

async fn finish(State(st): State<AppState>, _c: CsrfIfSession, Json(f): Json<Finish>) -> Response {
    let Ok(id) = f.challenge.parse::<Ulid>() else {
        return err(StatusCode::BAD_REQUEST, "bad_challenge");
    };
    let label = Some(f.label.trim()).filter(|l| !l.is_empty());
    let r = service(&st).finish_signup(
        &st.store,
        &Hook,
        id,
        &f.credential,
        label.unwrap_or("passkey"),
    );
    match r {
        Ok((user, _)) => json(
            StatusCode::OK,
            json!({ "ok": true, "user": user.to_string() }),
        ),
        Err(e) => refused(e),
    }
}
