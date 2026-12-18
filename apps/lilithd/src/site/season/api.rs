//! W6-07c seasons API (settings.edit, live RBAC; CSRF on PUT; every save audited):
//! - GET /admin/api/seasons -> `{seasons, today: "MM-DD", active: id|null}`
//! - PUT /admin/api/seasons `{seasons: [...]}` -> same; 422 `{error, detail}` with
//!   `error` = `overlap` | `contrast` (+ `season`, `variant`, `pair: [fg, bg]`) | `invalid`.
//!   Stored as a NEW `site` settings revision; audit `site.seasons` `{detail: ids}`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use lilith_auth::session::http::{layer, CsrfGuard, RequireSession, SessionState};
use lilith_auth::session::Session;
use lilith_skin::season::{active, check_aa, validate};
use lilith_skin::{Season, SeasonError};
use serde::Deserialize;
use serde_json::{json, Value};

use super::super::security::{save, site_settings};
use super::super::Site;
use super::{skin_tokens, stored, today, KEY};
use crate::audit::append_on;
use crate::state::{err, internal, json};

pub const PATH: &str = "/admin/api/seasons";
/// The skin settings permission (owner and admin hold it).
pub const PERM: &str = "settings.edit";

pub(in crate::site) fn routes(site: &Site) -> Router<Arc<Site>> {
    let session = SessionState {
        store: site.store.clone(),
        sessions: site.sessions.clone(),
    };
    Router::new()
        .route(PATH, get(read).put(update))
        .layer(from_fn_with_state(session, layer))
}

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

fn view(seasons: &[Season]) -> Value {
    let day = today();
    json!({
        "seasons": seasons,
        "today": format!("{:02}-{:02}", day.month, day.day),
        "active": active(seasons, day).map(|s| s.id.clone()),
    })
}

async fn read(State(site): State<Arc<Site>>, RequireSession(s): RequireSession) -> Response {
    if let Some(r) = denied(&site, &s) {
        return r;
    }
    match site.store.read(stored) {
        Ok(v) => json(StatusCode::OK, view(&v)),
        Err(e) => internal(e),
    }
}

/// The 422 for a refused season set.
fn refused(e: &SeasonError) -> Response {
    let detail = e.to_string();
    let body = match e {
        SeasonError::Overlap { .. } => json!({ "error": "overlap", "detail": detail }),
        SeasonError::Contrast {
            id,
            variant,
            fg,
            bg,
            ..
        } => json!({
            "error": "contrast", "detail": detail, "season": id,
            "variant": variant, "pair": [fg, bg],
        }),
        _ => json!({ "error": "invalid", "detail": detail }),
    };
    json(StatusCode::UNPROCESSABLE_ENTITY, body)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Put {
    seasons: Vec<Season>,
}

async fn update(
    State(site): State<Arc<Site>>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Put>,
) -> Response {
    if let Some(r) = denied(&site, &s) {
        return r;
    }
    if let Err(e) = validate(&b.seasons) {
        return refused(&e);
    }
    let skin = match site.store.read(crate::settings::skin::current) {
        Ok((skin, _)) => skin,
        Err(e) => return internal(e),
    };
    let (dark, light) = match skin_tokens(&skin) {
        Ok(t) => t,
        Err(e) => return internal(e),
    };
    if let Some(e) = b
        .seasons
        .iter()
        .find_map(|x| check_aa(x, &dark, &light).err())
    {
        return refused(&e);
    }
    let by = s.user.to_string();
    let ids: Vec<&str> = b.seasons.iter().map(|x| x.id.as_str()).collect();
    let saved = site.store.write(|c| {
        let mut v = site_settings(c)?;
        if !v.is_object() {
            v = json!({});
        }
        v[KEY] = json!(b.seasons);
        let rev = save(c, &v, &by)?;
        let data = json!({ "rev": rev, "detail": ids });
        append_on(c, &by, "site.seasons", "site", &data.to_string())
    });
    match saved {
        Ok(_) => json(StatusCode::OK, view(&b.seasons)),
        Err(e) => internal(e),
    }
}
