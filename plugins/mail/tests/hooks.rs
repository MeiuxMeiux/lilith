//! M8-02 routes: secret path (shown once, stored hashed), uniform 404s, body cap, rate
//! limit. Driven through the plugin router with tower, store side wired like the host.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use axum::Router;
use common::{block_on, Fx, NOW};
use lilith_sdk::Plugin;
use mail::hooks::{self, secret, Window, BODY_CAP};
use tower::ServiceExt;

const COMPLAINT: &str = include_str!("fixtures/hooks/complaint.json");

fn wired(fx: &Arc<Fx>) -> Router {
    let fx = fx.clone();
    let mail =
        mail::Mail::default().with_hooks(move |c| hooks::handle(&fx.ctx(), &fx.sealer, &c, NOW));
    mail.routes().unwrap()
}

/// (status, headers as text, body) for one request.
fn call(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, String, Vec<u8>) {
    let req = Request::builder().method(method).uri(uri);
    let req = req.body(Body::from(body.to_string())).unwrap();
    block_on(async {
        let r = app.clone().oneshot(req).await.unwrap();
        let (status, head) = (r.status(), format!("{:?}", r.headers()));
        (
            status,
            head,
            to_bytes(r.into_body(), usize::MAX).await.unwrap().to_vec(),
        )
    })
}

#[test]
fn secret_is_shown_once_and_only_its_hash_is_stored() {
    let fx = Fx::new();
    let s = secret::create(&fx.ctx(), NOW)
        .unwrap()
        .expect("first call shows it");
    assert_eq!(s.len(), 64);
    assert_eq!(
        secret::create(&fx.ctx(), NOW).unwrap(),
        None,
        "never shown twice"
    );
    let rows: Vec<(String, String)> = fx
        .store
        .read(|c| c.all("SELECT key, value FROM mail_settings", []))
        .unwrap();
    assert!(!format!("{rows:?}").contains(&s), "plaintext secret stored");
    assert!(secret::verify(&fx.ctx(), &s).unwrap());
    assert!(!secret::verify(&fx.ctx(), &s[..63]).unwrap());
}

#[test]
fn wrong_or_missing_secret_is_the_same_404_as_an_unknown_path() {
    let fx = Arc::new(Fx::new());
    let app = wired(&fx);
    // No secret generated yet: nothing matches.
    assert_eq!(
        call(&app, "POST", "/hooks/x/events", COMPLAINT).0,
        StatusCode::NOT_FOUND
    );
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    let unknown = call(&app, "POST", "/nope/at/all", COMPLAINT);
    assert_eq!(unknown.0, StatusCode::NOT_FOUND);
    let wrong = format!("/hooks/{}/events", "0".repeat(64));
    let get = format!("/hooks/{s}/events");
    let kind = format!("/hooks/{s}/unknown");
    for uri in [&wrong, "/hooks//events", "/hooks/events", &kind] {
        assert_eq!(call(&app, "POST", uri, COMPLAINT), unknown, "{uri}");
    }
    assert_eq!(call(&app, "GET", &get, ""), unknown, "non-POST");
    assert_eq!(
        fx.store
            .read(|c| c.all::<(i64,)>("SELECT COUNT(*) FROM mail_suppressions", []))
            .unwrap()[0]
            .0,
        0
    );
    // The right secret is accepted and applied.
    assert_eq!(call(&app, "POST", &get, COMPLAINT).0, StatusCode::OK);
    let bad = call(&app, "POST", &get, "{not json");
    assert_eq!(bad.0, StatusCode::BAD_REQUEST);
}

#[test]
fn unwired_hooks_are_inert() {
    let fx = Fx::new();
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    let app = mail::Mail::default().routes().unwrap();
    let uri = format!("/hooks/{s}/events");
    assert_eq!(call(&app, "POST", &uri, COMPLAINT).0, StatusCode::NOT_FOUND);
}

#[test]
fn oversized_body_is_refused_before_parsing() {
    let fx = Arc::new(Fx::new());
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    // Events keep BODY_CAP; inbound's 16 MB cap is in boxes_cap.rs.
    let big = "x".repeat(BODY_CAP + 1);
    let r = call(&wired(&fx), "POST", &format!("/hooks/{s}/events"), &big);
    assert_eq!(r.0, StatusCode::PAYLOAD_TOO_LARGE);
}

#[test]
fn hook_routes_are_rate_limited() {
    let fx = Arc::new(Fx::new());
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    let f = fx.clone();
    let run: hooks::Runner = Arc::new(move |c| hooks::handle(&f.ctx(), &f.sealer, &c, NOW));
    let app = hooks::router(Some(run), Arc::new(Window::new(2, Duration::from_secs(60))));
    let uri = format!("/hooks/{s}/events");
    assert_eq!(call(&app, "POST", &uri, COMPLAINT).0, StatusCode::OK);
    assert_eq!(call(&app, "POST", &uri, COMPLAINT).0, StatusCode::OK);
    assert_eq!(
        call(&app, "POST", &uri, COMPLAINT).0,
        StatusCode::TOO_MANY_REQUESTS
    );
}
