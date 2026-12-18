//! `POST /p/licensing/lease {key, device}`: an app trades a typed key for a signed lease.
//! Public (the app has no session); the host's anansi row caps size and rate. The answer
//! is the lease text, checked offline with the public key. Every bad key (typo, unknown,
//! revoked, expired) gets the same refusal, so the route says nothing about which keys
//! exist; only a working key learns that its seats are full.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::routes::{fail, no_store};
use crate::Error;

/// Signs a lease for (typed key, device): the host runs `issue::lease` in the plugin's
/// scoped context, one call at a time so two devices cannot share the last seat.
pub type Leaser = Arc<dyn Fn(&str, &str) -> Result<String, Error> + Send + Sync>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    key: String,
    device: String,
}

pub fn router(leaser: Leaser) -> Router {
    Router::new()
        .route("/lease", post(lease))
        .with_state(leaser)
}

async fn lease(State(leaser): State<Leaser>, body: Bytes) -> Response {
    let Ok(ask) = serde_json::from_slice::<Ask>(&body) else {
        return fail(StatusCode::BAD_REQUEST, "body");
    };
    match leaser(&ask.key, &ask.device) {
        Ok(text) => no_store(StatusCode::OK, json!({"ok": true, "lease": text})),
        Err(Error::Invalid(m)) => fail(StatusCode::BAD_REQUEST, m),
        Err(Error::Key(_) | Error::UnknownKey | Error::Revoked | Error::KeyExpired) => {
            fail(StatusCode::FORBIDDEN, "refused")
        }
        Err(Error::SeatsFull) => fail(StatusCode::CONFLICT, "seats_full"),
        Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "store"),
    }
}
