//! Agent feed routes (W7-03): `POST /ingest` takes a bearer agent token with scope
//! `dantalion.ingest` (the host verifies it; no session, no CSRF) and stages a
//! schema-checked body (per-token caps: 429). A person with `dantalion.label` reads
//! `GET /staging` and decides (+ CSRF): `POST /staging/promote {seqs}`,
//! `POST /staging/reject {seqs, reason}`.

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::json;

use crate::ingest::MAX_BYTES;
use crate::web::{error, failed, js, St, LABEL};
use crate::Staging;

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/ingest", post(ingest))
        .route("/staging", get(pending))
        .route("/staging/promote", post(promote))
        .route("/staging/reject", post(reject))
        .with_state(st)
}

async fn ingest(State(s): State<St>, req: Request) -> Response {
    let Some(token) = s.host.agent(req.headers()) else {
        return error(StatusCode::UNAUTHORIZED, "dantalion.agent_token");
    };
    let Ok(b) = to_bytes(req.into_body(), MAX_BYTES + 1).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    };
    let body = String::from_utf8_lossy(&b);
    match Staging(s.archive.clone()).ingest(&format!("agent:{token}"), &body) {
        Ok(out) => js(StatusCode::ACCEPTED, &json!(out)),
        Err(e) => failed(&e),
    }
}

async fn pending(State(s): State<St>, h: HeaderMap) -> Response {
    if let Err(r) = s.gate_as(&h, LABEL, true) {
        return *r;
    }
    match Staging(s.archive.clone()).pending() {
        Ok(v) => {
            let rows: Vec<_> = v
                .iter()
                .map(|(seq, i)| {
                    json!({"seq": seq, "id": i.id, "kind": i.kind.as_str(),
                "community": i.community, "title": i.title, "body": i.body, "created": i.created})
                })
                .collect();
            js(StatusCode::OK, &json!({ "rows": rows }))
        }
        Err(e) => failed(&e),
    }
}

#[derive(Deserialize)]
struct Decide {
    seqs: Vec<i64>,
    #[serde(default)]
    reason: String,
}

async fn decide(s: &St, req: Request) -> Result<(String, Decide), Box<Response>> {
    let who = s.gate(req.headers(), LABEL)?;
    let b = to_bytes(req.into_body(), 64 * 1024).await;
    let b = b.map_err(|_| Box::new(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large")))?;
    let d = serde_json::from_slice(&b)
        .map_err(|_| Box::new(error(StatusCode::BAD_REQUEST, "dantalion.bad_body")))?;
    Ok((who.id, d))
}

async fn promote(State(s): State<St>, req: Request) -> Response {
    let (who, d) = match decide(&s, req).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    match Staging(s.archive.clone()).promote(&d.seqs, &format!("member:{who}")) {
        Ok(n) => js(StatusCode::OK, &json!({ "promoted": n })),
        Err(e) => failed(&e),
    }
}

async fn reject(State(s): State<St>, req: Request) -> Response {
    let (who, d) = match decide(&s, req).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    match Staging(s.archive.clone()).reject(&d.seqs, &format!("member:{who}"), &d.reason) {
        Ok(n) => js(StatusCode::OK, &json!({ "rejected": n })),
        Err(e) => failed(&e),
    }
}
