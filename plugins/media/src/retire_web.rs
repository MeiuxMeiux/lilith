//! Retire routes (media.manage, CSRF on writes, one audit row per change):
//! `GET /retired`, `POST /items/{id}/retire` (409 + the page names while a published
//! page uses it), `POST /items/{id}/restore`, `POST /retire` `{ids}` (bulk: unused items
//! retire, the rest come back named, nothing half-done per item).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::routes::{fail, gate, St};
use crate::{Error, MANAGE_PERM};

fn audited(s: &St, actor: &str, action: &str, id: &str) -> Response {
    match s.host.audit(actor, action, &format!("media:{id}")) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => fail(&Error::Join("audit".into())),
    }
}

fn in_use(s: &St, owners: &[String]) -> Vec<String> {
    owners.iter().map(|o| s.host.owner_name(o)).collect()
}

async fn retired(State(s): State<St>, head: HeaderMap) -> Response {
    if let Err(r) = gate(&s, &head, MANAGE_PERM, false) {
        return r.into_response();
    }
    match s.lib.retired() {
        Ok(items) => Json(json!({ "items": items })).into_response(),
        Err(e) => fail(&e),
    }
}

async fn retire(State(s): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    let actor = match gate(&s, &head, MANAGE_PERM, true) {
        Ok(a) => a,
        Err(r) => return r.into_response(),
    };
    match s.lib.retire(&id) {
        Ok(()) => audited(&s, &actor, "media.retire", &id),
        Err(Error::InUse(o)) => {
            let body = json!({ "error": "in_use", "pages": in_use(&s, &o) });
            (StatusCode::CONFLICT, Json(body)).into_response()
        }
        Err(e) => fail(&e),
    }
}

async fn restore(State(s): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    let actor = match gate(&s, &head, MANAGE_PERM, true) {
        Ok(a) => a,
        Err(r) => return r.into_response(),
    };
    match s.lib.restore(&id) {
        Ok(()) => audited(&s, &actor, "media.restore", &id),
        Err(e) => fail(&e),
    }
}

#[derive(Deserialize)]
struct Ids {
    ids: Vec<String>,
}

/// Most items one bulk call touches.
pub const BULK_MAX: usize = 500;

async fn bulk(State(s): State<St>, head: HeaderMap, body: axum::body::Bytes) -> Response {
    let actor = match gate(&s, &head, MANAGE_PERM, true) {
        Ok(a) => a,
        Err(r) => return r.into_response(),
    };
    let Ok(Ids { ids }) = serde_json::from_slice(&body) else {
        return fail(&Error::Refused("ids"));
    };
    if ids.is_empty() || ids.len() > BULK_MAX {
        return fail(&Error::Refused("ids"));
    }
    let (mut done, mut used, mut missing) = (vec![], vec![], vec![]);
    for id in ids {
        match s.lib.retire(&id) {
            Ok(()) => {
                if s.host
                    .audit(&actor, "media.retire", &format!("media:{id}"))
                    .is_err()
                {
                    return fail(&Error::Join("audit".into()));
                }
                done.push(Value::from(id));
            }
            Err(Error::InUse(o)) => used.push(json!({ "id": id, "pages": in_use(&s, &o) })),
            Err(Error::NotFound) => missing.push(Value::from(id)),
            Err(e) => return fail(&e),
        }
    }
    Json(json!({ "retired": done, "in_use": used, "missing": missing })).into_response()
}

pub(crate) fn routes() -> Router<St> {
    Router::new()
        .route("/retired", get(retired))
        .route("/retire", post(bulk))
        .route("/items/{id}/retire", post(retire))
        .route("/items/{id}/restore", post(restore))
}
