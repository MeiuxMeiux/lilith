//! Route handlers (see `mod.rs` for the contract). Snapshot, seal and restore are
//! blocking work, so run and drill go through `spawn_blocking`.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use super::gate::{json as reply, refuse};
use super::{BackupsWeb, KEY_ACTION};
use crate::keys;

type Web = State<BackupsWeb>;

pub(crate) fn router(w: BackupsWeb) -> Router {
    Router::new()
        .route("/status", get(super::status::status))
        .route("/key", post(key))
        .route("/target", post(super::target::target))
        .route(
            "/run",
            post(|s: Web, h: HeaderMap| blocking(s, h, BackupsWeb::run_now)),
        )
        .route(
            "/drill",
            post(|s: Web, h: HeaderMap| blocking(s, h, BackupsWeb::drill_now)),
        )
        .layer(DefaultBodyLimit::max(4096))
        .with_state(w)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyIn {
    identity: String,
}

async fn key(State(w): State<BackupsWeb>, head: HeaderMap, body: Bytes) -> Response {
    let user = match w.owner(&head, true) {
        Ok(u) => u.to_string(),
        Err(r) => return *r,
    };
    let Ok(k) = serde_json::from_slice::<KeyIn>(&body) else {
        return refuse(StatusCode::BAD_REQUEST, "identity_json");
    };
    let sealer = w.host.sealer();
    let audit = |c: &lilith_store::Conn<'_>, i: &keys::KeyInfo| {
        let data = json!({ "recipient": i.recipient }).to_string();
        w.host.audit(c, &user, KEY_ACTION, "backups_keys", &data)
    };
    match keys::put(
        &w.store,
        &*sealer,
        &user,
        w.host.now_ms(),
        &k.identity,
        audit,
    ) {
        Ok(i) => reply(
            StatusCode::OK,
            &json!({ "recipient": i.recipient, "last4": i.last4 }),
        ),
        Err(crate::Error::Config(_)) => refuse(StatusCode::BAD_REQUEST, "not_an_age_identity"),
        Err(_) => refuse(StatusCode::INTERNAL_SERVER_ERROR, "key_not_saved"),
    }
}

async fn blocking(
    State(w): State<BackupsWeb>,
    head: HeaderMap,
    go: fn(&BackupsWeb, &str) -> Response,
) -> Response {
    let user = match w.owner(&head, true) {
        Ok(u) => u.to_string(),
        Err(r) => return *r,
    };
    tokio::task::spawn_blocking(move || go(&w, &user))
        .await
        .unwrap_or_else(|_| refuse(StatusCode::INTERNAL_SERVER_ERROR, "worker"))
}
