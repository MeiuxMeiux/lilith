//! W5-12b setup routes, runs: fake apply of all six steps then a no-op, a $0 cap
//! applies nothing (402), live or unwired provider = keeper_only. No body leaks.
use crate::common;
mod web_setup_kit;

use axum::http::StatusCode;
use common::ACCOUNT;
use lilith_plugin_sms::FakeSetup;
use web_setup_kit::kit;

#[tokio::test]
async fn fake_apply_runs_all_steps_then_is_a_no_op() {
    let mut k = kit(Some(FakeSetup::new(ACCOUNT)), true);
    assert_eq!(k.approve().await.0, StatusCode::OK);
    let (_, v) = k.go("GET", "/admin/setup", "admin", false, "").await;
    assert!(v["steps"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["state"] == "approved"));
    assert!(
        v["steps"][1]["once_micros"].as_u64().unwrap() > 0,
        "brand is priced"
    );
    let (c, v) = k.apply().await;
    assert_eq!(c, StatusCode::OK, "{v}");
    assert_eq!(v["ran"].as_array().unwrap().len(), 6);
    let calls = k.fake.as_ref().unwrap().calls().len();
    let (c, v) = k.apply().await;
    assert_eq!((c, v["ran"].as_array().unwrap().len()), (StatusCode::OK, 0));
    assert_eq!(
        k.fake.as_ref().unwrap().calls().len(),
        calls,
        "2nd apply calls nothing"
    );
    assert_eq!(k.rows(), 6);
    let (_, v) = k.go("GET", "/admin/setup", "admin", false, "").await;
    assert!(v["steps"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["state"] == "applied"));
    let audit = k.audit.lock().unwrap().clone();
    assert_eq!(
        audit
            .iter()
            .filter(|a| a.starts_with("sms.setup_step"))
            .count(),
        6
    );
    assert!(audit[0].starts_with("sms.setup_approve"));
    k.no_leaks();
}

#[tokio::test]
async fn zero_cap_refuses_before_any_step() {
    let mut k = kit(Some(FakeSetup::new(ACCOUNT)), false);
    assert_eq!(k.approve().await.0, StatusCode::OK);
    let (c, v) = k.apply().await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::PAYMENT_REQUIRED, Some("sms.budget"))
    );
    assert_eq!(k.rows(), 0);
    assert!(k.fake.as_ref().unwrap().calls().is_empty());
    k.no_leaks();
}

#[tokio::test]
async fn live_or_unwired_provider_is_keeper_only() {
    for (fake, why) in [
        (Some(FakeSetup::new(ACCOUNT).as_live()), "live"),
        (None, "not_wired"),
    ] {
        let mut k = kit(fake, true);
        assert_eq!(k.approve().await.0, StatusCode::OK);
        let (c, v) = k.apply().await;
        assert_eq!(
            (c, v["error"].as_str(), v["reason"].as_str()),
            (StatusCode::CONFLICT, Some("keeper_only"), Some(why))
        );
        assert_eq!(k.rows(), 0);
        assert!(k.fake.iter().all(|f| f.calls().is_empty()));
        k.no_leaks();
    }
}
