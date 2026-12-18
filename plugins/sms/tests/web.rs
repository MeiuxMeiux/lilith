//! Webhook routes: signed only (unsigned, tampered, wrong path, unknown secret = 403),
//! rate limit and size cap first, STOP via the hook writes an opt-out and a later send
//! is refused, START reverses it, receipts verify but write nothing.

use crate::common;
use crate::web_rig;

use std::sync::atomic::Ordering;

use axum::body::Body;
use axum::extract::Request;
use axum::http::StatusCode;
use common::{msg, TO};
use lilith_plugin_sms::{Refusal, SmsError, State, MAX_HOOK, SIG_HEADER};
use web_rig::{hook, send, signed, web};

const IN: &str = "/hook/inbound";

fn count(w: &web_rig::Web, sql: &str) -> i64 {
    w.host
        .rig
        .store
        .read(|c| c.one::<(i64,)>(sql, []))
        .unwrap()
        .0
}

#[tokio::test]
async fn unsigned_tampered_and_misrouted_hooks_are_403_and_write_nothing() {
    let w = web();
    let p = [("from", TO), ("body", "STOP")];
    let good = signed(IN, &p);
    let (c, v) = send(&w.app, hook(IN, &p, None)).await;
    assert_eq!(
        (c, v["error"].as_str()),
        (StatusCode::FORBIDDEN, Some("sms.signature"))
    );
    let tampered = [("from", TO), ("body", "START")];
    let (c, _) = send(&w.app, hook(IN, &tampered, Some(good.clone()))).await;
    assert_eq!(c, StatusCode::FORBIDDEN);
    let (c, _) = send(&w.app, hook(IN, &p, Some("zz".into()))).await;
    assert_eq!(c, StatusCode::FORBIDDEN);
    // Signed for the inbound URL, replayed at the status URL.
    let (c, _) = send(&w.app, hook("/hook/status", &p, Some(good.clone()))).await;
    assert_eq!(c, StatusCode::FORBIDDEN);
    // A settings change naming another secret leaves the hook without a key: 403.
    *w.host.settings.lock().unwrap() = Some(r#"{"hook_secret":"sms/other"}"#.into());
    let (c, _) = send(&w.app, hook(IN, &p, Some(good))).await;
    assert_eq!(c, StatusCode::FORBIDDEN);
    assert_eq!(count(&w, "SELECT COUNT(*) FROM sms_optouts_sealed"), 0);
}

#[tokio::test]
async fn stop_via_hook_opts_out_and_a_later_send_is_refused() {
    let w = web();
    let s = w.host.rig.ready();
    let p = [("from", TO), ("body", " stop ")];
    let (c, v) = send(&w.app, hook(IN, &p, Some(signed(IN, &p)))).await;
    assert_eq!(c, StatusCode::OK, "{v}");
    assert_eq!(v["keyword"], "STOP");
    assert_eq!(count(&w, "SELECT COUNT(*) FROM sms_optouts_sealed"), 1);
    match s.send(&msg("after-stop")) {
        Err(SmsError::Refused(Refusal::OptedOut)) => {}
        other => panic!("expected opted_out, got {other:?}"),
    }
    assert_eq!(w.host.rig.fake.count(), 0);
    let p = [("from", TO), ("body", "START")];
    let (c, _) = send(&w.app, hook(IN, &p, Some(signed(IN, &p)))).await;
    assert_eq!(c, StatusCode::OK);
    assert!(s.send(&msg("after-start")).is_ok());
    assert_eq!(s.state().unwrap(), State::Ok);
}

#[tokio::test]
async fn plain_inbound_is_acknowledged_without_an_optout() {
    let w = web();
    let p = [("from", TO), ("body", "Nocturne question")];
    let (c, v) = send(&w.app, hook(IN, &p, Some(signed(IN, &p)))).await;
    assert_eq!(c, StatusCode::OK);
    assert!(v["keyword"].is_null());
    assert_eq!(count(&w, "SELECT COUNT(*) FROM sms_optouts_sealed"), 0);
}

#[tokio::test]
async fn status_receipts_verify_and_validate() {
    let w = web();
    let p = [("id", "fake-1"), ("status", "delivered")];
    let path = "/hook/status";
    let (c, _) = send(&w.app, hook(path, &p, Some(signed(path, &p)))).await;
    assert_eq!(c, StatusCode::OK);
    let bad = [("id", "fake-1"), ("status", "exploded")];
    let (c, _) = send(&w.app, hook(path, &bad, Some(signed(path, &bad)))).await;
    assert_eq!(c, StatusCode::UNPROCESSABLE_ENTITY);
    let (c, _) = send(&w.app, hook(path, &p, None)).await;
    assert_eq!(c, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn rate_limit_then_size_cap_come_before_the_signature() {
    let w = web();
    let p = [("from", TO), ("body", "STOP")];
    w.host.deny.store(true, Ordering::SeqCst);
    let res = send(&w.app, hook(IN, &p, Some(signed(IN, &p)))).await;
    assert_eq!(res.0, StatusCode::TOO_MANY_REQUESTS);
    w.host.deny.store(false, Ordering::SeqCst);
    let big = format!("from={TO}&body={}", "a".repeat(MAX_HOOK + 1));
    let req = Request::post(IN)
        .header(SIG_HEADER, "00")
        .body(Body::from(big))
        .unwrap();
    assert_eq!(send(&w.app, req).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(count(&w, "SELECT COUNT(*) FROM sms_optouts_sealed"), 0);
}
