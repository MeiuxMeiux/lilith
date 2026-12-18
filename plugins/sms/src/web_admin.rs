//! Admin routes, each behind [`crate::web_gate::staff`] (`sms.manage`, read live).
//! - `GET /admin/state`: the live state, whether an account is pinned, price, day cap.
//! - `POST /admin/state {state: off|untested, reason?}` (CSRF): a new state revision and
//!   its audit row in one transaction. `ok`, `degraded`, `down` come from health checks
//!   only and are refused here (422), as are `capped` and `not_set_up`.
//! - `GET /admin/optouts?page=N`: newest revision per number, numbers masked.
//! - `POST /admin/send-test {to, body?}` (CSRF + step-up): one message through the outbox
//!   with every gate (state ok, opt-out, quiet hours, day cap, ledger); audited masked.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::web::{error, js, St};
use crate::web_gate::{admit, commit, now, page, staff, Need};
use crate::web_host::mask;
use crate::{optout, Outgoing, SmsError, State as SmsState};

/// Opt-out rows per page; longest state reason.
pub const PAGE: u32 = 50;
pub const MAX_REASON: usize = 200;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetState {
    state: String,
    reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendTest {
    to: String,
    body: Option<String>,
}

async fn get_state(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = staff(&s, req.headers(), Need::Read) {
        return *r;
    }
    let sms = s.live();
    let Ok(state) = sms.state() else {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed");
    };
    let c = sms.config();
    let v = json!({ "state": state.as_str(), "account_set": !c.account.is_empty(),
        "price_micros": c.price_micros, "day_cap": c.day_cap });
    js(StatusCode::OK, &v)
}

async fn set_state(State(s): State<St>, req: Request) -> Response {
    let (who, b) = match admit::<SetState>(&s, req, Need::Write).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let st = match SmsState::parse(&b.state) {
        Some(st @ (SmsState::Off | SmsState::Untested)) => st,
        _ => return error(StatusCode::UNPROCESSABLE_ENTITY, "sms.state_manual"),
    };
    let reason = b.reason.unwrap_or_default();
    if reason.chars().count() > MAX_REASON {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "sms.reason");
    }
    let detail = format!("state {}: {reason}", st.as_str());
    let at = now(&s);
    commit(&s, (&who.id, "sms.state", "sms", &detail), |t| {
        crate::state::set(t, st, &reason, &who.id, at)
    })
}

async fn optouts(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = staff(&s, req.headers(), Need::Read) {
        return *r;
    }
    let p = page(req.uri().query());
    let off = i64::from(p) * i64::from(PAGE);
    let Ok(mut rows) = s.live().optouts(i64::from(PAGE) + 1, off) else {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed");
    };
    let more = rows.len() > PAGE as usize;
    rows.truncate(PAGE as usize);
    let items: Vec<_> = rows
        .iter()
        .map(|r| json!({ "number": r.masked, "action": r.action, "source": r.source, "set_ms": r.set_ms }))
        .collect();
    js(
        StatusCode::OK,
        &json!({ "items": items, "page": p, "more": more }),
    )
}

async fn send_test(State(s): State<St>, req: Request) -> Response {
    let (who, b) = match admit::<SendTest>(&s, req, Need::StepUp).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    if optout::e164(&b.to).is_err() {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "sms.number");
    }
    let m = Outgoing {
        idem_key: format!("test:{}", Ulid::new()),
        to: b.to.clone(),
        purpose: "test".into(),
        body: b.body.unwrap_or_else(|| "Nocturne test message.".into()),
    };
    let sent = s.live().send(&m);
    let result = match &sent {
        Ok(_) => "sent".to_owned(),
        Err(SmsError::Refused(r)) => r.code(),
        Err(SmsError::Invalid(_)) => "invalid".to_owned(),
        Err(_) => "failed".to_owned(),
    };
    let (target, detail) = (mask(&b.to), format!("send-test: {result}"));
    let audit = commit(&s, (&who.id, "sms.send_test", &target, &detail), |_| Ok(()));
    if audit.status() != StatusCode::OK {
        return audit;
    }
    match sent {
        Ok(x) => js(StatusCode::OK, &json!({ "ok": true, "id": x.id })),
        Err(SmsError::Refused(r)) => js(
            StatusCode::CONFLICT,
            &json!({ "error": "sms.refused", "reason": r.code() }),
        ),
        Err(SmsError::Invalid(_)) => error(StatusCode::UNPROCESSABLE_ENTITY, "sms.invalid"),
        Err(_) => error(StatusCode::BAD_GATEWAY, "sms.provider"),
    }
}

/// The admin routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/state", get(get_state).post(set_state))
        .route("/admin/optouts", get(optouts))
        .route("/admin/send-test", post(send_test))
        .merge(crate::web_setup::router(st.clone()))
        .merge(crate::web_a2p::router(st.clone()))
        .with_state(st)
}
