//! W5-09 A2P routes: staff only, plan = CSRF, approve/run = CSRF + step-up; rule
//! failures 422 with codes; run only against the fake; live under a $0 cap is 402;
//! not wired is 409 keeper_only; every plan created/approved/executed is audited.
use crate::common;
mod web_a2p_kit;
use crate::web_rig;

use axum::http::StatusCode;
use common::ACCOUNT;
use lilith_plugin_sms::FakeA2p;
use serde_json::json;
use web_a2p_kit::{kit, plan_body};
use web_rig::{call, send};

#[tokio::test]
async fn gates_and_rules() {
    let k = kit(Some(FakeA2p::new(ACCOUNT)));
    let body = plan_body("brand");
    let (c, _) = send(
        &k.app,
        call("POST", "/admin/a2p/plan", "member", true, false, &body),
    )
    .await;
    assert_eq!(c, StatusCode::FORBIDDEN);
    assert_eq!(
        k.go("POST", "/admin/a2p/plan", false, false, &body).await.0,
        StatusCode::FORBIDDEN
    );
    let mut bad: serde_json::Value = serde_json::from_str(&plan_body("campaign")).unwrap();
    bad["campaign"]["opt_out_reply"] = json!("bye");
    let (c, v) = k
        .go("POST", "/admin/a2p/plan", true, false, &bad.to_string())
        .await;
    assert_eq!(c, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        v["rules"],
        json!(["opt_out.length", "opt_out.brand", "opt_out.confirm"])
    );
    let (c, _) = k
        .go(
            "POST",
            "/admin/a2p/plan",
            true,
            false,
            r#"{"step":"brand","x":1}"#,
        )
        .await;
    assert_eq!(c, StatusCode::BAD_REQUEST);
    let h = k.plan("brand").await;
    let (c, v) = k.hashed("/admin/a2p/approve", &h, false).await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::FORBIDDEN, Some("step_up"))
    );
    let (c, v) = k.hashed("/admin/a2p/run", &h, true).await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("sms.not_approved"))
    );
    let (c, _) = k.hashed("/admin/a2p/approve", &"0".repeat(64), true).await;
    assert_eq!(c, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn full_run_on_the_fake_is_audited() {
    let k = kit(Some(FakeA2p::new(ACCOUNT)));
    let (b, c) = (k.plan("brand").await, k.plan("campaign").await);
    for h in [&b, &c] {
        assert_eq!(
            k.hashed("/admin/a2p/approve", h, true).await.0,
            StatusCode::OK
        );
    }
    let (s, v) = k.hashed("/admin/a2p/run", &c, true).await;
    assert_eq!(
        (s, v["reason"].as_str()),
        (StatusCode::CONFLICT, Some("brand first"))
    );
    let (s, v) = k.hashed("/admin/a2p/run", &b, true).await;
    assert_eq!(
        (s, v["resource"].as_str()),
        (StatusCode::OK, Some("***0001"))
    );
    assert_eq!(k.hashed("/admin/a2p/run", &c, true).await.0, StatusCode::OK);
    assert_eq!(k.fake.as_ref().unwrap().calls().len(), 2);
    let (s, v) = k.go("GET", "/admin/a2p", false, false, "").await;
    assert_eq!((s, v["provider"].as_str()), (StatusCode::OK, Some("fake")));
    assert_eq!(v["plans"][1]["state"], "executed");
    assert!(!v.to_string().contains(ACCOUNT), "never the account");
    let audit = k.audit.lock().unwrap().clone();
    let n = |a: &str| audit.iter().filter(|x| *x == a).count();
    assert_eq!(
        (
            n("sms.a2p_created"),
            n("sms.a2p_approved"),
            n("sms.a2p_executed")
        ),
        (2, 2, 2)
    );
}

#[tokio::test]
async fn live_zero_cap_and_unwired_refuse() {
    let k = kit(Some(FakeA2p::new(ACCOUNT).claiming_live()));
    let h = k.plan("brand").await;
    k.hashed("/admin/a2p/approve", &h, true).await;
    let (s, v) = k.hashed("/admin/a2p/run", &h, true).await;
    assert_eq!(
        (s, v["error"].as_str()),
        (StatusCode::PAYMENT_REQUIRED, Some("sms.budget"))
    );
    assert!(k.fake.as_ref().unwrap().calls().is_empty());
    let k = kit(None);
    let h = k.plan("brand").await;
    k.hashed("/admin/a2p/approve", &h, true).await;
    let (s, v) = k.hashed("/admin/a2p/run", &h, true).await;
    assert_eq!(
        (s, v["reason"].as_str()),
        (StatusCode::CONFLICT, Some("not_wired"))
    );
    let (_, v) = k.go("GET", "/admin/a2p", false, false, "").await;
    assert_eq!(v["provider"], "not_wired");
}
