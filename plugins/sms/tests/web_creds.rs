//! L1-06 `GET /admin/credentials`: `sms.manage` read live (member/support 403, signed-out
//! 401), no CSRF needed to read, and a host that wires no credentials answers `off`.

use crate::web_rig;

use axum::http::StatusCode;
use lilith_plugin_sms::CredStatus;
use web_rig::{call, send, web};

#[tokio::test]
async fn staff_read_and_an_unwired_host_is_off() {
    let w = web();
    for who in ["member", "support"] {
        let req = call("GET", "/admin/credentials", who, true, true, "");
        assert_eq!(send(&w.app, req).await.0, StatusCode::FORBIDDEN, "{who}");
    }
    let req = axum::extract::Request::get("/admin/credentials")
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(send(&w.app, req).await.0, StatusCode::UNAUTHORIZED);
    let req = call("GET", "/admin/credentials", "admin", false, false, "");
    let (c, v) = send(&w.app, req).await;
    assert_eq!(c, StatusCode::OK);
    assert_eq!(v, serde_json::to_value(CredStatus::default()).unwrap());
    assert_eq!(
        (v["mode"].as_str(), v["cap_micros"].as_u64()),
        (Some("off"), Some(0))
    );
    assert!(v["key"].is_null() && v["ready"] == false);
    assert!(w.audit.lock().unwrap().is_empty(), "a read writes nothing");
}
