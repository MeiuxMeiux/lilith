//! GET /admin/api/costs (W1-31): the read-only ledger view li-admin-costs draws.
//!
//! `{month, now_ms, entries:[ledger_entries rows of this UTC month], caps:[every month cap
//! row]}`. `storage` and `free_tier` are omitted until a counter or a provider reports
//! them, so the panel shows 0 instead of invented numbers. Caps are set in budgets.rs.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use lilith_auth::session::http::RequireSession;
use lilith_ledger::Period;
use lilith_store::params;
use serde_json::{json, Value};

use crate::budgets::PERM;
use crate::perms::role_with;
use crate::state::{internal, json, AppState};

pub fn routes() -> Router<AppState> {
    Router::new().route("/admin/api/costs", get(costs))
}

const ENTRIES: &str = "SELECT json_object('id', id, 'scope', scope, 'plugin', plugin,
    'provider', provider, 'units', units, 'micros', micros, 'reserved_micros', reserved_micros,
    'day', day, 'month', month, 'status', status, 'created_ms', created_ms,
    'expires_ms', expires_ms) FROM ledger_entries WHERE month = ?1 ORDER BY created_ms, id";
const CAPS: &str = "SELECT json_object('seq', seq, 'scope', scope, 'period', period,
    'cap_micros', cap_micros, 'set_ms', set_ms) FROM ledger_caps WHERE period = 'month'
    ORDER BY seq";

fn rows(texts: Vec<(String,)>) -> Vec<Value> {
    texts
        .into_iter()
        .filter_map(|(t,)| serde_json::from_str(&t).ok())
        .collect()
}

async fn costs(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let month = Period::Month.key(now_ms);
    let read = st.store.read(|c| {
        let entries: Vec<(String,)> = c.all(ENTRIES, params![month])?;
        let caps: Vec<(String,)> = c.all(CAPS, [])?;
        Ok((entries, caps))
    });
    match read {
        Ok((entries, caps)) => json(
            StatusCode::OK,
            json!({ "month": month, "now_ms": now_ms, "entries": rows(entries), "caps": rows(caps) }),
        ),
        Err(e) => internal(e),
    }
}
