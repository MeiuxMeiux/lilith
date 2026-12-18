//! Echo routes (mounted at `/p/echo` by the kernel gate; disabled = 404):
//! `GET /og/{file}` card PNG (`<hash>.png`, immutable), `GET /qr` QR SVG ([`qr_data`]),
//! `GET /embed/{hash}` the one framable page, `POST /shares` mint (session + csrf +
//! `echo.share`), `DELETE /shares/{id}` revoke (own links; `echo.share.manage` for any),
//! `GET /s/{token}` 303 to the target. Share responses carry `Cache-Control: no-store`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::share::{same_site, ShareError};
use crate::{embed, Echo};

/// Who is calling: user id and whether the csrf header matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// The host's auth: session + csrf from headers, permissions checked live.
pub trait Gate: Send + Sync {
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
    fn can(&self, user: &str, perm: &str) -> bool;
}

/// The permission that mints and revokes share tokens.
pub const SHARE_PERM: &str = "echo.share";
/// The permission that revokes anyone's share link (others: their own only).
pub const SHARE_MANAGE_PERM: &str = "echo.share.manage";

pub fn router(echo: Arc<Echo>) -> Router {
    Router::new()
        .route("/og/{file}", get(og))
        .route("/qr", get(qr))
        .route("/embed/{hash}", get(embed::page))
        .route("/shares", post(mint))
        .route("/shares/{id}", delete(revoke))
        .route("/s/{token}", get(resolve))
        .with_state(echo)
}

fn no_store(code: StatusCode, body: impl IntoResponse) -> Response {
    (code, [(header::CACHE_CONTROL, "no-store")], body).into_response()
}

async fn og(State(e): State<Arc<Echo>>, Path(file): Path<String>) -> Response {
    let Some(hash) = file.strip_suffix(".png") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match e.cards.png(hash) {
        Ok(Some(png)) => {
            let h = [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ];
            (h, png.as_ref().clone()).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn qr(State(e): State<Arc<Echo>>, uri: Uri) -> Response {
    let q = form_urlencoded::parse(uri.query().unwrap_or("").as_bytes());
    let Some(u) = q.into_iter().find(|(k, _)| k == "u").map(|(_, v)| v) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match qr_data(&e.origin, &u).and_then(|d| crate::qr_svg(&d)) {
        Some(svg) => ([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response(),
        None => StatusCode::BAD_REQUEST.into_response(),
    }
}

/// What `/qr?u=` encodes: a same-site path (made absolute), or an https URL on this
/// origin; any other scheme or host is refused (no open QR generator). Paths are capped
/// at `MAX_TARGET` by [`same_site`].
pub fn qr_data(origin: &str, u: &str) -> Option<String> {
    if same_site(u) {
        return Some(format!("{origin}{u}"));
    }
    let path = u.strip_prefix(origin)?;
    (origin.starts_with("https://") && same_site(path)).then(|| u.to_string())
}

/// The caller holding `echo.share` with a valid csrf header, else the refusal.
fn allowed(e: &Echo, head: &HeaderMap) -> Result<String, Box<Response>> {
    let Some(c) = e.gate.who(head) else {
        return Err(Box::new(no_store(StatusCode::UNAUTHORIZED, "sign in")));
    };
    if !c.csrf_ok || !e.gate.can(&c.id, SHARE_PERM) {
        return Err(Box::new(no_store(StatusCode::FORBIDDEN, "forbidden")));
    }
    Ok(c.id)
}

#[derive(Deserialize)]
struct MintReq {
    target: String,
    ttl_secs: Option<i64>,
}

async fn mint(State(e): State<Arc<Echo>>, head: HeaderMap, body: String) -> Response {
    let user = match allowed(&e, &head) {
        Ok(u) => u,
        Err(r) => return *r,
    };
    let Ok(req) = serde_json::from_str::<MintReq>(&body) else {
        return no_store(StatusCode::BAD_REQUEST, "bad json");
    };
    let ttl = req.ttl_secs.map(|s| s.saturating_mul(1000));
    match e.shares.mint(&req.target, ttl, &user) {
        Ok(m) => {
            let url = format!("{}/p/echo/s/{}", e.origin, m.token);
            let b = json!({"id": m.id, "token": m.token, "url": url, "expires_at": m.expires_at});
            no_store(StatusCode::CREATED, Json(b))
        }
        Err(ShareError::Invalid(why)) => no_store(StatusCode::BAD_REQUEST, why),
        Err(_) => no_store(StatusCode::INTERNAL_SERVER_ERROR, "error"),
    }
}

async fn revoke(State(e): State<Arc<Echo>>, head: HeaderMap, Path(id): Path<String>) -> Response {
    let user = match allowed(&e, &head) {
        Ok(u) => u,
        Err(r) => return *r,
    };
    let any = e.gate.can(&user, SHARE_MANAGE_PERM);
    match e.shares.revoke(&id, &user, any) {
        Ok(()) => no_store(StatusCode::NO_CONTENT, ()),
        Err(ShareError::NotFound) => no_store(StatusCode::NOT_FOUND, "not found"),
        Err(_) => no_store(StatusCode::INTERNAL_SERVER_ERROR, "error"),
    }
}

async fn resolve(State(e): State<Arc<Echo>>, Path(token): Path<String>) -> Response {
    match e.shares.resolve(&token) {
        Ok(Some(target)) => no_store(StatusCode::SEE_OTHER, [(header::LOCATION, target)]),
        Ok(None) => no_store(StatusCode::NOT_FOUND, "not found"),
        Err(_) => no_store(StatusCode::INTERNAL_SERVER_ERROR, "error"),
    }
}
