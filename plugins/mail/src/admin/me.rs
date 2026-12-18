//! My notifications (DD-15 contract for the DD-11 panel, ui/admin/notify/src/api.js):
//!
//! - `GET  /api/notify/me` -> `{ kinds: [{ kind, on, locked, why? }], digest: { time, tz } }`
//! - `PUT  /api/notify/me/kinds/{kind}` `{ on }` -> `{ kind, on }` (409 `locked` + why)
//! - `PUT  /api/notify/me/digest` `{ time: "HH:MM" }` -> `{ time, tz }`
//!
//! Personal: any signed-in user, own rows only (CSRF on the PUTs, agents refused, see
//! [`super::handle`]). Role defaults: staff when the user may read mail ([`super::PERM_VIEW`]),
//! else customer. The host does not yet say whether a booking is affected, so nothing is
//! locked here (`affected = false`); `tz` is empty until the site has a configured zone.

use axum::extract::{Path, Request, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, put};
use axum::Router;
use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::route::{go, St};
use super::{Gate, Op, Reply, Who};
use crate::notify::prefs::{self, Pref, Refused};
use crate::notify::{Kind, Role};

const LOCKED_WHY: &str = "Pickup changes stay on while one of your bookings is affected.";

/// The notify routes, merged into the admin router before its state is set.
pub(crate) fn routes() -> Router<St> {
    Router::new()
        .route("/api/notify/me", get(|s, req| go(s, Op::NotifyMe, req)))
        .route(
            "/api/notify/me/kinds/{kind}",
            put(
                |s: State<St>, Path(k): Path<String>, req: Request| async move {
                    match Kind::parse(&k) {
                        Some(kind) => go(s, Op::NotifyKind(kind), req).await,
                        None => {
                            let h = [(header::CONTENT_TYPE, "application/json")];
                            (StatusCode::BAD_REQUEST, h, r#"{"error":"unknown_kind"}"#)
                                .into_response()
                        }
                    }
                },
            ),
        )
        .route(
            "/api/notify/me/digest",
            put(|s, req| go(s, Op::NotifyDigest, req)),
        )
}

/// Default set for `who`: staff when they may read mail, else customer.
pub(crate) fn role(gate: &dyn Gate, who: &Who) -> Role {
    if gate.can(who, super::PERM_VIEW) {
        Role::Staff
    } else {
        Role::Customer
    }
}

fn hhmm(m: i64) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn minutes(t: &str) -> Option<i64> {
    let (h, m) = t.split_once(':')?;
    let ok = h.len() == 2 && m.len() == 2;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    (ok && (0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

fn kind_json(p: &Pref) -> Value {
    let mut v = json!({ "kind": p.kind.as_str(), "on": p.on, "locked": p.locked });
    if p.locked {
        v["why"] = json!(LOCKED_WHY);
    }
    v
}

fn digest_json(p: &Pref) -> Value {
    let time = hhmm(p.at_min.unwrap_or(18 * 60));
    json!({ "time": time, "tz": "" })
}

/// Serve one notify op for the signed-in user `who` (id, role defaults).
pub(crate) fn run<H>(
    ctx: &Ctx<'_, H>,
    who: (&str, Role),
    op: Op,
    body: Option<Value>,
    now_ms: i64,
) -> Result<Reply, CapError> {
    let affected = false;
    match op {
        Op::NotifyMe => {
            let all = prefs::list(ctx, who, affected)?;
            let digest = all.iter().find(|p| p.kind == Kind::DigestDaily);
            let kinds: Vec<Value> = all.iter().map(kind_json).collect();
            Ok(Reply::ok(
                json!({ "kinds": kinds, "digest": digest.map(digest_json) }),
            ))
        }
        Op::NotifyKind(kind) => {
            let Some(on) = body.as_ref().and_then(|b| b["on"].as_bool()) else {
                return Ok(Reply::bad("bad_json"));
            };
            Ok(
                match prefs::set(ctx, who, kind, (on, None), affected, now_ms)? {
                    Ok(p) => Reply::ok(json!({ "kind": p.kind.as_str(), "on": p.on })),
                    Err(Refused::Locked) => Reply::err(409, "locked", json!({ "why": LOCKED_WHY })),
                    Err(Refused::BadTime) => Reply::bad("bad_time"),
                },
            )
        }
        Op::NotifyDigest => {
            let t = body
                .as_ref()
                .and_then(|b| b["time"].as_str())
                .and_then(minutes);
            let Some(at) = t else {
                return Ok(Reply::bad("bad_time"));
            };
            let on = prefs::get(ctx, who, Kind::DigestDaily, affected)?.on;
            Ok(
                match prefs::set(
                    ctx,
                    who,
                    Kind::DigestDaily,
                    (on, Some(at)),
                    affected,
                    now_ms,
                )? {
                    Ok(p) => Reply::ok(digest_json(&p)),
                    Err(_) => Reply::bad("bad_time"),
                },
            )
        }
        _ => Ok(Reply::not_found()),
    }
}
