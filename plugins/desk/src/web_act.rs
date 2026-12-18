//! Desk write routes (see [`crate::web`] for the table): session + CSRF, then the
//! desk call, which checks its permission live.

use axum::body::Bytes;
use axum::extract::{Path, State as Ax};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::error::Error;
use crate::model::{Action, Edit, Kind};
use crate::web::{caller, fail, id_ok, reply, St};

#[derive(Deserialize)]
pub(crate) struct Pitch {
    kind: Kind,
    headline: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct Note {
    #[serde(default)]
    note: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct Ttl {
    ttl_ms: Option<i64>,
}

/// Parse `body` as `T` (an empty body is `T::default()` when `empty` is given).
fn parse<T: DeserializeOwned>(body: &Bytes, empty: Option<T>) -> Result<T, Box<Response>> {
    if body.is_empty() {
        if let Some(d) = empty {
            return Ok(d);
        }
    }
    serde_json::from_slice(body).map_err(|e| Box::new(fail(&Error::Bad(e.to_string()))))
}

/// Session + CSRF + a well-formed id; `Err` is the response to send.
fn gate(s: &St, head: &HeaderMap, id: &str) -> Result<String, Box<Response>> {
    if !id_ok(id) {
        return Err(Box::new(StatusCode::NOT_FOUND.into_response()));
    }
    caller(s, head, true)
}

macro_rules! tri {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(r) => return *r,
        }
    };
}

pub(crate) async fn pitch(Ax(s): Ax<St>, head: HeaderMap, body: Bytes) -> Response {
    let who = tri!(caller(&s, &head, true));
    let p: Pitch = tri!(parse(&body, None));
    if p.headline.chars().count() > 300 {
        return fail(&Error::Bad("headline: at most 300 characters".into()));
    }
    reply(s.desk.pitch(&who, p.kind, &p.headline))
}

pub(crate) async fn edit(
    Ax(s): Ax<St>,
    Path(id): Path<String>,
    head: HeaderMap,
    body: Bytes,
) -> Response {
    let who = tri!(gate(&s, &head, &id));
    let e: Edit = tri!(parse(&body, None));
    reply(s.desk.edit(&who, &id, &e))
}

pub(crate) async fn act(
    Ax(s): Ax<St>,
    Path((id, action)): Path<(String, String)>,
    head: HeaderMap,
    body: Bytes,
) -> Response {
    let who = tri!(gate(&s, &head, &id));
    let Ok(action) = action.parse::<Action>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let n: Note = tri!(parse(&body, Some(Note::default())));
    reply(s.desk.act(&who, &id, action, &n.note))
}

pub(crate) async fn lock(Ax(s): Ax<St>, Path(id): Path<String>, head: HeaderMap) -> Response {
    let who = tri!(gate(&s, &head, &id));
    reply(s.desk.lock(&who, &id))
}

pub(crate) async fn unlock(Ax(s): Ax<St>, Path(id): Path<String>, head: HeaderMap) -> Response {
    let who = tri!(gate(&s, &head, &id));
    reply(s.desk.unlock(&who, &id))
}

pub(crate) async fn mint(
    Ax(s): Ax<St>,
    Path(id): Path<String>,
    head: HeaderMap,
    body: Bytes,
) -> Response {
    let who = tri!(gate(&s, &head, &id));
    let t: Ttl = tri!(parse(&body, Some(Ttl::default())));
    reply(s.desk.mint_link(&who, &id, t.ttl_ms))
}

pub(crate) async fn link_op(
    Ax(s): Ax<St>,
    Path((id, op)): Path<(String, String)>,
    head: HeaderMap,
) -> Response {
    let who = tri!(gate(&s, &head, &id));
    match op.as_str() {
        "rotate" => reply(s.desk.rotate_link(&who, &id)),
        "revoke" => reply(s.desk.revoke_link(&who, &id)),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
