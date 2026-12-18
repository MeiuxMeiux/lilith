//! W3-02b2: GET /admin/api/account/ways-in and the live policy (see [`crate::hecate`]).
//! `{count, passkeys, passphrase, recovery_left, health, policy: {available, on, min_len}}`;
//! `available` = built with feature `passphrase`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use lilith_auth::hecate::{ways_in, Policy};
use lilith_auth::session::http::RequireSession;
use serde_json::json;

use crate::state::{internal, json, AppState};

/// The live policy; without the feature the passphrase is simply unavailable.
pub fn live(st: &AppState) -> lilith_store::Result<Policy> {
    #[cfg(feature = "passphrase")]
    return crate::settings::passphrase::policy(st);
    #[cfg(not(feature = "passphrase"))]
    {
        let _ = st;
        Ok(Policy {
            passphrase: false,
            ..Policy::default()
        })
    }
}

pub async fn ways(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    let got = st.store.read(|c| ways_in(c, s.user));
    let (w, p) = match got.and_then(|w| Ok((w, live(&st)?))) {
        Ok(v) => v,
        Err(e) => return internal(e),
    };
    let policy = json!({
        "available": cfg!(feature = "passphrase"),
        "on": p.passphrase,
        "min_len": p.min_len,
    });
    json(
        StatusCode::OK,
        json!({ "count": w.count(), "passkeys": w.passkeys, "passphrase": w.passphrase,
            "recovery_left": w.recovery_left, "health": w.health(), "policy": policy }),
    )
}
