//! Day-of routes (DD-08 over the DD-09 panel contract, ui/admin/dayof/src/api.js), under
//! `/api/day`. The member must hold `runs.day.view` and crew the run: a helper may read
//! the helper manifest and count heads; everything else is the supervisor's. Writes carry
//! `{ key, client }`; a replay answers 200 `{ replay: true }`. Check-out is online only.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::checks::Handover;
use crate::incidents::IncidentIn;
use crate::manifest::{Miss, Role, Roster};
use crate::menu::Op;
use crate::web::{crew_first, day_member, fail, out, R};
use crate::{Host, Runs};

pub(crate) type St = (Runs, Arc<dyn Host>, Arc<dyn Roster>);

/// The day-of router; the host mounts it beside the plugin routes once it has a roster.
pub fn day_router(r: Runs, host: Arc<dyn Host>, roster: Arc<dyn Roster>) -> Router {
    let st = (r, host, roster);
    Router::new()
        .route("/api/day/runs", get(runs))
        .route("/api/day/runs/{id}/manifest", get(manifest))
        .route("/api/day/runs/{id}/legs/{leg}/count", post(count))
        .route("/api/day/runs/{id}/checks", post(check))
        .route("/api/day/runs/{id}/checkout", post(checkout))
        .route("/api/day/runs/{id}/incidents", post(incident))
        .route_layer(axum::middleware::from_fn_with_state(st.clone(), crew_first))
        .with_state(st)
}

/// The member and their role on `run`; `sup` = the supervisor role is required.
fn role(st: &St, h: &HeaderMap, run: &str, sup: bool) -> R<(String, Role)> {
    let m = day_member(st, h)?;
    match st.2.role(&m, run) {
        Some(Role::Helper) if sup => Err((StatusCode::FORBIDDEN, "forbidden")),
        Some(r) => Ok((m, r)),
        None => Err((StatusCode::FORBIDDEN, "not_assigned")),
    }
}

fn done(r: crate::Result<bool>) -> R<Value> {
    r.map(|n| json!({ "ok": true, "replay": !n })).map_err(fail)
}

#[derive(Deserialize)]
struct Day {
    date: String,
}

async fn runs(State(st): State<St>, h: HeaderMap, Query(d): Query<Day>) -> Response {
    out((|| {
        let m = day_member(&st, &h)?;
        let v = st.0.day_runs(&d.date, &m, st.2.as_ref()).map_err(fail)?;
        Ok(json!({ "ok": true, "data": v }))
    })())
}

async fn manifest(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    out((|| {
        let (_, r) = role(&st, &h, &id, false)?;
        let v = st.0.manifest(&id, r, st.2.as_ref()).map_err(fail)?;
        Ok(json!({ "ok": true, "data": v }))
    })())
}

#[derive(Deserialize)]
struct Count {
    counted: i64,
    #[serde(flatten)]
    op: Op,
}

async fn count(
    State(st): State<St>,
    h: HeaderMap,
    Path((id, leg)): Path<(String, String)>,
    Json(b): Json<Count>,
) -> Response {
    out((|| {
        let (m, _) = role(&st, &h, &id, false)?;
        done(st.0.count_leg(&id, &leg, b.counted, &m, &b.op))
    })())
}

#[derive(Deserialize)]
struct Check {
    dependent: String,
    leg: String,
    dir: String,
    #[serde(flatten)]
    op: Op,
}

async fn check(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Check>,
) -> Response {
    out((|| {
        let (m, _) = role(&st, &h, &id, true)?;
        done(st.0.check(&id, &b.dependent, &b.leg, &b.dir, &m, &b.op))
    })())
}

async fn checkout(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Handover>,
) -> Response {
    out((|| {
        let (m, _) = role(&st, &h, &id, true)?;
        let r = st.0.checkout(&id, &b, &m, st.2.as_ref());
        match r.map_err(fail)? {
            Ok(()) => Ok(json!({ "ok": true })),
            Err(Miss::Wrong) => Err((StatusCode::UNPROCESSABLE_ENTITY, "code")),
            Err(Miss::Limited) => Err((StatusCode::TOO_MANY_REQUESTS, "limited")),
        }
    })())
}

#[derive(Deserialize)]
struct Inc {
    #[serde(flatten)]
    i: IncidentIn,
    #[serde(flatten)]
    op: Op,
}

async fn incident(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Inc>,
) -> Response {
    out((|| {
        let (m, _) = role(&st, &h, &id, true)?;
        let r = st.0.log_incident(&id, &m, &b.i, &b.op).map_err(fail)?;
        Ok(json!({ "ok": true, "replay": r.is_none(), "id": r }))
    })())
}
