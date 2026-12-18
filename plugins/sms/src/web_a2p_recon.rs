//! A2P claim reconciliation routes (SMS-A2P-RECON), behind [`staff`] (`sms.manage`, live;
//! the host resolves session cookies only, so an agent token is never a caller).
//! - `GET /admin/a2p/stuck`: claims with no executed event older than `after_ms`.
//! - `POST /admin/a2p/resolve {step, gen, outcome: released|confirmed, resource?}` (CSRF +
//!   step-up): the operator states the provider's outcome; no provider call. Released =
//!   one more run may claim the step; confirmed (needs `resource`) = recorded as executed.
//!   Not stuck (unknown, younger than the threshold, or already resolved) = 409 `sms.not_stuck`.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{refuse, wizard};
use crate::web::{error, js, St};
use crate::web_gate::{admit, staff, Need};
use crate::{A2pStep, STUCK_AFTER_MS};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResolveReq {
    step: String,
    gen: u32,
    outcome: String,
    resource: Option<String>,
}

async fn stuck(State(st): State<St>, req: Request) -> Response {
    if let Err(r) = staff(&st, req.headers(), Need::Read) {
        return *r;
    }
    let rows = match wizard(&st).stuck() {
        Ok(v) => v,
        Err(e) => return refuse(&e),
    };
    let rows: Vec<Value> = rows
        .iter()
        .map(|s| {
            json!({ "step": s.step.as_str(), "gen": s.gen, "plan_hash": s.plan_hash,
                    "at_ms": s.at_ms })
        })
        .collect();
    js(
        StatusCode::OK,
        &json!({ "after_ms": STUCK_AFTER_MS, "stuck": rows }),
    )
}

async fn resolve(State(st): State<St>, req: Request) -> Response {
    let (who, b) = match admit::<ResolveReq>(&st, req, Need::StepUp).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let Some(step) = A2pStep::parse(&b.step) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid");
    };
    let w = wizard(&st);
    let out = match (b.outcome.as_str(), b.resource.as_deref()) {
        ("released", None) => w.release(step, b.gen, &who.id),
        ("confirmed", Some(res)) => w.confirm(step, b.gen, res, &who.id),
        _ => return error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid"),
    };
    match out {
        Ok(()) => js(
            StatusCode::OK,
            &json!({ "resolved": true, "outcome": b.outcome }),
        ),
        Err(e) => refuse(&e),
    }
}

/// The reconciliation routes.
pub(super) fn router<S: Clone + Send + Sync + 'static>(st: St) -> Router<S> {
    Router::new()
        .route("/admin/a2p/stuck", get(stuck))
        .route("/admin/a2p/resolve", post(resolve))
        .with_state(st)
}
