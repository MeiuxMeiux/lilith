//! `/skin/choice`: the visitor's override (see `crate::skin::choice`).
//! - GET /skin/choice -> `{choice, user_choice, packs}`
//! - PUT /skin/choice `{skin, mode}`: 403 `user_choice_off` when the admin switched it off;
//!   signed in = CSRF + stored row; signed out = same-origin (`Sec-Fetch-Site`) only.

use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Json, Router};
use lilith_auth::session::http::{CsrfGuard, Refusal};
use lilith_auth::session::Session;
use serde_json::json;

use super::choice::{insert, latest, Choice, COOKIE};
use super::settings::{current, OnOff};
use super::{known, names};
use crate::state::{err, internal, json, AppState};

pub fn routes() -> Router<AppState> {
    Router::new().route("/skin/choice", get(read).put(save))
}

fn on(st: &AppState) -> bool {
    st.store
        .read(|c| {
            Ok(current(c)
                .map(|s| s.0.user_choice == OnOff::On)
                .unwrap_or(true))
        })
        .unwrap_or(true)
}

async fn read(State(st): State<AppState>, s: Option<Extension<Session>>, h: HeaderMap) -> Response {
    let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let mine = match s {
        Some(Extension(s)) => st.store.read(|c| latest(c, &s.user.to_string())),
        None => Ok(None),
    };
    let choice = match mine {
        Ok(m) => m.or_else(|| cookie.and_then(Choice::from_header)),
        Err(e) => return internal(e),
    };
    let packs: Vec<_> = names()
        .into_iter()
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .collect();
    let uc = if on(&st) { "on" } else { "off" };
    json(
        StatusCode::OK,
        json!({ "choice": choice.unwrap_or_default(), "user_choice": uc, "packs": packs }),
    )
}

async fn save(
    State(st): State<AppState>,
    s: Option<Extension<Session>>,
    csrf: std::result::Result<CsrfGuard, Refusal>,
    h: HeaderMap,
    Json(b): Json<Choice>,
) -> Response {
    if !on(&st) {
        return err(StatusCode::FORBIDDEN, "user_choice_off");
    }
    if b.skin.as_deref().is_some_and(|id| !known(id)) {
        return err(StatusCode::BAD_REQUEST, "unknown_skin");
    }
    if let Some(Extension(s)) = s {
        if csrf.is_err() {
            return err(StatusCode::FORBIDDEN, "csrf");
        }
        if let Err(e) = st.store.write(|c| insert(c, &s.user.to_string(), &b)) {
            return internal(e);
        }
    } else if h.get("sec-fetch-site").and_then(|v| v.to_str().ok()) != Some("same-origin") {
        return err(StatusCode::FORBIDDEN, "cross_site");
    }
    let secure = if st.origin.starts_with("https://") {
        "; Secure"
    } else {
        ""
    };
    let set = format!(
        "{COOKIE}={}; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly{secure}",
        b.cookie_value()
    );
    let mut res = json(StatusCode::OK, json!({ "ok": true, "choice": b }));
    if let Ok(v) = HeaderValue::from_str(&set) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
    res
}
