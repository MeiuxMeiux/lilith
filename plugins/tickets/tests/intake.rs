//! SEC-T2: the in-flight intake budget (503 `busy`) and text caps checked by name
//! before UTF-8 and the bot judge. Every refusal stores nothing.
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod media;
mod web_kit;

use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use image::ImageFormat;
use lilith_plugin_tickets::web::{Gate, Intake, BODY_LIMIT};
use lilith_sdk::Plugin;
use tower::ServiceExt;
use web_kit::*;

/// A post with no Content-Length: it claims a full body of the budget.
fn max_post(parts: &[(String, Vec<u8>)]) -> Request<Body> {
    let body = serde_json::to_vec(parts).unwrap();
    let b = Request::post("/new").header("content-type", "test/parts");
    b.body(Body::from(body)).unwrap()
}

#[tokio::test]
async fn one_body_past_the_budget_is_503_busy_and_the_rest_pass() {
    const N: usize = 2;
    let gate = Gate::new(1, Duration::from_secs(30));
    let intake = Intake::new(N * BODY_LIMIT);
    let k = kit_gate("intake-busy", Fake::bot_ok(), gate.clone());
    let web = k.web.clone().with_intake(intake.clone());
    let app = web.routes().unwrap();
    // Hold the decode gate so the N posts keep their bodies in flight.
    let held = gate.enter().await.unwrap();
    let shot = media::bytes(&media::gradient(32, 24), ImageFormat::Png);
    let posts: Vec<_> = (0..N)
        .map(|_| {
            let (app, req) = (app.clone(), max_post(&with(form("bug"), "shot", &shot)));
            tokio::spawn(async move { app.oneshot(req).await.unwrap().status().as_u16() })
        })
        .collect();
    for _ in 0..500 {
        if intake.free() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(intake.free(), 0, "N full bodies hold the whole budget");
    let res = app.clone().oneshot(max_post(&form("bug"))).await.unwrap();
    assert_eq!(res.status().as_u16(), 503);
    assert!(res.headers().get("retry-after").is_some());
    drop(held);
    for p in posts {
        assert_eq!(p.await.unwrap(), 201);
    }
    assert_eq!(intake.free(), N * BODY_LIMIT, "every permit came back");
    assert_eq!(
        web.book().list(true).unwrap().len(),
        N,
        "the busy post stored nothing"
    );
}

#[tokio::test]
async fn a_declared_length_over_the_ceiling_is_413_before_reading() {
    let k = kit("intake-413", Fake::bot_ok());
    let req = Request::post("/new")
        .header("content-type", "test/parts")
        .header("content-length", BODY_LIMIT + 1)
        .body(Body::empty())
        .unwrap();
    let (code, _, b) = k.send(req).await;
    assert_eq!((code, b["error"].as_str()), (413, Some("too_large")));
}

#[tokio::test]
async fn oversize_text_is_refused_by_size_before_utf8_and_the_bot_judge() {
    // The bot verdict is "fail": a cap that ran after the judge would answer 403 bot.
    let k = kit("intake-text", Fake::default());
    let cases = [
        ("title", 481, "title"),
        ("body", 32_001, "body"),
        ("_t", 4097, "form"),
    ];
    for (name, len, field) in cases {
        // Not UTF-8 at all: a size check after decoding would answer bad_text.
        let (code, b) = k
            .post(&with(form("bug"), name, &vec![0xff; len]), false)
            .await;
        let got = (code, b["error"].as_str(), b["field"].as_str());
        assert_eq!(got, (422, Some("too_long"), Some(field)), "{name}");
    }
    let (code, b) = k.post(&with(form("bug"), "kind", &[b'x'; 17]), false).await;
    assert_eq!((code, b["field"].as_str()), (422, Some("kind")));
    assert!(k.web.book().list(true).unwrap().is_empty());
    // At the cap the text goes on to UTF-8 (and then the judge).
    let (code, b) = k
        .post(&with(form("bug"), "title", &[0xff; 480]), false)
        .await;
    assert_eq!((code, b["error"].as_str()), (422, Some("bad_text")));
}
