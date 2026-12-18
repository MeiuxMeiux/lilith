//! First-owner setup routes (A2-05): the link printed at boot carries the token in the
//! URL fragment; the page posts it here. Finishing registers the passkey and signs in.
//! [`owner_link`] backs the product binary's `setup-link [--recovery]` subcommand.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::{Json, Router};
use lilith_auth::setup::Error;
use lilith_auth::webauthn::{RegisterPublicKeyCredential, SignIn};
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::audit::ChainHook;
use crate::state::{err, internal, json, AppState};

/// Routes: setup begin/finish (no session exists yet; the link token is the proof).
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/setup/begin", post(begin))
        .route("/admin/api/setup/finish", post(finish))
}

/// DS-21: the owner link, minted on demand by the operator. Setup unfinished: the link
/// this boot minted (it superseded older ones). Owner exists: refused unless `recovery`,
/// which mints an audited 30-minute owner recovery link (adds a passkey to the owner).
/// The token is only in the returned string: print it once, never log it.
pub fn owner_link(b: &crate::Booted, recovery: bool) -> Result<String, String> {
    if let Some(link) = &b.setup_link {
        return Ok(link.clone());
    }
    if !recovery {
        return Err(
            "an owner exists; pass --recovery to mint an audited owner recovery link".into(),
        );
    }
    let st = &b.state;
    let m = st.setup.mint_recovery(&st.store, &ChainHook);
    let m = m.map_err(|e| e.to_string())?;
    Ok(format!("{}/admin/setup#{}", st.origin, m.token))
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
        Error::Unknown | Error::Used | Error::Expired | Error::NoOwner => {
            err(StatusCode::GONE, "setup_link_dead")
        }
        Error::OwnerExists => err(StatusCode::CONFLICT, "owner_exists"),
        Error::BadName => err(StatusCode::BAD_REQUEST, "bad_name"),
        Error::NotYourCeremony | Error::Passkey(_) => {
            err(StatusCode::BAD_REQUEST, "passkey_refused")
        }
        e => internal(e),
    }
}

async fn begin(State(st): State<AppState>, Json(b): Json<Begin>) -> Response {
    match st
        .setup
        .redeem_setup(&st.store, &ChainHook, &b.token, &b.name)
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
    let label = if f.label.trim().is_empty() {
        "first passkey"
    } else {
        f.label.trim()
    };
    let (user, passkey) =
        match st
            .setup
            .finish_setup(&st.store, &ChainHook, id, &f.credential, label)
        {
            Ok(v) => v,
            Err(e) => return refused(e),
        };
    match st
        .devices
        .sign_in(&st.store, SignIn { user, passkey }, "admin", None)
    {
        // BETA-E2E-01b: the ceremony just proved the passkey; the session starts stepped
        // up so the owner's recovery codes can issue right away.
        Ok(i) => match st.sessions.mark_setup_step_up(&st.store, i.id) {
            Ok(()) => crate::auth::issued(&i),
            Err(e) => internal(e),
        },
        Err(e) => internal(e),
    }
}
