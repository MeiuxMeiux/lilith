//! `GET /admin/inquiries?status=&limit=&before=`: inquiries newest first, optionally one
//! status; `before` is the `next` cursor of the previous page (`"<ms>_<id>"`). The
//! caller has passed the admin gate already.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

use crate::web::{error, js, St};
use crate::Status;

/// Page size: default and most.
pub const PAGE: i64 = 50;
pub const MAX_PAGE: i64 = 100;

type Cursor = Option<(i64, String)>;

/// `(status, limit, before)` from the query; any bad value is `None`.
fn parse(q: Option<&str>) -> Option<(Option<Status>, i64, Cursor)> {
    let (mut status, mut limit, mut before) = (None, PAGE, None);
    for (k, v) in q.unwrap_or("").split('&').filter_map(|p| p.split_once('=')) {
        match k {
            "status" => status = Some(Status::parse(v)?),
            "limit" => limit = v.parse().ok().filter(|n| (1..=MAX_PAGE).contains(n))?,
            "before" => {
                let (ms, id) = v.split_once('_')?;
                let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric());
                before = Some((ms.parse().ok()?, ok.then(|| id.to_string())?));
            }
            _ => {}
        }
    }
    Some((status, limit, before))
}

pub(crate) fn list(s: &St, q: Option<&str>) -> Response {
    let Some((status, limit, before)) = parse(q) else {
        return error(StatusCode::BAD_REQUEST, "intake.bad_page");
    };
    let st = status.map_or("", Status::as_str);
    let (bms, bid) = before.unwrap_or((i64::MAX, String::new()));
    let rows = s.intake.store.read(|t| {
        t.all::<(String, String)>(
            "SELECT created_ms || '_' || id, json_object('id', id, 'contact', contact,
                 'need', need, 'source', source, 'flagged', json(iif(flagged, 'true', 'false')),
                 'status', status, 'created_ms', created_ms)
             FROM intake_inquiries
             WHERE (?1 = '' OR status = ?1)
               AND (?3 = '' OR created_ms < ?2 OR (created_ms = ?2 AND id < ?3))
             ORDER BY created_ms DESC, id DESC LIMIT ?4",
            (st, bms, &bid, limit + 1),
        )
    });
    let Ok(mut rows) = rows else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let n = usize::try_from(limit).unwrap_or(0);
    let more = rows.len() > n;
    rows.truncate(n);
    let next = more.then(|| rows.last().map(|r| r.0.clone())).flatten();
    let items: Vec<Value> = rows
        .into_iter()
        .filter_map(|(_, j)| serde_json::from_str(&j).ok())
        .collect();
    js(StatusCode::OK, &json!({ "items": items, "next": next }))
}
