//! DS-24 feedback routes (see `crate::skin::votes`).
//! - POST /skin/feedback `{skin, rating?, shortlist, pick, comment?}`: signed in = CSRF,
//!   signed out = same-origin (`Sec-Fetch-Site`) + the `li_fb` visitor cookie (minted here).
//!   400 `bad_feedback`, 429 `too_many` past the per-visitor cap. GET -> `{csrf}` (signed
//!   in; `""` signed out) so the island can send the token; CORS keeps it same-origin.
//! - GET /admin/api/skin/feedback -> `{todos}` (settings.edit)
//! - POST /admin/api/skin/feedback/{id}/done (settings.edit + CSRF)

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_auth::session::Session;
use lilith_store::Ulid;
use serde_json::json;

use super::votes::{done, insert, todos, Feedback, COOKIE};
use crate::perms::role_with;
use crate::settings::skin::PERM;
use crate::state::{err, internal, json, AppState};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/skin/feedback", post(save).get(token))
        .route("/admin/api/skin/feedback", get(list))
        .route("/admin/api/skin/feedback/{id}/done", post(mark))
}

/// The `li_fb` id in a `Cookie` header, if it is a well-formed ULID.
fn visitor_cookie(h: &HeaderMap) -> Option<String> {
    let raw = h.get(header::COOKIE)?.to_str().ok()?;
    let v = raw
        .split(';')
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)?
        .1;
    v.parse::<Ulid>().ok().map(|u| u.to_string())
}

async fn save(
    State(st): State<AppState>,
    s: Option<Extension<Session>>,
    csrf: std::result::Result<CsrfGuard, Refusal>,
    h: HeaderMap,
    Json(b): Json<Feedback>,
) -> Response {
    let Some(f) = b.clean() else {
        return err(StatusCode::BAD_REQUEST, "bad_feedback");
    };
    let mut mint = None;
    let visitor = if let Some(Extension(s)) = s {
        if csrf.is_err() {
            return err(StatusCode::FORBIDDEN, "csrf");
        }
        format!("u:{}", s.user)
    } else if h.get("sec-fetch-site").and_then(|v| v.to_str().ok()) != Some("same-origin") {
        return err(StatusCode::FORBIDDEN, "cross_site");
    } else {
        let id = visitor_cookie(&h).unwrap_or_else(|| {
            let id = Ulid::new().to_string();
            mint = Some(id.clone());
            id
        });
        format!("v:{id}")
    };
    match st.store.write(|c| insert(c, &visitor, &f)) {
        Ok(true) => {}
        Ok(false) => return err(StatusCode::TOO_MANY_REQUESTS, "too_many"),
        Err(e) => return internal(e),
    }
    let mut res = json(StatusCode::OK, json!({ "ok": true }));
    if let Some(id) = mint {
        let secure = if st.origin.starts_with("https://") {
            "; Secure"
        } else {
            ""
        };
        let set =
            format!("{COOKIE}={id}; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly{secure}");
        if let Ok(v) = HeaderValue::from_str(&set) {
            res.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    res
}

async fn token(s: Option<Extension<Session>>) -> Response {
    let csrf = s.map_or_else(String::new, |Extension(s)| s.csrf());
    json(StatusCode::OK, json!({ "csrf": csrf }))
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    match st.store.read(|c| todos(c, 500)) {
        Ok(t) => json(StatusCode::OK, json!({ "todos": t })),
        Err(e) => internal(e),
    }
}

async fn mark(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _csrf: CsrfGuard,
    Path(id): Path<i64>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    match st.store.write(|c| done(c, id)) {
        Ok(true) => json(StatusCode::OK, json!({ "ok": true })),
        Ok(false) => err(StatusCode::NOT_FOUND, "no_feedback"),
        Err(e) => internal(e),
    }
}
