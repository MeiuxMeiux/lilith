//! M8-05a admin routes over HTTP: unwired = 404; the CSRF header reaches the Gate.

use crate::common;

use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::admin::{admin_of, user, ALL};
use common::{block_on, Fx, MemSealer, NOW};
use lilith_sdk::Plugin;
use mail::admin::{self, Head};
use tower::ServiceExt;

fn post(path: &str, csrf: Option<&str>) -> Request<Body> {
    let mut b = Request::post(path).header("cookie", "__Host-session=x");
    if let Some(t) = csrf {
        b = b.header("x-csrf-token", t);
    }
    let body = r#"{"idem_key":"r1","to":"reader@nocturne.example","subject":"S","text":"T"}"#;
    b.body(Body::from(body)).unwrap()
}

#[test]
fn unwired_admin_is_404() {
    let r = mail::Mail::default().routes().unwrap();
    let res = block_on(r.oneshot(post("/admin/compose", Some("good")))).unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[test]
fn csrf_header_decides_through_the_router() {
    let fx = Arc::new(Mutex::new(Fx::new()));
    let seen: Arc<Mutex<Vec<Head>>> = Arc::default();
    let (f, sn) = (fx.clone(), seen.clone());
    let plugin = mail::Mail::default().with_admin(move |call| {
        sn.lock().unwrap().push(call.head.clone());
        let (fx, s) = (f.lock().unwrap(), MemSealer::new());
        admin::handle(&admin_of(&s), &fx.ctx(), &user(ALL, false), &call, NOW)
    });
    let r = plugin.routes().unwrap();
    let res = block_on(r.clone().oneshot(post("/admin/compose", None))).unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let res = block_on(r.oneshot(post("/admin/compose", Some("good")))).unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert!(format!("{:?}", seen.lock().unwrap()).contains("csrf: true"));
    assert!(
        !format!("{:?}", seen.lock().unwrap()).contains("good"),
        "Head Debug redacts"
    );
}
