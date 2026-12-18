//! DS-20 contact route: a real submission is kept as an inquiry and handed to the host's
//! mailbox port (visitor as sender, block's mailbox), spam is kept but never delivered and
//! still looks accepted, bad fields are refused, the no-JS post answers 303 to the page,
//! the throttle answers 429, and no host port means the inquiry still stands.

mod contact_kit;
use crate::web_rig;

use axum::body::Body;
use axum::extract::Request;
use contact_kit::{good, json_post, rig, KEPT};
use lilith_anansi::Verdict;
use serde_json::json;
use tower::ServiceExt;
use web_rig::send;

#[tokio::test]
async fn real_submission_is_kept_and_threaded() {
    let (w, app, got) = rig();
    let (code, v) = send(&app, json_post(good())).await;
    assert_eq!((code, v), (202, json!({"ok": true})));
    assert_eq!(w.count(KEPT), 1);
    let got = got.lock().unwrap();
    let c = &got[0];
    assert_eq!(c.email, "ada@nocturne.test", "the sender a reply goes to");
    assert_eq!(c.mailbox.as_deref(), Some("booking"));
    assert_eq!(c.subject, "Hi  Bcc: x@y.z", "no header break survives");
    assert!(c.subject_line().starts_with("Contact form: Hi"));
    assert!(c.text().contains("Email: ada@nocturne.test") && c.text().ends_with("the 9th?"));
    assert!(!c.flagged && !c.inquiry.is_empty());
}

#[tokio::test]
async fn spam_is_kept_never_delivered_and_looks_accepted() {
    let (w, app, got) = rig();
    for v in [Verdict::Spam, Verdict::Tarpit] {
        *w.fake.verdict.lock().unwrap() = v;
        let (code, _) = send(&app, json_post(good())).await;
        assert_eq!(code, 202);
        let bad = json!({"email": "nope", "message": ""});
        assert_eq!(
            send(&app, json_post(bad)).await.0,
            202,
            "a bot learns nothing"
        );
    }
    assert_eq!(w.count(KEPT), 2, "spam rows kept");
    assert!(got.lock().unwrap().is_empty(), "nothing reaches a mailbox");
    *w.fake.verdict.lock().unwrap() = Verdict::Suspect;
    send(&app, json_post(good())).await;
    assert!(
        got.lock().unwrap()[0].flagged,
        "suspect is delivered, flagged"
    );
}

#[tokio::test]
async fn bad_fields_are_refused() {
    let (w, app, got) = rig();
    for (k, v) in [
        ("email", "a b@c.d"),
        ("email", "x@nodot"),
        ("message", "  "),
        ("box", "../x"),
    ] {
        let mut b = good();
        b[k] = json!(v);
        let (code, e) = send(&app, json_post(b)).await;
        assert_eq!(
            (code, e["error"].as_str()),
            (422, Some("intake.invalid")),
            "{k}={v}"
        );
    }
    let mut long = good();
    long["message"] = json!("x".repeat(3001));
    assert_eq!(send(&app, json_post(long)).await.0, 422);
    assert_eq!(w.count(KEPT), 0);
    assert!(got.lock().unwrap().is_empty());
}

#[tokio::test]
async fn no_js_post_answers_303_to_the_page() {
    let (_w, app, got) = rig();
    let form = |body: &'static str| {
        let b = Request::builder()
            .method("POST")
            .uri("/contact")
            .header("host", "nocturne.test");
        let b = b.header("referer", "https://nocturne.test/contact?x=1#top");
        let b = b.header("content-type", "application/x-www-form-urlencoded");
        b.body(Body::from(body)).unwrap()
    };
    let loc = |r: axum::response::Response| {
        assert_eq!(r.status(), 303);
        r.headers()["location"].to_str().unwrap().to_string()
    };
    let ok = app
        .clone()
        .oneshot(form("email=a%40b.test&message=Hello+there"))
        .await
        .unwrap();
    assert_eq!(loc(ok), "/contact#contact-sent");
    let bad = app
        .clone()
        .oneshot(form("email=nope&message=Hi"))
        .await
        .unwrap();
    assert_eq!(loc(bad), "/contact?contact_error=422#contact");
    assert_eq!(got.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn throttled_and_unwired_host() {
    let (w, app, _got) = rig();
    *w.fake.budget.lock().unwrap() = 0;
    assert_eq!(send(&app, json_post(good())).await.0, 429);
    // The rig's own host has no mailbox port: still accepted, still kept.
    *w.fake.budget.lock().unwrap() = 10;
    let (code, _) = w.call("POST", "/contact", None, false, Some(good())).await;
    assert_eq!(code, 202);
    assert_eq!(w.count(KEPT), 1);
}
