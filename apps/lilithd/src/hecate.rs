//! W3-02b2: Hecate over HTTP (lilith-auth `hecate`).
//! - GET /admin/api/account/ways-in ([`crate::hecate_ways`]).
//! - PUT /admin/api/account/passphrase `{passphrase}` and DELETE (CSRF + step-up; the last
//!   way in -> 409 `last_way_in`; switched off -> 403 `passphrase_off`)
//! - POST /admin/api/auth/passphrase: the public sign-in ([`crate::hecate_sign_in`]).
//!
//! The policy (owner switch) is read live per request ([`crate::settings::passphrase`]).

use axum::routing::get;
use axum::Router;

pub use crate::hecate_ways::live;
use crate::hecate_ways::ways;
use crate::state::AppState;

/// REL-09 rows for `perms::table()`, chained there only when built with feature
/// `passphrase` (off by default: a default build mounts passkey sign-in only).
pub const PASSPHRASE_ROUTES: &str = "\
POST /admin/api/auth/passphrase public:passphrase sign-in (policy switch, rate limit)
PUT /admin/api/account/passphrase session:own passphrase (step-up)
DELETE /admin/api/account/passphrase session:own passphrase (step-up)
GET /admin/api/settings/passphrase perm:settings.passphrase
PUT /admin/api/settings/passphrase perm:settings.passphrase";

pub fn routes() -> Router<AppState> {
    let r = Router::new().route("/admin/api/account/ways-in", get(ways));
    #[cfg(feature = "passphrase")]
    let r = r
        .route(
            "/admin/api/account/passphrase",
            axum::routing::put(phrase::set).delete(phrase::remove),
        )
        .merge(crate::hecate_sign_in::routes());
    r
}

#[cfg(feature = "passphrase")]
pub(crate) mod phrase {
    use std::sync::Arc;

    use axum::extract::State;
    use axum::http::{header, StatusCode};
    use axum::response::Response;
    use axum::Json;
    use lilith_auth::hecate::{Error, Passphrases};
    use lilith_auth::session::http::{CsrfGuard, RequireStepUp};
    use lilith_auth::webauthn::SystemClock;
    use lilith_store::Ulid;
    use serde::Deserialize;
    use serde_json::json;

    use crate::audit::append_on;
    use crate::state::{err, internal, json, AppState};

    /// A passphrase service under the live policy. Refusals are boxed (clippy
    /// `result_large_err`, as in [`crate::state::role_with`]).
    pub fn service(st: &AppState) -> Result<Passphrases, Box<Response>> {
        let p = super::live(st).map_err(|e| Box::new(internal(e)))?;
        Ok(Passphrases::new(p, Arc::new(SystemClock)))
    }

    /// 429 with `Retry-After` in whole seconds (at least 1).
    pub fn too_many(ms: u64, what: &'static str) -> Response {
        let mut res = err(StatusCode::TOO_MANY_REQUESTS, what);
        if let Ok(v) = ms.div_ceil(1000).max(1).to_string().parse() {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        res
    }

    /// Every Hecate refusal as a fixed code. `lock_ms` sizes the lock's `Retry-After`.
    pub fn refusal(e: Error, lock_ms: i64) -> Response {
        let bad = |what| err(StatusCode::BAD_REQUEST, what);
        match e {
            Error::Disabled => err(StatusCode::FORBIDDEN, "passphrase_off"),
            Error::StepUp => err(StatusCode::UNAUTHORIZED, "step_up"),
            Error::TooShort(n) => json(
                StatusCode::BAD_REQUEST,
                json!({ "error": "too_short", "min": n }),
            ),
            Error::TooLong => bad("too_long"),
            Error::BadPassphrase => err(StatusCode::UNAUTHORIZED, "bad_passphrase"),
            Error::Locked => too_many(lock_ms.unsigned_abs(), "locked"),
            Error::LastWayIn => err(StatusCode::CONFLICT, "last_way_in"),
            other => internal(other),
        }
    }

    /// Append `action` by `user` to the audit chain (no phrase, no detail).
    pub fn audit(st: &AppState, user: Ulid, action: &str) -> Result<(), Box<Response>> {
        let u = user.to_string();
        let w = st.store.write(|c| append_on(c, &u, action, &u, "{}"));
        w.map_err(|e| Box::new(internal(e)))
    }

    fn done(r: Result<(), Error>, st: &AppState, user: Ulid, action: &str) -> Response {
        match r
            .map_err(|e| Box::new(refusal(e, 0)))
            .and_then(|()| audit(st, user, action))
        {
            Ok(()) => json(StatusCode::OK, json!({ "ok": true })),
            Err(r) => *r,
        }
    }

    #[derive(Deserialize)]
    pub struct Set {
        passphrase: String,
    }

    pub async fn set(
        State(st): State<AppState>,
        _c: CsrfGuard,
        RequireStepUp(s): RequireStepUp,
        Json(b): Json<Set>,
    ) -> Response {
        match service(&st) {
            Ok(p) => done(
                p.set(&st.store, &s, &b.passphrase),
                &st,
                s.user,
                "auth.passphrase_set",
            ),
            Err(r) => *r,
        }
    }

    pub async fn remove(
        State(st): State<AppState>,
        _c: CsrfGuard,
        RequireStepUp(s): RequireStepUp,
    ) -> Response {
        match service(&st) {
            Ok(p) => done(
                p.remove(&st.store, &s),
                &st,
                s.user,
                "auth.passphrase_removed",
            ),
            Err(r) => *r,
        }
    }
}
