//! W4-04 public routes through `Community::routes` with a fake host Gate: the vote
//! route answers 401 (no session), 403 (no CSRF or no `community.vote`), 400 (bad
//! body or sort), 200 (counted; the same value again toggles it off).
mod common;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use common::votes::{dee, vrig, DEE};
use common::{ADA, BO};
use lilith_plugin_community::{Community, Gate, Voter};
use lilith_sdk::Plugin;
use serde_json::{json, Value};
use tower::ServiceExt;

/// `x-who: <member>` is the session, `x-csrf: ok` the token; only ADA and DEE may vote.
struct Fake;
impl Gate for Fake {
    fn who(&self, head: &HeaderMap) -> Option<Voter> {
        let id = head.get("x-who")?.to_str().ok()?.to_string();
        let csrf_ok = head.get("x-csrf").is_some_and(|v| v == "ok");
        Some(Voter { id, csrf_ok })
    }
    fn can(&self, member: &str, perm: &str) -> bool {
        perm == "community.vote" && (member == ADA || member == DEE)
    }
}

fn call(p: &Community, req: Request<Body>) -> (StatusCode, Value) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let res = p.routes().unwrap().oneshot(req).await.unwrap();
        let s = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    })
}

fn vote(p: &Community, who: Option<&str>, csrf: bool, body: &str) -> (StatusCode, Value) {
    let mut r = Request::post("/c/docs/vote");
    if let Some(w) = who {
        r = r.header("x-who", w);
    }
    if csrf {
        r = r.header("x-csrf", "ok");
    }
    call(p, r.body(Body::from(body.to_string())).unwrap())
}

fn get(p: &Community, uri: &str) -> (StatusCode, Value) {
    call(p, Request::get(uri).body(Body::empty()).unwrap())
}

#[test]
fn vote_route_statuses_and_toggle() {
    let r = vrig("web-vote");
    let id = dee(&r.c, "docs", "a Nocturne note");
    let p = Community::new(r.c.clone()).with_gate(Arc::new(Fake));
    let up = json!({ "target": "comment", "id": id, "value": 1 }).to_string();
    assert_eq!(vote(&p, None, true, &up).0, StatusCode::UNAUTHORIZED);
    assert_eq!(vote(&p, Some(ADA), false, &up).0, StatusCode::FORBIDDEN);
    assert_eq!(vote(&p, Some(BO), true, &up).0, StatusCode::FORBIDDEN);
    assert_eq!(
        vote(&p, Some(ADA), true, "{nope").0,
        StatusCode::BAD_REQUEST
    );
    let other = json!({ "target": "poll", "id": id, "value": 1 }).to_string();
    assert_eq!(vote(&p, Some(ADA), true, &other).0, StatusCode::BAD_REQUEST);
    let ghost = json!({ "target": "comment", "id": "nope", "value": 1 }).to_string();
    assert_eq!(vote(&p, Some(ADA), true, &ghost).0, StatusCode::NOT_FOUND);
    let selfv = vote(&p, Some(DEE), true, &up);
    assert_eq!(selfv.0, StatusCode::BAD_REQUEST, "no self-votes");
    let (s, b) = vote(&p, Some(ADA), true, &up);
    assert_eq!(s, StatusCode::OK);
    assert_eq!((b["vote"].clone(), b["up"].clone()), (json!(1), json!(1)));
    let (s, b) = vote(&p, Some(ADA), true, &up);
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (b["vote"].clone(), b["up"].clone()),
        (json!(0), json!(0)),
        "toggle off"
    );
    let node = json!({ "target": "node", "value": -1 }).to_string();
    let (s, b) = vote(&p, Some(ADA), true, &node);
    assert_eq!((s, b["down"].clone()), (StatusCode::OK, json!(1)));
}

#[test]
fn read_route_sorts_and_refuses_bad_input() {
    let r = vrig("web-read");
    let old = dee(&r.c, "docs", "old");
    r.clock.advance(60_000);
    let new = dee(&r.c, "docs", "new");
    let p = Community::new(r.c.clone()).with_gate(Arc::new(Fake));
    let (s, b) = get(&p, "/c/docs?sort=new");
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["comments"][0]["id"], json!(new));
    let (_, b) = get(&p, "/c/docs?sort=old");
    assert_eq!(b["comments"][0]["id"], json!(old));
    assert_eq!(get(&p, "/c/docs").0, StatusCode::OK, "best by default");
    assert_eq!(get(&p, "/c/docs?sort=loud").0, StatusCode::BAD_REQUEST);
    assert_eq!(get(&p, "/c/bad%20id").0, StatusCode::NOT_FOUND);
    r.c.set_comments("docs", false).unwrap();
    assert_eq!(get(&p, "/c/docs").0, StatusCode::NOT_FOUND, "comments off");
}
