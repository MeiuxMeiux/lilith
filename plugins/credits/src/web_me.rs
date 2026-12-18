//! The signed-in member's own credits; a member never names a holder, so they only ever
//! see their own rows. Both routes are 401 without a session and `no-store`.
//! - `GET /me`: balance (today's free grant applied lazily, once per UTC day), today's
//!   free units, live holds, live entitlements and the member's day cap.
//! - `GET /me/history?limit=&before=`: own grants and settled spends, newest first;
//!   `next` is the cursor for the following page (absent on the last one).

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{json, Value};

use crate::web::{error, failed, js, St};
use crate::{Holder, DAY_MS};

/// History page size: default and most.
pub const PAGE: i64 = 50;
pub const MAX_PAGE: i64 = 100;

fn holder(s: &St, req: &Request) -> Result<Holder, StatusCode> {
    let who = s.caller(req.headers())?;
    Holder::member(&who.id).map_err(|_| StatusCode::UNAUTHORIZED)
}

async fn me(State(s): State<St>, req: Request) -> Response {
    let h = match holder(&s, &req) {
        Ok(h) => h,
        Err(r) => return r.into_response(),
    };
    let c = s.live();
    let (balance, now) = match c.balance(&h).and_then(|b| Ok((b, c.now()?))) {
        Ok(v) => v,
        Err(e) => return failed(&e),
    };
    let day = now / DAY_MS as i64;
    let k = h.key();
    let read = c.store.read(|t| {
        let daily = t.opt::<(i64,)>(
            "SELECT units FROM credits_grants
             WHERE holder = ?1 AND kind = 'daily_free' AND day = ?2",
            (k, day),
        )?;
        let holds = t.all::<(String, String, i64, i64)>(
            "SELECT id, feature, units, expires_ms FROM credits_holds
             WHERE holder = ?1 AND status = 'reserved' AND expires_ms > ?2
             ORDER BY created_ms, id",
            (k, now),
        )?;
        let ents = t.all::<(String, String, Option<i64>)>(
            "SELECT feature, action, expires_ms FROM credits_entitlements e
             WHERE holder = ?1 AND seq = (SELECT MAX(seq) FROM credits_entitlements
                 WHERE holder = ?1 AND feature = e.feature)
             ORDER BY feature",
            [k],
        )?;
        Ok((daily, holds, ents))
    });
    let Ok((daily, holds, ents)) = read else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let holds: Vec<Value> = holds
        .into_iter()
        .map(|(id, f, u, e)| json!({ "id": id, "feature": f, "units": u, "expires_ms": e }))
        .collect();
    let ents: Vec<Value> = ents
        .into_iter()
        .filter(|(_, a, e)| a == "grant" && e.is_none_or(|e| e > now))
        .map(|(f, _, e)| json!({ "feature": f, "expires_ms": e }))
        .collect();
    let body = json!({
        "member": k,
        "balance": balance,
        "daily_free": daily.map_or(0, |d| d.0),
        "day_cap": c.config().member_day_cap,
        "holds": holds,
        "entitlements": ents,
    });
    js(StatusCode::OK, &body)
}

/// `(limit, before)` from the query; `before` is `"<ms>_<id>"`. Bad values: `None`.
fn page(q: Option<&str>) -> Option<(i64, Option<(i64, String)>)> {
    let (mut limit, mut before) = (PAGE, None);
    for (k, v) in q.unwrap_or("").split('&').filter_map(|p| p.split_once('=')) {
        match k {
            "limit" => limit = v.parse().ok().filter(|n| (1..=MAX_PAGE).contains(n))?,
            "before" => {
                let (ms, id) = v.split_once('_')?;
                let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric());
                before = Some((ms.parse().ok()?, ok.then(|| id.to_string())?));
            }
            _ => {}
        }
    }
    Some((limit, before))
}

async fn history(State(s): State<St>, req: Request) -> Response {
    let h = match holder(&s, &req) {
        Ok(h) => h,
        Err(r) => return r.into_response(),
    };
    let Some((limit, before)) = page(req.uri().query()) else {
        return error(StatusCode::BAD_REQUEST, "credits.bad_page");
    };
    let (bms, bid) = before.unwrap_or((i64::MAX, String::new()));
    let rows = s.credits.store.read(|t| {
        t.all::<(String, i64, Option<i64>, String)>(
            "SELECT what, units, exp, at || '_' || id FROM (
                 SELECT 'grant:' || kind AS what, units, created_ms AS at,
                     expires_ms AS exp, id FROM credits_grants WHERE holder = ?1
                 UNION ALL
                 SELECT 'spend:' || feature, units, COALESCE(settled_ms, created_ms), NULL, id
                 FROM credits_holds WHERE holder = ?1 AND status = 'settled')
             WHERE ?3 = '' OR at < ?2 OR (at = ?2 AND id < ?3)
             ORDER BY at DESC, id DESC LIMIT ?4",
            (h.key(), bms, &bid, limit + 1),
        )
    });
    let Ok(mut rows) = rows else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let more = rows.len() > usize::try_from(limit).unwrap_or(0);
    rows.truncate(usize::try_from(limit).unwrap_or(0));
    let next = more.then(|| rows.last().map(|r| r.3.clone())).flatten();
    let items: Vec<Value> = rows
        .into_iter()
        .map(|(tw, u, exp, cur)| {
            let (ty, what) = tw.split_once(':').unwrap_or(("grant", &tw));
            let at = cur.split('_').next().and_then(|a| a.parse::<i64>().ok());
            json!({ "type": ty, "what": what, "units": u, "at_ms": at, "expires_ms": exp })
        })
        .collect();
    js(StatusCode::OK, &json!({ "items": items, "next": next }))
}

/// The member routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/me", get(me))
        .route("/me/history", get(history))
        .with_state(st)
}
