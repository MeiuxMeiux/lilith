//! MSG-04 `GET /admin/help?sender=..` (`sms.manage`): the compliance guides from
//! [`crate::help`], `who` (the client registers, never us) and `kind`: the guide id the
//! sender matches, or null with no sender. The sender is only read, never stored or echoed.

use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::help::{classify, GUIDES, WHO};
use crate::web::{js, St};
use crate::web_gate::{staff, Need};

/// Longest sender read; longer is no sender at all.
const MAX_SENDER: usize = 40;

pub(crate) fn router(st: St) -> Router {
    Router::new().route("/admin/help", get(help)).with_state(st)
}

async fn help(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = staff(&s, req.headers(), Need::Read) {
        return *r;
    }
    let q = req.uri().query().unwrap_or("");
    let sender = form_urlencoded::parse(q.as_bytes())
        .find(|(k, _)| k == "sender")
        .map(|(_, v)| v.into_owned())
        .filter(|v| !v.trim().is_empty() && v.len() <= MAX_SENDER);
    let kind = sender.map(|v| classify(&v).guide().id);
    js(
        StatusCode::OK,
        &json!({ "who": WHO, "kind": kind, "guides": GUIDES }),
    )
}
