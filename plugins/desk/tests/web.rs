//! W4-09 routes through `DeskPlugin::routes` with a fake host Gate: 401 without a
//! session, 403 without CSRF or the permission, 409 with holder + expiry on a lock
//! conflict, 200 on success; the draft link reads without a session.
mod common;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, Request};
use common::*;
use lilith_plugin_desk::lock::LOCK_MS;
use lilith_plugin_desk::{Caller, DeskPlugin, Gate};
use lilith_sdk::Plugin;
use serde_json::{json, Value};
use tower::ServiceExt;

/// `x-who` is the session, `x-csrf: ok` the token.
struct Fake;
impl Gate for Fake {
    fn who(&self, head: &HeaderMap) -> Option<Caller> {
        let id = head.get("x-who")?.to_str().ok()?.to_string();
        let csrf_ok = head.get("x-csrf").is_some_and(|v| v == "ok");
        Some(Caller { id, csrf_ok })
    }
}

fn call(
    p: &DeskPlugin,
    m: &str,
    uri: &str,
    who: Option<&str>,
    csrf: bool,
    body: &str,
) -> (u16, Value) {
    let mut r = Request::builder().method(m).uri(uri);
    if let Some(w) = who {
        r = r.header("x-who", w);
    }
    if csrf {
        r = r.header("x-csrf", "ok");
    }
    let req = r.body(Body::from(body.to_string())).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    rt.block_on(async {
        let res = p.routes().unwrap().oneshot(req).await.unwrap();
        let s = res.status().as_u16();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    })
}

#[test]
fn statuses_lock_conflict_and_draft_link() {
    let r = rig("web");
    let p = r.plugin(Arc::new(Fake));
    let pitch = json!({ "kind": "feature", "headline": "Night mode" }).to_string();
    assert_eq!(call(&p, "POST", "/stories", None, false, &pitch).0, 401);
    assert_eq!(
        call(&p, "POST", "/stories", Some(WRITER), false, &pitch).0,
        403,
        "no CSRF"
    );
    assert_eq!(
        call(&p, "POST", "/stories", Some(BOT), true, &pitch).0,
        403,
        "no desk.pitch"
    );
    let (code, s) = call(&p, "POST", "/stories", Some(WRITER), true, &pitch);
    assert_eq!(code, 200, "{s}");
    let id = s["id"].as_str().unwrap().to_string();
    let act = |who, a: &str| {
        call(
            &p,
            "POST",
            &format!("/stories/{id}/act/{a}"),
            Some(who),
            true,
            "",
        )
    };
    assert_eq!(act(WRITER, "start").0, 409, "illegal from pitch");
    assert_eq!(act(WRITER, "accept").0, 403);
    assert_eq!(act(WRITER, "nonsense").0, 404);
    for a in ["accept", "start", "submit"] {
        assert_eq!(act(OWNER, a).0, 200, "{a}");
    }
    let lock = format!("/stories/{id}/lock");
    assert_eq!(call(&p, "POST", &lock, Some(ED), true, "").0, 200);
    let (code, v) = call(&p, "POST", &lock, Some(ED2), true, "");
    assert_eq!(
        (code, v["holder"].clone(), v["expires_at"].clone()),
        (409, json!(ED), json!(T0 + LOCK_MS))
    );
    let (code, v) = call(&p, "GET", &format!("/stories/{id}"), Some(ED2), false, "");
    assert_eq!((code, v["state"].clone()), (200, json!("pending")));
    let (code, v) = call(&p, "GET", "/stories?state=pending", Some(ED2), false, "");
    assert_eq!((code, v[0]["id"].clone()), (200, json!(id)));
    let (code, v) = call(
        &p,
        "GET",
        &format!("/stories/{id}/checklist"),
        Some(ED),
        false,
        "",
    );
    assert_eq!((code, v.as_array().map(Vec::len)), (200, Some(8)));
    let (code, v) = act(OWNER, "publish");
    assert_eq!(code, 409, "ED holds the lock: {v}");

    let (code, m) = call(
        &p,
        "POST",
        &format!("/stories/{id}/links"),
        Some(ED),
        true,
        "",
    );
    assert_eq!(code, 200, "{m}");
    let tok = m["token"].as_str().unwrap();
    let (code, v) = call(&p, "GET", &format!("/draft/{tok}"), None, false, "");
    assert_eq!((code, v["id"].clone()), (200, json!(id)));
    let lid = m["link"]["id"].as_str().unwrap();
    assert_eq!(
        call(
            &p,
            "POST",
            &format!("/links/{lid}/revoke"),
            Some(ED),
            true,
            ""
        )
        .0,
        200
    );
    assert_eq!(
        call(&p, "GET", &format!("/draft/{tok}"), None, false, "").0,
        404
    );
}

#[test]
fn unwired_plugin_only_pings() {
    let p = DeskPlugin::default();
    assert_eq!(call(&p, "GET", "/ping", None, false, "").0, 200);
    assert_eq!(call(&p, "GET", "/stories", Some(ED), false, "").0, 404);
}
