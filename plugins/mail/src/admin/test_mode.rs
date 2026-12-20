//! Mail test mode for the owner ([`crate::send::testmode`]):
//!
//! - `GET /admin/test-mode` -> `{ on, allow: [addr] }`
//! - `PUT /admin/test-mode` `{ on?, allow? }` -> the new `{ on, allow }`
//!   (422 `bad_address` + `address` when an allowlist entry is not a plain address)
//!
//! Both need [`PERM`] (no default role holds it: the owner's `*`), a signed-in human
//! (agents refused in [`super::handle`]) and CSRF on the PUT. Each key written appends a
//! `mail_settings_log` row (actor, key, time; never the values).

use axum::routing::get;
use axum::Router;
use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::route::{go, St};
use super::{Op, Reply};
use crate::send::testmode::{self, Refused, State};

pub use testmode::PERM;

/// The test-mode routes, merged into the admin router before its state is set.
pub(crate) fn routes() -> Router<St> {
    Router::new().route(
        "/admin/test-mode",
        get(|s, req| go(s, Op::TestMode, req)).put(|s, req| go(s, Op::TestModeSet, req)),
    )
}

fn view(s: &State) -> Value {
    json!({ "on": s.on, "allow": s.allow })
}

/// Read the live state.
pub(crate) fn get_state<H>(ctx: &Ctx<'_, H>) -> Result<Reply, CapError> {
    Ok(Reply::ok(view(&testmode::state(ctx)?)))
}

/// Owner change from `{ on?, allow? }`; `owner` is the live RBAC answer for [`PERM`].
pub(crate) fn put<H>(
    ctx: &Ctx<'_, H>,
    (actor, owner): (&str, bool),
    body: Option<Value>,
    now_ms: i64,
) -> Result<Reply, CapError> {
    let Some(b) = body.filter(Value::is_object) else {
        return Ok(Reply::bad("bad_json"));
    };
    let on = match &b["on"] {
        Value::Null => None,
        Value::Bool(v) => Some(*v),
        _ => return Ok(Reply::bad("bad_on")),
    };
    let allow: Option<Vec<String>> = match &b["allow"] {
        Value::Null => None,
        Value::Array(a) => match a.iter().map(|v| v.as_str().map(str::to_owned)).collect() {
            Some(list) => Some(list),
            None => return Ok(Reply::bad("bad_allow")),
        },
        _ => return Ok(Reply::bad("bad_allow")),
    };
    if on.is_none() && allow.is_none() {
        return Ok(Reply::bad("nothing_to_change"));
    }
    Ok(
        match testmode::set(ctx, (actor, owner), on, allow.as_deref(), now_ms)? {
            Ok(s) => Reply::ok(view(&s)),
            Err(Refused::NotOwner) => Reply::forbidden("permission"),
            Err(Refused::BadAddress(a)) => {
                Reply::unprocessable("bad_address", json!({ "address": a }))
            }
        },
    )
}
