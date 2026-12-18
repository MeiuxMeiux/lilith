//! `POST /admin/setup/apply`: keeper gate, approval, whole-run ledger test hold, then
//! each remaining step in order with its audit row (see [`super`]).

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use lilith_ledger::prices::Prices;
use serde_json::{json, Value};

use super::{cur, done_rows, held, row, Wiz};
use crate::setup_plan::StepPlan;
use crate::web::{error, js};
use crate::web_gate::{commit, staff, Need};
use crate::web_host::mask;
use crate::{Approval, Budget, Setup, SetupError, SETUP_SCOPE};

fn keeper(reason: &str) -> Response {
    let v = json!({ "error": "keeper_only", "reason": reason });
    js(StatusCode::CONFLICT, &v)
}

/// One audit row on its own transaction; false when it did not land.
fn audit(w: &Wiz, who: &str, action: &str, detail: &str) -> bool {
    let r = commit(&w.st, (who, action, "sms", detail), |_| Ok(()));
    r.status() == StatusCode::OK
}

/// Can the cap carry every remaining paid step? Held and released at once, so a
/// refusal happens before anything is applied (adopted steps would not be charged).
fn affordable(b: &dyn Budget, todo: &[&StepPlan]) -> Result<(), u64> {
    let due = todo
        .iter()
        .fold(0u64, |a, sp| a.saturating_add(sp.cost.due_now()));
    if due == 0 {
        return Ok(());
    }
    let h = b.reserve(SETUP_SCOPE, due).map_err(|_| due)?;
    b.release(&h);
    Ok(())
}

pub(super) async fn apply(State(w): State<Wiz>, req: Request) -> Response {
    let r = staff(&w.st, req.headers(), Need::StepUp).and_then(|who| Ok((who, cur(&w)?)));
    let (who, (cfg, p, hash)) = match r {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let Some(prov) = w.st.host.setup_provider() else {
        return keeper("not_wired");
    };
    if prov.is_live() {
        audit(
            &w,
            &who.id,
            "sms.setup_refused",
            "setup apply: keeper_only (live)",
        );
        return keeper("live");
    }
    let done = match done_rows(&w) {
        Ok(d) => d,
        Err(r) => return *r,
    };
    let todo: Vec<&StepPlan> = p
        .steps
        .iter()
        .filter(|sp| !done.iter().any(|a| a.step == sp.step))
        .collect();
    if todo.is_empty() {
        return js(
            StatusCode::OK,
            &json!({ "ok": true, "done": true, "ran": [] }),
        );
    }
    if held(&w).0.as_deref() != Some(hash.as_str()) {
        return error(StatusCode::CONFLICT, "sms.not_approved");
    }
    let budget = w.st.host.budget();
    if let Err(due) = affordable(budget.as_ref(), &todo) {
        audit(
            &w,
            &who.id,
            "sms.setup_refused",
            &format!("setup apply: budget {due}"),
        );
        let v = json!({ "error": "sms.budget", "due_micros": due });
        return js(StatusCode::PAYMENT_REQUIRED, &v);
    }
    let (st, clock) = (w.st.store.clone(), w.st.clock.clone());
    let s = Setup::new(st, prov, budget, cfg, Prices::builtin(), clock);
    let mut ran: Vec<Value> = Vec::new();
    for sp in todo {
        let name = sp.step.as_str();
        match s.apply(sp.step, Some(&Approval::of(sp)), None, &who.id) {
            Ok(a) => {
                let how = if a.adopted { "adopted" } else { "created" };
                let d = format!("setup {name}: {how} {}", mask(&a.resource_id));
                audit(&w, &who.id, "sms.setup_step", &d);
                ran.push(row(&a));
            }
            Err(e) => {
                held(&w).1 = Some(sp.step);
                let code = match e {
                    SetupError::Budget(_) => "budget",
                    SetupError::AccountMismatch => "account_mismatch",
                    _ => "failed",
                };
                audit(
                    &w,
                    &who.id,
                    "sms.setup_step",
                    &format!("setup {name}: {code}"),
                );
                let v = json!({ "error": "sms.setup_failed", "step": name, "reason": code, "ran": ran });
                return js(StatusCode::BAD_GATEWAY, &v);
            }
        }
    }
    js(
        StatusCode::OK,
        &json!({ "ok": true, "done": true, "ran": ran }),
    )
}
