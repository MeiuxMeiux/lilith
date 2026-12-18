//! Live nav badge (DD-42): `GET /admin/badge/{source}` -> `{"count": n}` for the shell's
//! Booking entry (`badge = "new"` in plugin.toml). `new` = inquiries plus booking requests
//! nobody has answered yet. A live session (401), then intake.read or intake.manage (403).

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::web::{error, js, St};
use crate::web_host::MANAGE_PERM;
use crate::READ_PERM;

async fn badge(State(s): State<St>, Path(source): Path<String>, req: Request) -> Response {
    let Some(who) = s.host.who(req.headers()) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !(s.host.can(&who.id, READ_PERM) || s.host.can(&who.id, MANAGE_PERM)) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if source != "new" {
        return error(StatusCode::NOT_FOUND, "intake.unknown_badge");
    }
    let n = s.intake.store.read(|t| {
        t.one::<(i64,)>(
            "SELECT (SELECT count(*) FROM intake_inquiries WHERE status = 'new')
                  + (SELECT count(*) FROM intake_requests WHERE status = 'new')",
            (),
        )
    });
    match n {
        Ok((n,)) => js(StatusCode::OK, &json!({ "count": n })),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/badge/{source}", get(badge))
        .with_state(st)
}
