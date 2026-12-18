//! Invite redemption (OH-39): the `/admin/invite#<token>` page posts the token here.
//! `begin` {token, name} burns the invite (lilith-auth `Setup::redeem_invite`: minter
//! re-checked live, user created with the invite's role) and answers creation options;
//! `finish` saves the passkey (an owner invite becomes owner only here) and signs in.
//! Passkey only: no passphrase path. No session exists yet; the token is the proof.

use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use lilith_auth::rbac;
use lilith_auth::setup::Error;
use lilith_auth::webauthn::{RegisterPublicKeyCredential, SignIn};
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::account_gate::{limit, LIMIT};
use crate::audit::ChainHook;
use crate::state::{err, internal, json, AppState};

/// Route lines for the `perms::ROUTES` chain (one line in perms.rs, pending OH-04).
pub const INVITE_ROUTES: &str = "\
POST /admin/api/invites/redeem/begin public:one-time invite link (token in the body)
POST /admin/api/invites/redeem/finish public:invite passkey ceremony, signs in
GET /admin/invite public:invite page";

/// Routes: begin + finish (public; the invite token is the proof), behind the account
/// limiter (per client and per token or challenge), like magic links and sign-up.
pub fn routes() -> Router<AppState> {
    let rl = crate::wire::anansi::limiter(LIMIT);
    Router::new()
        .route("/admin/api/invites/redeem/begin", post(begin))
        .route("/admin/api/invites/redeem/finish", post(finish))
        .route_layer(from_fn_with_state(rl, limit))
}

#[derive(Debug, Deserialize)]
struct Begin {
    token: String,
    name: String,
}

#[derive(Debug, Deserialize)]
struct Finish {
    challenge: String,
    credential: RegisterPublicKeyCredential,
    #[serde(default)]
    label: String,
}

fn refused(e: Error) -> Response {
    match e {
        Error::Unknown => err(StatusCode::NOT_FOUND, "invite_unknown"),
        Error::Used => err(StatusCode::CONFLICT, "invite_used"),
        Error::Expired => err(StatusCode::GONE, "invite_expired"),
        Error::OwnerInvite
        | Error::Rbac(rbac::Error::Forbidden(_) | rbac::Error::UnknownRole(_)) => {
            err(StatusCode::FORBIDDEN, "invite_refused")
        }
        Error::BadName => err(StatusCode::BAD_REQUEST, "bad_name"),
        Error::NotYourCeremony | Error::Passkey(_) => {
            err(StatusCode::BAD_REQUEST, "passkey_refused")
        }
        e => internal(e),
    }
}

async fn begin(State(st): State<AppState>, Json(b): Json<Begin>) -> Response {
    let token = b.token.trim();
    match st
        .setup
        .redeem_invite(&st.store, &ChainHook, token, &b.name)
    {
        Ok((id, ccr)) => json(
            StatusCode::OK,
            json!({ "challenge": id.to_string(), "options": ccr }),
        ),
        Err(e) => refused(e),
    }
}

async fn finish(State(st): State<AppState>, Json(f): Json<Finish>) -> Response {
    let Ok(id) = f.challenge.parse::<Ulid>() else {
        return err(StatusCode::BAD_REQUEST, "bad_challenge");
    };
    let label = match f.label.trim() {
        "" => "first passkey",
        l => l,
    };
    let done = st
        .setup
        .finish_invite(&st.store, &ChainHook, id, &f.credential, label);
    let (user, passkey) = match done {
        Ok(v) => v,
        Err(e) => return refused(e),
    };
    match st
        .devices
        .sign_in(&st.store, SignIn { user, passkey }, "admin", None)
    {
        Ok(i) => crate::auth::issued(&i),
        Err(e) => internal(e),
    }
}
