//! Admin routes: `sms.manage` read live (member/support 403, signed-out 401), CSRF on
//! writes, step-up on send-test, state settable to off|untested only (ok = 422), numbers
//! masked to the last four in responses and audit rows.

use crate::common;
use crate::web_rig;

use axum::http::StatusCode;
use common::TO;
use lilith_plugin_sms::State;
use web_rig::{call, hook, send, signed, web};

#[tokio::test]
async fn member_support_and_signed_out_are_refused() {
    let w = web();
    for who in ["member", "support"] {
        let (c, _) = send(&w.app, call("GET", "/admin/state", who, true, true, "")).await;
        assert_eq!(c, StatusCode::FORBIDDEN, "{who}");
        let body = r#"{"state":"untested"}"#;
        let (c, _) = send(&w.app, call("POST", "/admin/state", who, true, true, body)).await;
        assert_eq!(c, StatusCode::FORBIDDEN, "{who}");
        let (c, _) = send(&w.app, call("GET", "/admin/optouts", who, true, true, "")).await;
        assert_eq!(c, StatusCode::FORBIDDEN, "{who}");
    }
    let req = axum::extract::Request::get("/admin/state")
        .body(axum::body::Body::empty())
        .unwrap();
    assert_eq!(send(&w.app, req).await.0, StatusCode::UNAUTHORIZED);
    assert!(w.audit.lock().unwrap().is_empty());
}

#[tokio::test]
async fn state_needs_csrf_and_only_off_or_untested_by_hand() {
    let w = web();
    let (c, v) = send(
        &w.app,
        call("GET", "/admin/state", "admin", false, false, ""),
    )
    .await;
    assert_eq!((c, v["state"].as_str()), (StatusCode::OK, Some("off")));
    assert_eq!(v["account_set"], true);
    assert_eq!(v["price_micros"], lilith_plugin_sms::segment_price());
    let body = r#"{"state":"untested","reason":"wiring"}"#;
    let (c, _) = send(
        &w.app,
        call("POST", "/admin/state", "admin", false, true, body),
    )
    .await;
    assert_eq!(c, StatusCode::FORBIDDEN, "no CSRF");
    for bad in ["ok", "degraded", "down", "capped", "not_set_up", "on"] {
        let b = format!(r#"{{"state":"{bad}"}}"#);
        let (c, _) = send(
            &w.app,
            call("POST", "/admin/state", "owner", true, false, &b),
        )
        .await;
        assert_eq!(c, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
    let (c, _) = send(
        &w.app,
        call("POST", "/admin/state", "admin", true, false, body),
    )
    .await;
    assert_eq!(c, StatusCode::OK);
    let sms = w.host.rig.sms(common::config());
    assert_eq!(sms.state().unwrap(), State::Untested);
    let rows = w.audit.lock().unwrap().clone();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].0.as_str(), rows[0].1.as_str()),
        ("admin", "sms.state")
    );
}

#[tokio::test]
async fn optouts_are_masked_and_paged() {
    let w = web();
    for body in ["STOP", "START", "STOP"] {
        let p = [("from", TO), ("body", body)];
        let path = "/hook/inbound";
        let (c, _) = send(&w.app, hook(path, &p, Some(signed(path, &p)))).await;
        assert_eq!(c, StatusCode::OK);
    }
    let req = call("GET", "/admin/optouts?page=0", "admin", false, false, "");
    let (c, v) = send(&w.app, req).await;
    assert_eq!(c, StatusCode::OK);
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "newest revision per number: {v}");
    assert_eq!(items[0]["number"], "***0001");
    assert_eq!(items[0]["action"], "out");
    assert_eq!(v["more"], false);
    assert!(!v.to_string().contains(TO));
    let (_, v) = send(
        &w.app,
        call("GET", "/admin/optouts?page=1", "admin", false, false, ""),
    )
    .await;
    assert!(v["items"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn send_test_needs_step_up_goes_through_the_outbox_and_audits_masked() {
    let w = web();
    let body = format!(r#"{{"to":"{TO}"}}"#);
    let req = call("POST", "/admin/send-test", "admin", true, false, &body);
    let (c, v) = send(&w.app, req).await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::FORBIDDEN, Some("step_up"))
    );
    let req = call("POST", "/admin/send-test", "admin", false, true, &body);
    assert_eq!(send(&w.app, req).await.0, StatusCode::FORBIDDEN, "no CSRF");
    // State off: refused by the outbox, nothing reaches the fake.
    let req = call("POST", "/admin/send-test", "admin", true, true, &body);
    let (c, v) = send(&w.app, req).await;
    assert_eq!(
        (c, v["reason"].as_str()),
        (StatusCode::CONFLICT, Some("state.off"))
    );
    // Health (library) sets ok, but the ledger's $0 cap still refuses.
    let sms = w.host.rig.sms(common::config());
    sms.set_state(State::Ok, "health", "fixture").unwrap();
    let req = call("POST", "/admin/send-test", "admin", true, true, &body);
    let (_, v) = send(&w.app, req).await;
    assert_eq!(v["reason"], "budget");
    assert_eq!(w.host.rig.fake.count(), 0);
    w.host.rig.fund();
    let req = call("POST", "/admin/send-test", "owner", true, true, &body);
    let (c, v) = send(&w.app, req).await;
    assert_eq!(c, StatusCode::OK, "{v}");
    assert_eq!(w.host.rig.fake.count(), 1);
    let rows = w.audit.lock().unwrap().clone();
    assert_eq!(rows.len(), 3);
    for r in &rows {
        assert_eq!((r.1.as_str(), r.2.as_str()), ("sms.send_test", "***0001"));
        assert!(!format!("{r:?}").contains(TO));
    }
    // Not E.164: 422 before the outbox.
    let bad = r#"{"to":"5550100"}"#;
    let req = call("POST", "/admin/send-test", "owner", true, true, bad);
    assert_eq!(send(&w.app, req).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}
