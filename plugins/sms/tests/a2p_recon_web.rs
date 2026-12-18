//! SMS-A2P-RECON routes: `GET /admin/a2p/stuck` (staff) and `POST /admin/a2p/resolve`
//! (CSRF + step-up, sms.manage live); an agent token (bearer, no session) is never a caller.
use crate::common;
mod web_a2p_kit;
use crate::web_rig;

use std::sync::atomic::Ordering;

use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use common::ACCOUNT;
use lilith_plugin_sms::{FakeA2p, STUCK_AFTER_MS};
use serde_json::json;
use web_a2p_kit::kit;
use web_rig::{call, send};

#[tokio::test]
async fn routes_list_and_resolve_behind_the_gate() {
    let k = kit(Some(FakeA2p::new(ACCOUNT).failing()));
    let h = k.plan("brand").await;
    k.hashed("/admin/a2p/approve", &h, true).await;
    assert_eq!(
        k.hashed("/admin/a2p/run", &h, true).await.0,
        StatusCode::BAD_GATEWAY
    );
    k.host.rig.clock.fetch_add(STUCK_AFTER_MS, Ordering::SeqCst);
    let (c, v) = k.go("GET", "/admin/a2p/stuck", false, false, "").await;
    assert_eq!(
        (c, v["stuck"][0]["gen"].as_u64()),
        (StatusCode::OK, Some(0))
    );
    let member = call("GET", "/admin/a2p/stuck", "member", false, false, "");
    assert_eq!(send(&k.app, member).await.0, StatusCode::FORBIDDEN);
    let body = json!({ "step": "brand", "gen": 0, "outcome": "released" }).to_string();
    let p = "/admin/a2p/resolve";
    let (c, v) = k.go("POST", p, true, false, &body).await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::FORBIDDEN, Some("step_up"))
    );
    assert_eq!(
        k.go("POST", p, false, true, &body).await.0,
        StatusCode::FORBIDDEN
    );
    let member_post = call("POST", p, "member", true, true, &body);
    assert_eq!(send(&k.app, member_post).await.0, StatusCode::FORBIDDEN);
    // An agent token is a bearer header with no session: never a caller.
    let agent = Request::builder()
        .method("POST")
        .uri(p)
        .header("authorization", "Bearer lat_nocturne_agent")
        .header("content-type", "application/json")
        .body(Body::from(body.clone()))
        .unwrap();
    assert_eq!(send(&k.app, agent).await.0, StatusCode::UNAUTHORIZED);
    let odd = json!({ "step": "brand", "gen": 0, "outcome": "confirmed" }).to_string();
    assert_eq!(
        k.go("POST", p, true, true, &odd).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (c, v) = k.go("POST", p, true, true, &body).await;
    assert_eq!(
        (c, v["outcome"].as_str()),
        (StatusCode::OK, Some("released"))
    );
    let (c, v) = k.go("POST", p, true, true, &body).await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("sms.not_stuck"))
    );
    let (_, v) = k.go("GET", "/admin/a2p/stuck", false, false, "").await;
    assert_eq!(v["stuck"], json!([]));
    assert!(k
        .audit
        .lock()
        .unwrap()
        .iter()
        .any(|a| a == "sms.a2p_released"));
}
