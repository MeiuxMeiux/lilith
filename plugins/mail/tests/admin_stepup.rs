//! M8-05c over-cap send over HTTP: 401 + `WWW-Authenticate: StepUp max_age=300` (the
//! lilith-auth `Refusal::StepUp` shape the shell client retries on), outbox unchanged.

use crate::common;

use std::sync::{Arc, Mutex};

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use common::admin::{admin_of, draft, outbox_count, seed, user, ALL};
use common::{block_on, Fx, MemSealer, NOW};
use lilith_sdk::Plugin;
use mail::admin::{self, Budget};
use tower::ServiceExt;

#[test]
fn over_cap_send_is_401_with_step_up_header_and_nothing_queued() {
    let s = MemSealer::new();
    let fx = Fx::new();
    seed(&fx, &s);
    let id = draft(&fx, &s);
    let fx = Arc::new(Mutex::new(fx));
    let f = fx.clone();
    let plugin = mail::Mail::default().with_admin(move |call| {
        let fx = f.lock().unwrap();
        let mut g = user(ALL, false);
        g.budget = Budget {
            cap: 1_000,
            spent: 0,
        };
        admin::handle(&admin_of(&s), &fx.ctx(), &g, &call, NOW)
    });
    let req = Request::post(format!("/admin/broadcasts/{id}/send"))
        .header("cookie", "__Host-session=x")
        .header("x-csrf-token", "good")
        .body(Body::from("{}"))
        .unwrap();
    let res = block_on(plugin.routes().unwrap().oneshot(req)).unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let hint = res.headers().get(header::WWW_AUTHENTICATE).unwrap();
    assert_eq!(hint, "StepUp max_age=300");
    let body = block_on(to_bytes(res.into_body(), 1 << 20)).unwrap();
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["error"], "step_up_required");
    assert_eq!(outbox_count(&fx.lock().unwrap()), 0);
}

#[test]
fn other_refusals_carry_no_step_up_header() {
    let plugin = mail::Mail::default().with_admin(|_| admin::Reply::sign_in());
    let req = Request::get("/admin/templates")
        .body(Body::empty())
        .unwrap();
    let res = block_on(plugin.routes().unwrap().oneshot(req)).unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert!(res.headers().get(header::WWW_AUTHENTICATE).is_none());
}
