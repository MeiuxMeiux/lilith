//! W3-03: the public "add a passkey" paths, for when you cannot sign in on this device.
//! - POST /admin/api/auth/recovery/{begin,finish}: a recovery code adds a passkey
//!   (`Setup::recovery_add_*`): the code is reserved on begin, spent only by a good finish.
//! - POST /admin/api/auth/link/{begin,finish}: a new device redeems an add link (QR).
//!
//! Neither path ever issues or touches a session (no `Set-Cookie`): you sign in afterwards
//! with the new passkey. Both are rate limited by the kernel limiter on client IP AND the
//! presented code, token or challenge; when a session cookie is present, CSRF is required.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use lilith_auth::setup::Error;
use lilith_auth::webauthn::{self, RegisterPublicKeyCredential};
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::account_gate::{limit, CsrfIfSession, LIMIT};
use crate::audit::ChainHook;
use crate::auth::ceremony;
use crate::state::{err, internal, json, AppState};

pub fn routes() -> Router<AppState> {
    let rl = crate::wire::anansi::limiter(LIMIT);
    let a = "/admin/api/auth";
    Router::new()
        .route(&format!("{a}/recovery/begin"), post(recovery_begin))
        .route(&format!("{a}/recovery/finish"), post(recovery_finish))
        .route(&format!("{a}/link/begin"), post(link_begin))
        .route(&format!("{a}/link/finish"), post(link_finish))
        .route_layer(from_fn_with_state(rl, limit))
}

#[derive(Deserialize)]
struct Code {
    code: String,
}

#[derive(Deserialize)]
struct Token {
    token: String,
}

#[derive(Deserialize)]
struct Finish {
    challenge: String,
    credential: RegisterPublicKeyCredential,
    #[serde(default)]
    label: String,
}

fn started(id: Ulid, options: impl serde::Serialize) -> Response {
    json(
        StatusCode::OK,
        json!({ "challenge": id.to_string(), "options": options }),
    )
}

fn refused(e: Error) -> Response {
    match e {
        Error::BadCode | Error::Rbac(_) => err(StatusCode::UNAUTHORIZED, "bad_code"),
        Error::Passkey(webauthn::Error::Reserved) => err(StatusCode::CONFLICT, "code_busy"),
        Error::NotYourCeremony | Error::Passkey(_) => {
            err(StatusCode::BAD_REQUEST, "passkey_refused")
        }
        e => internal(e),
    }
}

/// The finish label, or a default naming how the passkey arrived.
fn label<'a>(f: &'a Finish, dflt: &'a str) -> &'a str {
    Some(f.label.trim())
        .filter(|l| !l.is_empty())
        .unwrap_or(dflt)
}

async fn recovery_begin(
    State(st): State<AppState>,
    _c: CsrfIfSession,
    Json(b): Json<Code>,
) -> Response {
    match st.setup.recovery_add_start(&st.store, &b.code) {
        Ok((id, ccr)) => started(id, ccr),
        Err(e) => refused(e),
    }
}

async fn recovery_finish(
    State(st): State<AppState>,
    _c: CsrfIfSession,
    Json(f): Json<Finish>,
) -> Response {
    let Ok(id) = f.challenge.parse::<Ulid>() else {
        return err(StatusCode::BAD_REQUEST, "bad_challenge");
    };
    let r = st.setup.recovery_add_finish(
        &st.store,
        &ChainHook,
        id,
        &f.credential,
        label(&f, "recovered passkey"),
    );
    match r {
        Ok((_, pk)) => json(StatusCode::OK, json!({ "ok": true, "id": pk.to_string() })),
        Err(e) => refused(e),
    }
}

async fn link_begin(
    State(st): State<AppState>,
    h: HeaderMap,
    _c: CsrfIfSession,
    Json(b): Json<Token>,
) -> Response {
    match ceremony::devices(&st, &h).map(|d| d.redeem_link(&st.store, b.token.trim())) {
        Ok(Ok((id, ccr))) => started(id, ccr),
        Ok(Err(e)) => e.into_response(),
        Err(r) => *r,
    }
}

async fn link_finish(
    State(st): State<AppState>,
    h: HeaderMap,
    _c: CsrfIfSession,
    Json(f): Json<Finish>,
) -> Response {
    let Ok(id) = f.challenge.parse::<Ulid>() else {
        return err(StatusCode::BAD_REQUEST, "bad_challenge");
    };
    let d = match ceremony::devices(&st, &h) {
        Ok(d) => d,
        Err(r) => return *r,
    };
    let r = d.finish_link(
        &st.store,
        &ChainHook,
        id,
        &f.credential,
        label(&f, "linked device"),
    );
    match r {
        Ok(pk) => json(StatusCode::OK, json!({ "ok": true, "id": pk.to_string() })),
        Err(e) => e.into_response(),
    }
}
