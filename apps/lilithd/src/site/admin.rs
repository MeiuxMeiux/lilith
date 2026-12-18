//! W4-05b site settings API: perm `settings.edit` checked live on every request, CSRF on
//! writes, every write audited and saved as a NEW `site` revision (never an update).
//! On the site router with its own session layer (the fallback is outside the API's).
//! - GET  /admin/api/site/settings -> {security_contact, indexnow, key, key_url}
//! - PUT  /admin/api/site/settings {security_contact ("" clears), indexnow} -> same;
//!   422 `{error: bad_contact}` unless `security::contact_ok`; on with no key makes one
//! - POST /admin/api/site/settings/indexnow/rotate -> same, with a new key

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::{from_fn, from_fn_with_state, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use lilith_auth::session::http::{layer, CsrfGuard, RequireSession, SessionState};
use lilith_auth::session::{Session, CSRF_HEADER};
use serde::Deserialize;
use serde_json::{json, Value};

use super::indexnow::{fresh, key_ok, rotate_on, KEY, ON};
use super::security::{contact_ok, save, site_settings, CONTACT_KEY};
use super::Site;
use crate::audit::append_on;
use crate::state::{err, internal, json};

const PATH: &str = "/admin/api/site/settings";
const ROTATE: &str = "/admin/api/site/settings/indexnow/rotate";
/// The permission that reads and edits site settings (owner and admin hold it).
pub const PERM: &str = "settings.edit";

pub(super) fn routes(site: &Site) -> Router<Arc<Site>> {
    let session = SessionState {
        store: site.store.clone(),
        sessions: site.sessions.clone(),
    };
    Router::new()
        .route(PATH, get(read).put(update))
        .route(ROTATE, post(rotate))
        .layer(from_fn(fresh_csrf))
        .layer(from_fn_with_state(session, layer))
}

/// A rotated session hands the panel its fresh CSRF token (same header as the API).
async fn fresh_csrf(req: Request, next: Next) -> Response {
    let fresh = req
        .extensions()
        .get::<Session>()
        .and_then(|s| s.rotated.as_ref().map(|i| i.csrf.clone()));
    let mut res = next.run(req).await;
    if let Some(v) = fresh.and_then(|t| HeaderValue::from_str(&t).ok()) {
        res.headers_mut().entry(CSRF_HEADER).or_insert(v);
    }
    res
}

/// `None` when `PERM` is held right now (live RBAC), else the 403/500 to send.
fn denied(site: &Site, s: &Session) -> Option<Response> {
    let r = site
        .store
        .read(|c| Ok(crate::perms::allowed(c, s.user, PERM)));
    match r {
        Ok(Ok(true)) => None,
        Ok(Ok(false)) => Some(err(StatusCode::FORBIDDEN, "forbidden")),
        Ok(Err(e)) => Some(internal(e)),
        Err(e) => Some(internal(e)),
    }
}

fn view(origin: &str, v: &Value) -> Value {
    let contact = v.get(CONTACT_KEY).and_then(Value::as_str).unwrap_or("");
    let key = v.get(KEY).and_then(Value::as_str).filter(|k| key_ok(k));
    json!({
        "security_contact": contact,
        "indexnow": v.get(ON) == Some(&json!(true)),
        "key": key,
        "key_url": key.map(|k| format!("{origin}/{k}.txt")),
    })
}

fn reply(site: &Site, r: lilith_store::Result<Value>) -> Response {
    match r {
        Ok(v) => json(StatusCode::OK, view(&site.origin, &v)),
        Err(e) => internal(e),
    }
}

async fn read(State(site): State<Arc<Site>>, RequireSession(s): RequireSession) -> Response {
    if let Some(r) = denied(&site, &s) {
        return r;
    }
    reply(&site, site.store.read(site_settings))
}

#[derive(Deserialize)]
struct Update {
    security_contact: String,
    indexnow: bool,
}

async fn update(
    State(site): State<Arc<Site>>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Update>,
) -> Response {
    if let Some(r) = denied(&site, &s) {
        return r;
    }
    let contact = b.security_contact;
    if !contact.is_empty() && !contact_ok(&contact) {
        let body = json!({ "error": "bad_contact", "key": CONTACT_KEY });
        return json(StatusCode::UNPROCESSABLE_ENTITY, body);
    }
    let by = s.user.to_string();
    let saved = site.store.write(|c| {
        let mut v = site_settings(c)?;
        if !v.is_object() {
            v = json!({});
        }
        v[CONTACT_KEY] = json!(contact);
        v[ON] = json!(b.indexnow);
        if b.indexnow && !v.get(KEY).and_then(Value::as_str).is_some_and(key_ok) {
            v[KEY] = json!(fresh());
        }
        let rev = save(c, &v, &by)?;
        let data = json!({ "rev": rev, CONTACT_KEY: contact, ON: b.indexnow });
        append_on(c, &by, "site.settings", "site", &data.to_string())?;
        Ok(v)
    });
    reply(&site, saved)
}

async fn rotate(
    State(site): State<Arc<Site>>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    if let Some(r) = denied(&site, &s) {
        return r;
    }
    let by = s.user.to_string();
    let saved = site.store.write(|c| {
        rotate_on(c, &by)?;
        append_on(c, &by, "site.indexnow.rotate", "site", "{}")?;
        site_settings(c)
    });
    reply(&site, saved)
}
