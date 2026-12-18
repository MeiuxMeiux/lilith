//! Board view shapes for the admin client: `{ run, checks, rows }`, one row per seat with
//! kid, guardian, state, paid `{ state, method, cents, total }`, `checks: { id: { ok, by,
//! at } }` and the latest override `{ reason, by, at }`; the check editor's slugs.

use serde_json::{json, Map, Value};

use crate::board::{Filter, Line};
use crate::model::{Error, Result};
use crate::reqcheck::Check;
use crate::Runs;

fn check(c: &Check) -> Value {
    json!({ "id": c.id, "label": c.label, "required": c.required, "on": c.active })
}

/// Every check (the editor) or the active ones (the board), in board order.
pub(crate) fn checks(r: &Runs, all: bool) -> Result<Value> {
    let v: Vec<Value> = r
        .checks()?
        .iter()
        .filter(|c| all || c.active)
        .map(check)
        .collect();
    Ok(json!(v))
}

/// Latest override on a seat: (by, note, at).
fn last_override(r: &Runs, seat: &str) -> Result<Option<(String, String, i64)>> {
    let q = "SELECT by_user, note, at_ms FROM runs_events WHERE seat_id = ?1
             AND action = 'override' ORDER BY id DESC LIMIT 1";
    Ok(r.db.read(|t| t.opt(q, [seat]))?)
}

fn row(r: &Runs, l: &Line) -> Result<Value> {
    let s = &l.seat;
    let marks: Map<String, Value> = l
        .checks
        .iter()
        .map(|c| {
            (
                c.check.clone(),
                json!({ "ok": c.ok, "by": c.by, "at": c.at_ms }),
            )
        })
        .collect();
    let o = last_override(r, &s.id)?
        .map(|(by, reason, at)| json!({ "reason": reason, "by": by, "at": at }));
    Ok(json!({
        "seat": s.id, "kid": s.dependent, "guardian": s.guardian, "state": s.state,
        "paid": { "state": l.paid.state, "method": l.paid.method, "cents": s.paid_cents,
                  "total": s.total_cents },
        "checks": marks, "override": o,
    }))
}

/// Rows for `run` (filtered), optionally only `seats`, in board order.
pub(crate) fn rows(
    r: &Runs,
    run: &str,
    f: &Filter,
    seats: Option<&[String]>,
) -> Result<Vec<Value>> {
    r.board_rows(run, f)?
        .iter()
        .filter(|l| seats.is_none_or(|s| s.contains(&l.seat.id)))
        .map(|l| row(r, l))
        .collect()
}

/// One seat's row.
pub(crate) fn one(r: &Runs, seat: &str) -> Result<Value> {
    let run = r.seat(seat)?.run;
    let only = [seat.to_string()];
    rows(r, &run, &Filter::default(), Some(&only))?
        .pop()
        .ok_or(Error::Unknown)
}

/// The whole board.
pub(crate) fn board(r: &Runs, run: &str, f: &Filter) -> Result<Value> {
    let x = r.run(run)?;
    let q = "SELECT name FROM runs_templates WHERE id = ?1";
    let title = match &x.template {
        Some(t) => r.db.read(|c| c.opt::<(String,)>(q, [t]))?.map(|(n,)| n),
        None => None,
    };
    Ok(json!({
        "run": { "id": x.id, "title": title.unwrap_or_else(|| x.day.clone()),
                 "starts": x.starts_ms, "tz": x.tz, "cancelled": x.cancelled },
        "checks": checks(r, false)?,
        "rows": rows(r, run, f, None)?,
    }))
}

/// A check id from a label: [a-z0-9_], 1..32, not one of `taken`.
pub(crate) fn slug(label: &str, taken: &[String]) -> String {
    let mut s = String::new();
    for ch in label.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch);
        } else if !s.ends_with('_') && !s.is_empty() {
            s.push('_');
        }
    }
    let base: String = s.trim_end_matches('_').chars().take(28).collect();
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}_{n}");
        n += 1;
    }
    id
}
