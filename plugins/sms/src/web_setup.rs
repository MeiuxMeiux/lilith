//! Setup wizard routes (W5-12b), behind [`crate::web_gate::staff`] (`sms.manage`, live).
//! - `GET /admin/setup`: steps with state (pending|approved|applied|failed), cost line
//!   per step from prices.toml, the current plan hash (SHA-256 over the step hashes).
//! - `POST /admin/setup/approve {plan_hash}` (CSRF + step-up): a stale hash is 409; the
//!   approval is held in memory (a restart or a changed plan voids it); audited.
//! - `POST /admin/setup/apply` (CSRF + step-up): host provider only; none wired or live =
//!   409 `keeper_only` (`reason` not_wired|live); the remaining paid steps are test-held
//!   on the ledger first, so a refusing cap (402 `sms.budget`) applies nothing. Resumes
//!   at the first unapplied step, one audit row per step; done = no-op.
//!
//! Responses carry resource ids masked to the last four, never the account or numbers.

use std::sync::{Arc, Mutex};

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_ledger::prices::Prices;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::setup_plan::{plan, Plan, Step};
use crate::web::{error, js, St};
use crate::web_gate::{admit, commit, staff, Need};
use crate::web_host::{config_from, mask};
use crate::{setup_store, Applied};

#[path = "web_setup_apply.rs"]
mod apply;
use apply::apply;

#[derive(Clone)]
struct Wiz {
    st: St,
    /// The approved plan hash, and the last step that failed (cleared on approve).
    held: Arc<Mutex<(Option<String>, Option<Step>)>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approve {
    plan_hash: String,
}

fn cur(w: &Wiz) -> Result<(crate::Config, Plan, String), Box<Response>> {
    let cfg = config_from(w.st.host.settings().as_deref());
    let p = plan(&cfg, &Prices::builtin())
        .map_err(|_| Box::new(error(StatusCode::INTERNAL_SERVER_ERROR, "sms.price")))?;
    let mut h = Sha256::new();
    p.steps.iter().for_each(|s| h.update(s.hash.as_bytes()));
    Ok((cfg, p, hex::encode(h.finalize())))
}

fn held(w: &Wiz) -> std::sync::MutexGuard<'_, (Option<String>, Option<Step>)> {
    w.held.lock().unwrap_or_else(|p| p.into_inner())
}

fn done_rows(w: &Wiz) -> Result<Vec<Applied>, Box<Response>> {
    let r = w.st.store.read(|t| Ok(setup_store::applied(t)));
    r.ok()
        .and_then(Result::ok)
        .ok_or_else(|| Box::new(error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed")))
}

fn row(a: &Applied) -> Value {
    json!({ "step": a.step.as_str(), "adopted": a.adopted, "resource": mask(&a.resource_id) })
}

async fn status(State(w): State<Wiz>, req: Request) -> Response {
    let r = staff(&w.st, req.headers(), Need::Read).and_then(|_| Ok((cur(&w)?, done_rows(&w)?)));
    let ((_, p, hash), done) = match r {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let (ok, failed) = {
        let g = held(&w);
        (g.0.as_deref() == Some(hash.as_str()), g.1)
    };
    let steps: Vec<Value> = p
        .steps
        .iter()
        .map(|s| {
            let d = done.iter().find(|a| a.step == s.step);
            let state = match d {
                Some(_) => "applied",
                None if failed == Some(s.step) => "failed",
                None if ok => "approved",
                None => "pending",
            };
            json!({ "step": s.step.as_str(), "state": state, "label": s.label, "actions": s.actions,
            "once_micros": s.cost.once_micros, "month_micros": s.cost.month_micros,
            "resource": d.map(|a| mask(&a.resource_id)) })
        })
        .collect();
    let t = p.total();
    js(
        StatusCode::OK,
        &json!({ "plan_hash": hash, "approved": ok, "steps": steps,
        "total": { "once_micros": t.once_micros, "month_micros": t.month_micros } }),
    )
}

async fn approve(State(w): State<Wiz>, req: Request) -> Response {
    let r = admit::<Approve>(&w.st, req, Need::StepUp)
        .await
        .and_then(|v| Ok((v, cur(&w)?)));
    let ((who, b), (_, _, hash)) = match r {
        Ok(v) => v,
        Err(r) => return *r,
    };
    if b.plan_hash != hash {
        return error(StatusCode::CONFLICT, "sms.stale_plan");
    }
    let detail = format!("setup approve plan {}", &hash[..12]);
    let out = commit(
        &w.st,
        (&who.id, "sms.setup_approve", "sms", &detail),
        |_| Ok(()),
    );
    if out.status() == StatusCode::OK {
        *held(&w) = (Some(hash), None);
    }
    out
}

/// The setup routes (state of their own: the in-memory approval).
pub(crate) fn router<S: Clone + Send + Sync + 'static>(st: St) -> Router<S> {
    let w = Wiz {
        st,
        held: Arc::default(),
    };
    Router::new()
        .route("/admin/setup", get(status))
        .route("/admin/setup/approve", post(approve))
        .route("/admin/setup/apply", post(apply))
        .with_state(w)
}
