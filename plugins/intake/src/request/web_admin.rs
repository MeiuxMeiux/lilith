//! Admin request routes. Reads need `intake.read` (or `intake.manage`); actions need
//! `intake.manage` and CSRF. Every action writes an audit row with the move.
//! - `GET /admin/requests?status=` inbox (soonest first, spam only when asked)
//! - `GET /admin/requests/{id}` the request and its log
//! - `POST /admin/requests/{id}/{hold|accept|decline|cancel|note}`
//!   `{note?, override?, override_short?, hold_days?}` -> `{status}`
//! - corrections (BK-12): [`web_change`]

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use super::model::{ReqAction, ReqStatus, REQ_STATUSES};
use super::ReqMove;
use crate::web::{error, failed, js, St};
use crate::web_gate::{admin_body, boxed, Out};
use crate::web_host::{Caller, MANAGE_PERM};

#[path = "web_change.rs"]
mod web_change;

/// The permission behind the request reads (plugin.toml; admin, support).
pub const READ_PERM: &str = "intake.read";

fn reader(s: &St, req: &Request) -> Out<Caller> {
    let who = s
        .host
        .who(req.headers())
        .ok_or_else(|| boxed(StatusCode::UNAUTHORIZED.into_response()))?;
    if !(s.host.can(&who.id, READ_PERM) || s.host.can(&who.id, MANAGE_PERM)) {
        return Err(boxed(StatusCode::FORBIDDEN.into_response()));
    }
    Ok(who)
}

async fn list(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = reader(&s, &req) {
        return *r;
    }
    let q = req.uri().query().unwrap_or("");
    let status = q
        .split('&')
        .find_map(|p| p.strip_prefix("status="))
        .filter(|v| !v.is_empty());
    if status.is_some_and(|v| !REQ_STATUSES.iter().any(|x| x.as_str() == v)) {
        return error(StatusCode::BAD_REQUEST, "intake.bad_status");
    }
    match s.intake.list_requests(status, super::read::MAX_LIST) {
        Ok(rows) => js(StatusCode::OK, &json!({ "requests": rows })),
        Err(e) => failed(&e),
    }
}

async fn one(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    if let Err(r) = reader(&s, &req) {
        return *r;
    }
    match (s.intake.get_request(&id), s.intake.request_log(&id)) {
        (Ok(r), Ok(log)) => js(StatusCode::OK, &json!({ "request": r, "log": log })),
        (Err(e), _) | (_, Err(e)) => failed(&e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    #[serde(default)]
    note: String,
    #[serde(default, rename = "override")]
    override_ok: bool,
    #[serde(default)]
    override_short: bool,
    hold_days: Option<i64>,
}

async fn act(
    State(s): State<St>,
    Path((id, act)): Path<(String, String)>,
    req: Request,
) -> Response {
    let Some(action) = ReqAction::parse(&act).filter(|a| *a != ReqAction::Expire) else {
        return error(StatusCode::NOT_FOUND, "intake.unknown_action");
    };
    let (who, b) = match admin_body::<Body>(&s, req, 8 * 1024).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let m = ReqMove {
        actor: &who.id,
        note: &b.note,
        override_ok: b.override_ok,
        override_short: b.override_short,
        hold_days: b.hold_days,
        ..ReqMove::default()
    };
    let name = format!("intake.request.{}", action.as_str());
    // The audit row commits with the move or not at all.
    let audit = |c: &lilith_store::Conn<'_>, to: ReqStatus| {
        let data = json!({ "to": to.as_str(), "override": b.override_ok,
            "override_short": b.override_short })
        .to_string();
        (s.audit)(c, &who.id, &name, &id, &data)
    };
    match s.intake.act_request_with(&id, action, &m, &audit) {
        Ok(to) => js(StatusCode::OK, &json!({ "status": to.as_str() })),
        Err(e) => failed(&e),
    }
}

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/requests", get(list))
        .route("/admin/requests/{id}", get(one))
        .route("/admin/requests/{id}/{action}", post(act))
        .with_state(st.clone())
        .merge(web_change::router(st))
}
