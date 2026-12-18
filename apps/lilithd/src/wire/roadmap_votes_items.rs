//! DS-61 item handlers: the ideas list with live counts and the caller's own vote, one
//! vote per account per item, and publishing (see `roadmap_votes.rs` for the contract).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_roadmap::Error;
use serde_json::json;

use super::{audited, gate, ok, St, MANAGE, VOTE};
use crate::perms::role_with;
use crate::state::{err, internal};

pub(super) async fn list(State(st): State<St>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = gate(&st, s.user, VOTE) {
        return *r;
    }
    let manage = role_with(&st.app, s.user, MANAGE).is_ok();
    let b = &st.board;
    let me = s.user.to_string();
    let all = match manage {
        true => b.all_items(),
        false => b.public_items(),
    };
    let read = (|| Ok::<_, Error>((all?, b.counts()?, b.voted(&me)?, b.voting()?)))();
    let (items, counts, mine, voting) = match read {
        Ok(v) => v,
        Err(e) => return internal(e),
    };
    let rows: Vec<_> = items
        .iter()
        .filter(|i| manage || i.status.as_str() != "archived")
        .map(|i| {
            json!({
                "id": i.id, "title": i.title, "status": i.status.as_str(), "public": i.public,
                "tags": i.tags, "votes": counts.get(&i.id).copied().unwrap_or(0),
                "mine": mine.contains(&i.id),
            })
        })
        .collect();
    ok(json!({ "voting": voting, "manage": manage, "items": rows }))
}

pub(super) async fn vote(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = gate(&st, s.user, VOTE) {
        return *r;
    }
    let cast = match st.board.vote(&id, &s.user.to_string()) {
        Ok(()) => true,
        Err(Error::Duplicate) => false,
        Err(Error::VotingOff) => return err(StatusCode::CONFLICT, "voting_off"),
        Err(Error::NoItem(_)) => return err(StatusCode::NOT_FOUND, "no_item"),
        Err(Error::NotMember) => return err(StatusCode::FORBIDDEN, "forbidden"),
        Err(Error::RateLimited) => return err(StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
        Err(e) => return internal(e),
    };
    let votes = match st.board.counts() {
        Ok(c) => c.get(&id).copied().unwrap_or(0),
        Err(e) => return internal(e),
    };
    let body = json!({ "item": id, "votes": votes, "mine": true, "cast": cast });
    if !cast {
        return ok(body);
    }
    audited(&st, s.user, "vote", &id, json!({ "item": id }), body)
}

#[derive(serde::Deserialize)]
pub(super) struct Public {
    public: bool,
}

pub(super) async fn public(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Public>,
) -> Response {
    if let Err(r) = gate(&st, s.user, MANAGE) {
        return *r;
    }
    match st.board.set_public(&id, b.public) {
        Ok(()) => {}
        Err(Error::NoItem(_)) => return err(StatusCode::NOT_FOUND, "no_item"),
        Err(e) => return internal(e),
    }
    let body = json!({ "item": id, "public": b.public });
    audited(&st, s.user, "public", &id, body.clone(), body)
}
