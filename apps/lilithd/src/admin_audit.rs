//! BURN A2-06: the activity log, read only. `GET /admin/api/audit` (roles.manage, live)
//! pages the hash-chained `audit_log` newest first by a `before` seq cursor (stable while
//! rows are appended), filtered by `person` (user id), `action` (prefix), `from`/`to` (ms).
//! A row is who (id + display name), the action, plain words, an id-like target and only
//! allowlisted detail fields: raw `data` (which may hold private text) never leaves here.
//! The answer also says whether the whole chain verifies.

use axum::extract::{RawQuery, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use lilith_auth::session::http::RequireSession;
use lilith_kernel::audit::{verify, Row, Verdict};
use serde_json::{json, Value};

#[path = "admin_audit_read.rs"]
mod read;
use read::{id_like, read_row, words};

use super::roles::MANAGE;
use crate::perms::role_with;
use crate::state::{internal, json, AppState};

/// Route table rows (chained into `perms::table`).
pub const ROUTES: &str = "GET /admin/api/audit perm:roles.manage";

const PAGE: i64 = 50;
const SCAN: i64 = 400;

pub fn routes() -> Router<AppState> {
    Router::new().route("/admin/api/audit", get(list))
}

#[derive(Default)]
struct Filter {
    person: Option<String>,
    action: Option<String>,
    from: Option<i64>,
    to: Option<i64>,
    before: Option<i64>,
}

fn filter(q: Option<&str>) -> Filter {
    let mut f = Filter::default();
    for (k, v) in form_urlencoded::parse(q.unwrap_or("").as_bytes()).filter(|p| !p.1.is_empty()) {
        match &*k {
            "person" => f.person = Some(v.into_owned()),
            "action" => f.action = Some(v.into_owned()),
            "from" => f.from = v.parse().ok(),
            "to" => f.to = v.parse().ok(),
            "before" => f.before = v.parse().ok(),
            _ => {}
        }
    }
    f
}

async fn list(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    RawQuery(q): RawQuery,
) -> Response {
    let f = filter(q.as_deref());
    if let Err(r) = role_with(&st, s.user, MANAGE) {
        return *r;
    }
    let read = st.store.read(|c| {
        let names: Vec<(String, String)> = c.all("SELECT id, display_name FROM users", [])?;
        let (mut rows, mut cur, mut next) = (Vec::new(), f.before.unwrap_or(i64::MAX), None);
        let like = format!("{}%", f.action.as_deref().unwrap_or("").replace(['%', '_'], ""));
        'scan: loop {
            let batch: Vec<Row> = c.all(
                "SELECT seq, ts, actor, action, target, data, prev_hash, hash FROM audit_log
                 WHERE seq < ?1 AND ts >= ?2 AND ts <= ?3 AND action LIKE ?4
                 ORDER BY seq DESC LIMIT ?5",
                (cur, f.from.unwrap_or(0), f.to.unwrap_or(i64::MAX), &like, SCAN),
            )?;
            let done = (batch.len() as i64) < SCAN;
            for Row { seq, ts, actor, action, target, data, .. } in batch {
                cur = seq;
                let (who, detail) = read_row(&actor, &data);
                if f.person.as_deref().is_some_and(|p| p != who) {
                    continue;
                }
                if rows.len() as i64 == PAGE {
                    next = rows.last().map(|r: &Value| r["seq"].clone());
                    break 'scan;
                }
                let name = names.iter().find(|n| n.0 == who).map(|n| n.1.clone());
                let target = if id_like(&target) { target } else { String::new() };
                rows.push(json!({ "seq": seq, "ts": ts, "who": who, "name": name,
                    "action": action, "words": words(&action), "target": target, "detail": detail }));
            }
            if done {
                break;
            }
        }
        let people: Vec<Value> = names.iter().map(|n| json!({ "id": n.0, "name": n.1 })).collect();
        Ok((rows, next, people))
    });
    let (rows, next, people) = match read {
        Ok(v) => v,
        Err(e) => return internal(e),
    };
    let chain = match verify(&st.store) {
        Ok(Verdict::Intact { rows, .. }) => json!({ "intact": true, "rows": rows }),
        Ok(Verdict::Broken { seq, .. }) => json!({ "intact": false, "at": seq }),
        Err(e) => return internal(e),
    };
    json(
        StatusCode::OK,
        json!({ "rows": rows, "next": next, "people": people, "chain": chain }),
    )
}
