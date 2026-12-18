//! W5-08 shared kit (`mod members_kit;` beside `mod rig;`): one kernel `ManualClock` per
//! binary installed as the Anansi clock before any boot, so the sign-up form's time token
//! passes by `advance`; requests carry a `ConnectInfo` peer like the real server's.
#![allow(dead_code)]

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilith_auth::webauthn::softkey::SoftKey;
use lilith_auth::webauthn::CreationChallengeResponse;
use lilith_kernel::limits::ManualClock;
use lilith_store::Ulid;
use serde_json::{json, Value};

use crate::rig::{self, parse, Rig, Who};

pub const BEGIN: &str = "/admin/api/auth/sign-up/begin";
pub const FINISH: &str = "/admin/api/auth/sign-up/finish";
pub const SWITCH: &str = "/admin/api/settings/sign-up";
/// Past the policy's `min_ms` (2 s default).
pub const HUMAN_MS: u64 = 3_000;

/// The binary's clock (installed on first use; every later boot's guard reads it).
pub fn clock() -> &'static ManualClock {
    crate::rig::clocks::anansi()
}

/// A booted product (clock installed first).
pub fn rig() -> Rig {
    clock();
    rig::rig()
}

/// `method url` from `peer` with a body of content type `ct` (none when empty).
pub fn req(method: &str, url: &str, peer: &str, ct: &str, body: &str) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(url);
    if !ct.is_empty() {
        b = b.header("content-type", ct);
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

/// The owner opens (or closes) sign-up through the admin switch.
pub async fn switch(r: &Rig, owner: &Who, open: bool) {
    let body = json!({ "open": open }).to_string();
    let (code, _, text) = r.call("PUT", SWITCH, Some(owner), true, Some(&body)).await;
    assert_eq!(code, 200, "{text}");
}

/// GET the sign-up fields as `peer`: (status, body).
pub async fn fields(r: &Rig, peer: &str) -> (u16, Value) {
    let (code, _, text) = r.send(req("GET", BEGIN, peer, "", "")).await;
    let v = serde_json::from_str(&text).unwrap_or(Value::Null);
    (code, v)
}

/// POST the begin form (hidden fields + handle, name, email) after a human pause.
pub async fn begin(r: &Rig, peer: &str, handle: &str) -> (u16, Value) {
    let (code, f) = fields(r, peer).await;
    assert_eq!(code, 200, "{f}");
    post_begin(r, peer, &f, handle).await
}

/// POST the begin form with fields `f` (from [`fields`]) after a human pause.
pub async fn post_begin(r: &Rig, peer: &str, f: &Value, handle: &str) -> (u16, Value) {
    clock().advance(HUMAN_MS);
    let mut pairs: Vec<(String, String)> = f["fields"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
        .collect();
    pairs.push(("handle".into(), handle.into()));
    pairs.push(("display_name".into(), format!("Nocturne {handle}")));
    pairs.push(("email".into(), format!("{handle}@nocturne.example")));
    let body = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(&pairs)
        .finish();
    let ct = "application/x-www-form-urlencoded";
    let (code, _, text) = r.send(req("POST", BEGIN, peer, ct, &body)).await;
    let v = serde_json::from_str(&text).unwrap_or(Value::Null);
    (code, v)
}

/// A full sign-up as `peer` with a SoftKey: the new user id.
pub async fn sign_up(r: &Rig, peer: &str, handle: &str) -> Ulid {
    let (code, b) = begin(r, peer, handle).await;
    assert_eq!(code, 200, "{b}");
    let ccr: CreationChallengeResponse = serde_json::from_value(b["options"].clone()).unwrap();
    let mut key = SoftKey::new(handle, &r.booted.state.origin);
    let cred = key.register(&ccr);
    let body = json!({ "challenge": b["challenge"], "credential": cred, "label": "Laptop" });
    let ct = "application/json";
    let (code, _, text) = r
        .send(req("POST", FINISH, peer, ct, &body.to_string()))
        .await;
    assert_eq!(code, 200, "{text}");
    parse(&text)["user"].as_str().unwrap().parse().unwrap()
}

/// `SELECT COUNT(*) ...` on the product store.
pub fn count(r: &Rig, sql: &str) -> i64 {
    let (n,): (i64,) = r.booted.state.store.read(|c| c.one(sql, [])).unwrap();
    n
}
