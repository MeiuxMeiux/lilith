//! A2P wizard routes (W5-09), behind [`crate::web_gate::staff`] (`sms.manage`, live).
//! - `GET /admin/a2p`: provider (not_wired|fake|live) and every plan with its state.
//! - `POST /admin/a2p/plan {step, brand, campaign?}` (CSRF): rule failures are 422
//!   `{error: sms.a2p_rules, rules}`; else the dry run (created + audited).
//! - `POST /admin/a2p/approve {plan_hash}` (CSRF + step-up): approved + audited.
//! - `POST /admin/a2p/run {plan_hash}` (CSRF + step-up): submits to the host's provider.
//!   Not wired = 409 `keeper_only` (not_wired); live = the $0 cap refuses (402
//!   `sms.budget`), and a funded cap is still 409 `keeper_only` (live). The step is
//!   claimed before the provider call: a concurrent or unreconciled run is 409 `sms.in_flight`;
//!   stuck claims are listed and resolved in [`recon`] (`/admin/a2p/stuck|resolve`).
//!
//! Responses never carry the pinned account; resource ids are masked to the last four.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_ledger::prices::Prices;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::a2p_form::{Brand, Campaign};
use crate::web::{error, js, St};
use crate::web_gate::{admit, admit_max, staff, Need};
use crate::web_host::{config_from, mask};
use crate::{A2p, A2pStep};

#[path = "web_a2p_refuse.rs"]
mod refuse;
use refuse::refuse;
#[path = "web_a2p_recon.rs"]
mod recon;

/// Largest plan body (a full campaign form).
const MAX_PLAN: usize = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanReq {
    step: String,
    brand: Brand,
    campaign: Option<Campaign>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HashReq {
    plan_hash: String,
}

fn wizard(st: &St) -> A2p {
    let cfg = config_from(st.host.settings().as_deref());
    let (p, b) = (st.host.a2p_provider(), st.host.budget());
    A2p::new(
        st.store.clone(),
        p,
        b,
        cfg,
        Prices::builtin(),
        st.clock.clone(),
    )
}

async fn status(State(st): State<St>, req: Request) -> Response {
    if let Err(r) = staff(&st, req.headers(), Need::Read) {
        return *r;
    }
    let provider = match st.host.a2p_provider() {
        None => "not_wired",
        Some(p) if p.is_live() => "live",
        Some(_) => "fake",
    };
    let plans = match wizard(&st).plans() {
        Ok(v) => v,
        Err(e) => return refuse(&e),
    };
    let rows: Vec<Value> = plans
        .iter()
        .map(|p| {
            json!({ "step": p.step.as_str(), "state": p.state.as_str(), "plan_hash": p.hash,
            "endpoint": p.step.endpoint(), "body": p.body,
            "resource": (!p.resource_id.is_empty()).then(|| mask(&p.resource_id)) })
        })
        .collect();
    js(
        StatusCode::OK,
        &json!({ "provider": provider, "plans": rows }),
    )
}

async fn plan(State(st): State<St>, req: Request) -> Response {
    let (who, b) = match admit_max::<PlanReq>(&st, req, Need::Write, MAX_PLAN).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let Some(step) = A2pStep::parse(&b.step) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid");
    };
    match wizard(&st).plan(step, &b.brand, b.campaign.as_ref(), &who.id) {
        Ok(run) => js(StatusCode::OK, &json!({ "plan": run.view() })),
        Err(e) => refuse(&e),
    }
}

async fn approve(State(st): State<St>, req: Request) -> Response {
    let (who, b) = match admit::<HashReq>(&st, req, Need::StepUp).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    match wizard(&st).approve(&b.plan_hash, &who.id) {
        Ok(run) => js(
            StatusCode::OK,
            &json!({ "approved": true, "plan": run.view() }),
        ),
        Err(e) => refuse(&e),
    }
}

async fn run(State(st): State<St>, req: Request) -> Response {
    let (who, b) = match admit::<HashReq>(&st, req, Need::StepUp).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    // A provider call is sync (a live one bridges egress): off the async worker (A4).
    let w = wizard(&st);
    let done = tokio::task::spawn_blocking(move || w.execute(&b.plan_hash, None, &who.id));
    let Ok(out) = done.await else {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed");
    };
    match out {
        Ok(id) => js(
            StatusCode::OK,
            &json!({ "executed": true, "resource": mask(&id) }),
        ),
        Err(e) => refuse(&e),
    }
}

/// The A2P routes.
pub(crate) fn router<S: Clone + Send + Sync + 'static>(st: St) -> Router<S> {
    Router::new()
        .route("/admin/a2p", get(status))
        .route("/admin/a2p/plan", post(plan))
        .route("/admin/a2p/approve", post(approve))
        .route("/admin/a2p/run", post(run))
        .with_state(st.clone())
        .merge(recon::router(st))
}
