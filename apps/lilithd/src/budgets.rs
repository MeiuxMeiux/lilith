//! Budget caps (K1-08 ledger) for li-budget-panel: integer micro-dollars, month window.
//!
//! - GET  /admin/api/budgets -> `{month, scopes:[{scope,provider,cap_micros,spent_micros}]}`.
//! - PUT  /admin/api/budgets/{scope} `{period:"month", cap_micros}` -> one row.
//!   No cap row = a $0 cap, so any amount above the current cap (or above 0) is a raise:
//!   owner only (403 otherwise), via the ledger's `OwnerStepUp` proof (live owner role +
//!   step-up < 5 min, else 401 StepUp). Lowering (settings.edit) goes through
//!   `StoreLedger::lower_cap`. Both audit (old, new, actor). Any `Authorization` is 403.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use lilith_ledger::{BudgetError, CapAudit, CapChange, Period};
use lilith_store::Conn;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::{err, internal, json, AppState};
use crate::{audit::append_on, perms::role_with};

/// RBAC permission for reading and lowering caps.
pub const PERM: &str = "settings.edit";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/budgets", get(list))
        .route("/admin/api/budgets/{scope}", put(set))
}

#[derive(Debug, Deserialize)]
struct SetCap {
    #[serde(default)]
    period: Option<String>,
    cap_micros: u64,
}

/// Every cap change lands in the audit chain (old, new, actor), in the cap's transaction.
struct CapHook;

impl CapAudit for CapHook {
    fn record(&self, c: &Conn<'_>, ch: &CapChange<'_>) -> lilith_store::Result<()> {
        let data = json!({ "period": ch.period, "old": ch.old, "new": ch.new }).to_string();
        append_on(c, ch.actor, "budget.cap_set", ch.scope, &data)
    }
}

fn valid_scope(s: &str) -> bool {
    let mut ch = s.chars();
    s.len() <= 64
        && ch.next().is_some_and(|c| c.is_ascii_lowercase())
        && ch.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.-".contains(c))
}

fn row(st: &AppState, scope: &str) -> Result<Value, lilith_ledger::BudgetError> {
    let cap = st.ledger.cap(scope, Period::Month)?.unwrap_or(0);
    let spent = st.ledger.spent(scope, Period::Month)?;
    let provider = scope.rsplit('.').next().unwrap_or(scope);
    Ok(json!({ "scope": scope, "provider": provider, "cap_micros": cap, "spent_micros": spent }))
}

/// Scopes the ledger knows (caps or entries), plus the config's four paid kinds.
fn scopes(st: &AppState, slug: &str) -> lilith_store::Result<Vec<String>> {
    let mut v: Vec<String> = ["art", "mail", "ci", "bucket"]
        .iter()
        .map(|k| format!("{slug}.{k}"))
        .collect();
    let known: Vec<(String,)> = st.store.read(|c| {
        c.all(
            "SELECT scope FROM ledger_caps UNION SELECT scope FROM ledger_entries",
            [],
        )
    })?;
    v.extend(known.into_iter().map(|r| r.0).filter(|s| valid_scope(s)));
    v.sort();
    v.dedup();
    Ok(v)
}

fn month() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
    Period::Month.key(now)
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let slug = st.slug.clone();
    let rows: Result<Vec<Value>, String> = match scopes(&st, &slug) {
        Ok(all) => all
            .iter()
            .map(|sc| row(&st, sc).map_err(|e| e.to_string()))
            .collect(),
        Err(e) => Err(e.to_string()),
    };
    match rows {
        Ok(rows) => json(StatusCode::OK, json!({ "month": month(), "scopes": rows })),
        Err(e) => internal(e),
    }
}

async fn set(
    State(st): State<AppState>,
    h: HeaderMap,
    Path(scope): Path<String>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<SetCap>,
) -> Response {
    if h.contains_key(axum::http::header::AUTHORIZATION) {
        return err(StatusCode::FORBIDDEN, "agent_forbidden");
    }
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    if !valid_scope(&scope) || b.period.as_deref().is_some_and(|p| p != "month") {
        return err(StatusCode::BAD_REQUEST, "bad_scope_or_period");
    }
    let current = match st.ledger.cap(&scope, Period::Month) {
        Ok(c) => c.unwrap_or(0),
        Err(e) => return internal(e),
    };
    // The proof checks the live role first (403), then step-up freshness (401).
    let done = if b.cap_micros > current {
        st.ledger.owner_step_up(&s).and_then(|proof| {
            st.ledger
                .owner_set_cap(&proof, &scope, Period::Month, b.cap_micros, &CapHook)
        })
    } else {
        let by = s.user.to_string();
        st.ledger
            .lower_cap(&scope, Period::Month, b.cap_micros, &by, &CapHook)
    };
    match done {
        Ok(()) => {}
        Err(BudgetError::NotOwner) => return err(StatusCode::FORBIDDEN, "owner_only"),
        Err(BudgetError::StepUpRequired) => return Refusal::StepUp.into_response(),
        Err(BudgetError::RaiseRefused { .. }) => return err(StatusCode::CONFLICT, "cap_changed"),
        Err(e) => return internal(e),
    }
    match row(&st, &scope) {
        Ok(v) => json(StatusCode::OK, v),
        Err(e) => internal(e),
    }
}
