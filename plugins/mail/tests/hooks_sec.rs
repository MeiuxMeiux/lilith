//! Hook secret (security pass 3): fail closed with no secret set (even for the stored
//! hash or an empty candidate); a caller without the secret charges no rate window and
//! has no body read (an oversized body is the uniform 404, never a 413); the real
//! provider still gets through after a flood of wrong secrets.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use common::{block_on, Fx, NOW};
use mail::hooks::{self, secret, Window, INBOUND_CAP};
use tower::ServiceExt;

const COMPLAINT: &str = include_str!("fixtures/hooks/complaint.json");

fn app(fx: &Arc<Fx>, max: u32) -> Router {
    let f = fx.clone();
    let run: hooks::Runner = Arc::new(move |c| hooks::handle(&f.ctx(), &f.sealer, &c, NOW));
    hooks::router(
        Some(run),
        Arc::new(Window::new(max, Duration::from_secs(60))),
    )
}

fn post(app: &Router, uri: &str, body: Vec<u8>) -> StatusCode {
    let req = Request::builder().method("POST").uri(uri);
    let req = req.body(Body::from(body)).unwrap();
    block_on(async { app.clone().oneshot(req).await.unwrap().status() })
}

#[test]
fn no_secret_set_refuses_every_candidate() {
    let fx = Arc::new(Fx::new());
    let a = app(&fx, 100);
    let empty_hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    for s in [
        "x",
        empty_hash,
        "%00",
        "0000000000000000000000000000000000000000",
    ] {
        let uri = format!("/hooks/{s}/events");
        assert_eq!(
            post(&a, &uri, COMPLAINT.into()),
            StatusCode::NOT_FOUND,
            "{s}"
        );
        assert!(!secret::verify(&fx.ctx(), s).unwrap());
    }
    assert!(!secret::verify(&fx.ctx(), "").unwrap());
}

#[test]
fn the_stored_hash_is_not_the_secret() {
    let fx = Arc::new(Fx::new());
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    let q = "SELECT value FROM mail_settings WHERE key = ?1";
    let stored: Vec<(String,)> = fx.ctx().all(q, &[&secret::HASH_KEY]).unwrap();
    assert_ne!(stored[0].0, s, "plaintext never stored");
    assert!(!secret::verify(&fx.ctx(), &stored[0].0).unwrap());
    assert!(!secret::verify(&fx.ctx(), &s.to_uppercase()).unwrap());
    assert!(!secret::verify(&fx.ctx(), &s[..63]).unwrap());
    assert!(secret::verify(&fx.ctx(), &s).unwrap());
}

#[test]
fn wrong_secrets_charge_no_window_and_read_no_body() {
    let fx = Arc::new(Fx::new());
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    let a = app(&fx, 2);
    let huge = vec![b'x'; INBOUND_CAP + 1];
    for i in 0..20 {
        let uri = format!("/hooks/wrong{i}/inbound");
        assert_eq!(post(&a, &uri, huge.clone()), StatusCode::NOT_FOUND, "{i}");
    }
    let good = format!("/hooks/{s}/events");
    assert_eq!(
        post(&a, &good, COMPLAINT.into()),
        StatusCode::OK,
        "provider not starved"
    );
    assert_eq!(post(&a, &good, COMPLAINT.into()), StatusCode::OK);
    assert_eq!(
        post(&a, &good, COMPLAINT.into()),
        StatusCode::TOO_MANY_REQUESTS,
        "the window still caps the real secret"
    );
}

#[test]
fn probe_is_not_reachable_from_a_path() {
    let fx = Arc::new(Fx::new());
    let s = secret::create(&fx.ctx(), NOW).unwrap().unwrap();
    for kind in ["probe", "Probe", "PROBE"] {
        let uri = format!("/hooks/{s}/{kind}");
        assert_eq!(post(&app(&fx, 10), &uri, Vec::new()), StatusCode::NOT_FOUND);
    }
}
