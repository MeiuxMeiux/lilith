//! Booking setup routes (BK-09). All need `intake.manage`; writes need CSRF and append
//! an audit row inside the same transaction as the setup row.
//! - `GET /admin/booking/setup` -> `{current, zone, alternatives, history, can_undo}`
//! - `POST /admin/booking/setup` `{to}` -> `{current}` (only a listed alternative)
//! - `POST /admin/booking/setup/undo` -> `{current}` (the setup before the latest move)

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use super::setup::SetupAudit;
use crate::engine::preset::{Product, Resolved};
use crate::error::Result;
use crate::web::{failed, js, St};
use crate::web_gate::{admin, admin_body};

async fn view(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = admin(&s, &req, false) {
        return *r;
    }
    match s.intake.setup_view() {
        Ok(v) => js(StatusCode::OK, &json!(v)),
        Err(e) => failed(&e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct To {
    to: String,
}

fn answer(r: Result<Resolved>) -> Response {
    match r {
        Ok(cur) => js(StatusCode::OK, &json!({ "current": cur })),
        Err(e) => failed(&e),
    }
}

fn audit<'a>(s: &'a St, actor: &'a str, name: &'a str) -> Box<SetupAudit<'a>> {
    Box::new(move |c, p: &Product| {
        let data = json!({ "preset": p.preset }).to_string();
        (s.audit)(c, actor, name, "booking", &data)
    })
}

async fn switch(State(s): State<St>, req: Request) -> Response {
    let (who, b) = match admin_body::<To>(&s, req, 1024).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let a = audit(&s, &who.id, "intake.setup.switch");
    answer(s.intake.switch_setup(&b.to, &who.id, &*a))
}

async fn undo(State(s): State<St>, req: Request) -> Response {
    let who = match admin(&s, &req, true) {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let a = audit(&s, &who.id, "intake.setup.undo");
    answer(s.intake.undo_setup(&who.id, &*a))
}

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/booking/setup", get(view).post(switch))
        .route("/admin/booking/setup/undo", post(undo))
        .with_state(st)
}
