//! Public community routes (W4-04), mounted by the kernel gate under `/p/community`
//! (so a disabled plugin is 404 and its data stays):
//! - `GET /c/{subject}?sort=best|top|new|old|hot|controversial` (default `best`): the
//!   node's public comment tree ([`Comments::tree`]) plus the node's own counts, JSON.
//! - `POST /c/{subject}/vote` `{"target":"node"|"comment","id":..,"value":1|-1}`: a live
//!   session (401), a CSRF token (403) and the `community.vote` permission checked live
//!   by the host [`Gate`] (403), then [`Votes::vote`] (toggle, no self-votes).

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::comments::{Comments, Error};
use crate::votes::{Rank, Target, Votes};

pub use crate::gate::{Gate, Voter, VOTE_PERM};

#[derive(Clone)]
struct St {
    comments: Comments,
    votes: Votes,
    gate: Arc<dyn Gate>,
}

#[derive(Deserialize)]
struct Cast {
    target: String,
    #[serde(default)]
    id: String,
    value: i8,
}

pub(crate) fn subject_ok(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn js(code: StatusCode, v: &serde_json::Value) -> Response {
    let h = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, h, v.to_string()).into_response()
}

fn fail(e: &Error) -> Response {
    let code = match e {
        Error::NotMember => StatusCode::FORBIDDEN, // signed in, but not a member
        e => e.status(),
    };
    js(code, &json!({ "error": e.to_string() }))
}

fn sort_of(uri: &Uri) -> Option<Rank> {
    let q = uri.query().unwrap_or("");
    let s = q.split('&').find_map(|kv| kv.strip_prefix("sort="));
    s.map_or(Some(Rank::Best), Rank::parse)
}

async fn read(State(s): State<St>, Path(subject): Path<String>, uri: Uri) -> Response {
    if !subject_ok(&subject) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(sort) = sort_of(&uri) else {
        return fail(&Error::Bad(
            "sort must be best|top|new|old|hot|controversial",
        ));
    };
    let r = s.comments.comments_on(&subject).and_then(|on| match on {
        true => Ok((
            s.comments.tree(&subject, sort)?,
            s.votes.tally(&Target::Node(subject.clone()))?,
        )),
        false => Err(Error::Off),
    });
    match r {
        Ok((tree, n)) => {
            let body = json!({ "subject": subject, "up": n.up, "down": n.down, "comments": tree });
            js(StatusCode::OK, &body)
        }
        Err(e) => fail(&e),
    }
}

async fn vote(
    State(s): State<St>,
    Path(subject): Path<String>,
    head: HeaderMap,
    body: Bytes,
) -> Response {
    if !subject_ok(&subject) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(who) = s.gate.who(&head) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !who.csrf_ok || !s.gate.can(&who.id, VOTE_PERM) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(cast) = serde_json::from_slice::<Cast>(&body) else {
        return fail(&Error::Bad("body must be {target, id, value}"));
    };
    let t = match cast.target.as_str() {
        "node" if cast.id.is_empty() || cast.id == subject => Target::Node(subject),
        "comment" if s.comments.on_node(&cast.id, &subject) => Target::Comment(cast.id),
        "comment" => return fail(&Error::NoComment(cast.id)),
        _ => return fail(&Error::Bad("target must be node or comment")),
    };
    match s
        .votes
        .vote(&who.id, &t, cast.value)
        .and_then(|v| Ok((v, s.votes.tally(&t)?)))
    {
        Ok((v, n)) => js(
            StatusCode::OK,
            &json!({ "vote": v, "up": n.up, "down": n.down }),
        ),
        Err(e) => fail(&e),
    }
}

/// The public routes over `comments` with the host's `gate`.
pub fn router(comments: Comments, gate: Arc<dyn Gate>) -> Router {
    let votes = Votes::new(comments.clone());
    Router::new()
        .route("/c/{subject}", get(read))
        .route("/c/{subject}/vote", post(vote))
        .with_state(St {
            comments,
            votes,
            gate,
        })
}
