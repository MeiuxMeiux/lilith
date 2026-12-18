//! W5-12b setup routes, gates: staff only (401/403), CSRF + step-up on approve/apply,
//! stale plan hash 409, apply without approval 409. No body leaks (kit check).
use crate::common;
use crate::web_rig;
mod web_setup_kit;

use axum::extract::Request;
use axum::http::StatusCode;
use common::ACCOUNT;
use lilith_plugin_sms::FakeSetup;
use web_rig::{call, send};
use web_setup_kit::kit;

#[tokio::test]
async fn staff_only_and_step_up_on_writes() {
    let mut k = kit(Some(FakeSetup::new(ACCOUNT)), true);
    for (m, p) in [
        ("GET", "/admin/setup"),
        ("POST", "/admin/setup/approve"),
        ("POST", "/admin/setup/apply"),
    ] {
        assert_eq!(
            k.go(m, p, "member", true, "{}").await.0,
            StatusCode::FORBIDDEN,
            "{p}"
        );
    }
    let req = Request::get("/admin/setup")
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(send(&k.app, req).await.0, StatusCode::UNAUTHORIZED);
    let b = format!(r#"{{"plan_hash":"{}"}}"#, k.hash().await);
    for (p, body) in [
        ("/admin/setup/approve", b.as_str()),
        ("/admin/setup/apply", ""),
    ] {
        let (c, v) = k.go("POST", p, "owner", false, body).await;
        assert_eq!(
            (c, v["error"].as_str()),
            (StatusCode::FORBIDDEN, Some("step_up")),
            "{p}"
        );
    }
    let (c, _) = send(
        &k.app,
        call("POST", "/admin/setup/approve", "owner", false, true, &b),
    )
    .await;
    assert_eq!(c, StatusCode::FORBIDDEN, "no csrf");
    assert!(k.audit.lock().unwrap().is_empty());
    k.no_leaks();
}

#[tokio::test]
async fn stale_hash_is_409_and_apply_needs_approval() {
    let mut k = kit(Some(FakeSetup::new(ACCOUNT)), true);
    let stale = format!(r#"{{"plan_hash":"{}"}}"#, "0".repeat(64));
    let (c, v) = k
        .go("POST", "/admin/setup/approve", "owner", true, &stale)
        .await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("sms.stale_plan"))
    );
    let (c, v) = k.apply().await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("sms.not_approved"))
    );
    assert_eq!(k.rows(), 0);
    k.no_leaks();
}
