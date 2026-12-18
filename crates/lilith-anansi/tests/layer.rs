//! The layer end to end (tower oneshot): silent rejects look exactly like a success,
//! spam is held, the size cap answers 413, and every answer is padded.

use crate::common;
use common::*;
use std::time::Instant;

const POLICY: &str = r#"
[routes."/contact"]
max_bytes = 2048
pad_ms = 60
score.blocked = ["nocturne-spam.test"]
"#;

#[tokio::test]
async fn ham_reaches_the_handler_with_its_verdict() {
    let r = rig(POLICY);
    let got = send(
        &app(&r),
        "203.0.113.5",
        None,
        encode(&fill(&r, &[("msg", "hello")])),
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.verdict.as_deref(), Some("ham"));
    assert_eq!(got.body, OK);
}

#[tokio::test]
async fn honeypot_gets_a_fake_success_shaped_like_the_real_one() {
    let r = rig(POLICY);
    let app = app(&r);
    let real = send(
        &app,
        "203.0.113.5",
        None,
        encode(&fill(&r, &[("msg", "hi")])),
    )
    .await;
    let mut f = fill(&r, &[("msg", "hi")]);
    f.retain(|(k, _)| k != "website");
    f.push(("website".into(), "https://nocturne.test".into()));
    let fake = send(&app, "203.0.113.6", None, encode(&f)).await;
    assert_eq!(fake.verdict, None, "the handler never ran");
    assert_eq!(
        (fake.status, &fake.ctype, &fake.body),
        (real.status, &real.ctype, &real.body)
    );
    assert!(
        r.held.open(10).unwrap().is_empty(),
        "trap hits are not stored"
    );
}

#[tokio::test]
async fn replayed_token_gets_a_fake_success() {
    let r = rig(POLICY);
    let app = app(&r);
    let body = encode(&fill(&r, &[("msg", "hi")]));
    let first = send(&app, "203.0.113.5", None, body.clone()).await;
    assert_eq!(first.verdict.as_deref(), Some("ham"));
    let again = send(&app, "203.0.113.5", None, body).await;
    assert_eq!(again.verdict, None, "the nonce is single-use");
    assert_eq!((again.status, again.body), (first.status, first.body));
}

#[tokio::test]
async fn forged_or_missing_or_early_token_is_a_silent_reject() {
    let r = rig(POLICY);
    let app = app(&r);
    let t = r.anansi.issue("/contact").unwrap();
    let early = vec![("_t".to_string(), t.time), ("_n".to_string(), t.nonce)];
    let got = send(&app, "203.0.113.5", None, encode(&early)).await;
    assert_eq!(
        (got.verdict, got.body.as_str()),
        (None, OK),
        "faster than a person"
    );
    let forged = send(&app, "203.0.113.5", None, "_t=1.00&_n=x.1.0.00".into()).await;
    assert_eq!((forged.verdict, forged.body.as_str()), (None, OK));
}

#[tokio::test]
async fn spam_is_held_never_dropped() {
    let r = rig(POLICY);
    let f = fill(&r, &[("msg", "visit nocturne-spam.test now")]);
    let got = send(&app(&r), "203.0.113.5", None, encode(&f)).await;
    assert_eq!((got.verdict, got.body.as_str()), (None, OK));
    let open = r.held.open(10).unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(
        (open[0].route.as_str(), open[0].verdict.as_str()),
        ("/contact", "spam")
    );
    assert!(String::from_utf8_lossy(&open[0].body).contains("nocturne-spam.test"));
}

#[tokio::test]
async fn oversize_body_is_413() {
    let r = rig(POLICY);
    let big = "x".repeat(4096);
    let got = send(
        &app(&r),
        "203.0.113.5",
        None,
        encode(&fill(&r, &[("msg", &big)])),
    )
    .await;
    assert_eq!(got.status, 413);
}

#[tokio::test]
async fn real_and_fake_answers_are_padded_alike() {
    let r = rig(POLICY);
    let app = app(&r);
    let started = Instant::now();
    send(
        &app,
        "203.0.113.5",
        None,
        encode(&fill(&r, &[("msg", "hi")])),
    )
    .await;
    assert!(started.elapsed().as_millis() >= 60, "real answer padded");
    let started = Instant::now();
    send(&app, "203.0.113.5", None, "website=1".into()).await;
    assert!(started.elapsed().as_millis() >= 60, "fake answer padded");
}
