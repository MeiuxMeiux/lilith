//! Moderation route handlers (W4-04d); the gate, helpers and router live in `super`.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

use super::{actor, body, done, fail, js, St, RULES_PERM};
use crate::comments::Error;
use crate::moderation::HoldRules;
use crate::web::subject_ok;
#[derive(Deserialize)]
struct Act {
    #[serde(default)]
    reason: String,
    until: Option<i64>,
}

#[derive(Deserialize)]
struct Flag {
    comment: String,
    reason: String,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize)]
struct Rules {
    new_days: u32,
    links: bool,
    max_mentions: u32,
}

pub(super) async fn queue(State(s): State<St>, head: HeaderMap) -> Response {
    let id = match actor(&s, &head, false, true) {
        Ok(id) => id,
        Err(r) => return *r,
    };
    match s.c.queue(&id) {
        Ok(q) => {
            let items: Vec<_> = q
                .iter()
                .map(|i| {
                    json!({ "comment": i.comment, "node": i.node,
                "author": i.author, "held": i.held, "open_flags": i.open_flags,
                "reasons": i.reasons, "excerpt": i.excerpt })
                })
                .collect();
            js(StatusCode::OK, &json!({ "items": items }))
        }
        Err(e) => fail(&e),
    }
}

pub(super) async fn comment(
    State(s): State<St>,
    Path((cid, action)): Path<(String, String)>,
    head: HeaderMap,
    b: Bytes,
) -> Response {
    let r = actor(&s, &head, true, true).and_then(|id| Ok((id, body::<Act>(&b)?)));
    let (id, a) = match r {
        Ok(v) => v,
        Err(r) => return *r,
    };
    done(match action.as_str() {
        "approve" => s.c.approve(&id, &cid, &a.reason),
        "hide" => s.c.hide(&id, &cid, &a.reason),
        _ => return StatusCode::NOT_FOUND.into_response(),
    })
}

pub(super) async fn member(
    State(s): State<St>,
    Path((mid, action)): Path<(String, String)>,
    head: HeaderMap,
    b: Bytes,
) -> Response {
    if !subject_ok(&mid) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let r = actor(&s, &head, true, true).and_then(|id| Ok((id, body::<Act>(&b)?)));
    let (id, a) = match r {
        Ok(v) => v,
        Err(r) => return *r,
    };
    done(match action.as_str() {
        "ban" => s.c.ban(&id, &mid, &a.reason, a.until),
        "unban" => s.c.unban(&id, &mid, &a.reason),
        "shadow" => s.c.shadow_limit(&id, &mid, &a.reason, a.until),
        "unshadow" => s.c.unshadow(&id, &mid, &a.reason),
        _ => return StatusCode::NOT_FOUND.into_response(),
    })
}

pub(super) async fn rules_get(State(s): State<St>, head: HeaderMap) -> Response {
    if let Err(r) = actor(&s, &head, false, true) {
        return *r;
    }
    match s.c.hold_rules() {
        Ok(h) => js(
            StatusCode::OK,
            &json!({ "new_days": h.new_days, "links": h.links,
            "max_mentions": h.max_mentions }),
        ),
        Err(e) => fail(&e),
    }
}

pub(super) async fn rules_put(State(s): State<St>, head: HeaderMap, b: Bytes) -> Response {
    let r = match actor(&s, &head, true, true) {
        Ok(id) if !s.gate.can(&id, RULES_PERM) => return StatusCode::FORBIDDEN.into_response(),
        Ok(_) => body::<Rules>(&b),
        Err(r) => Err(r),
    };
    match r {
        Ok(r) => done(s.c.set_hold_rules(HoldRules {
            new_days: r.new_days,
            links: r.links,
            max_mentions: r.max_mentions,
        })),
        Err(r) => *r,
    }
}

pub(super) async fn flag(
    State(s): State<St>,
    Path(subject): Path<String>,
    head: HeaderMap,
    b: Bytes,
) -> Response {
    if !subject_ok(&subject) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let r = actor(&s, &head, true, false).and_then(|id| Ok((id, body::<Flag>(&b)?)));
    let (id, f) = match r {
        Ok(v) => v,
        Err(r) => return *r,
    };
    if !s.c.on_node(&f.comment, &subject) {
        return fail(&Error::NoComment(f.comment));
    }
    done(s.c.flag(&id, &f.comment, &f.reason, &f.note))
}
