//! HTTP transport on the kernel shell: Bearer agent token only, body cap, rate limit,
//! no CORS, and the same answers as stdio. In-process (tower oneshot), no sleeps.

mod common;

use std::io::Cursor;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::host::host_rig;
use common::http::{app, bearer, post, LIST};
use lilith_kernel::mcp::http;
use lilith_mcp::{rpc, stdio, Scope};
use serde_json::{json, Value};
use tower::ServiceExt;

#[tokio::test]
async fn token_is_required_and_cookies_are_ignored() {
    let h = host_rig();
    let app = app(&h, 50);
    let minted = h.rig.mint(&[Scope::ContentEdit]);
    let good = bearer(&minted.token);
    // flip the last hex digit (never the same digit, or "forged" == the real token)
    let (head, last) = minted.token.split_at(minted.token.len() - 1);
    let forged = bearer(&format!("{head}{}", if last == "0" { "1" } else { "0" }));
    let cases: Vec<Vec<(header::HeaderName, &str)>> = vec![
        vec![],
        vec![(header::COOKIE, "__Host-session=nocturne-session-value")],
        vec![(header::AUTHORIZATION, "Bearer not-a-token")],
        vec![(header::AUTHORIZATION, forged.as_str())],
        vec![(header::AUTHORIZATION, "Basic bm9jdHVybmU6eA==")],
    ];
    for hs in &cases {
        let (st, _) = post(&app, hs, LIST.into()).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{hs:?}");
    }
    let (st, _) = post(&app, &[(header::AUTHORIZATION, good.as_str())], LIST.into()).await;
    assert_eq!(st, StatusCode::OK);
    h.rig.revoke(minted.id);
    let (st, _) = post(&app, &[(header::AUTHORIZATION, good.as_str())], LIST.into()).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn oversize_is_413_and_browsers_get_no_cors() {
    let h = host_rig();
    let app = app(&h, 50);
    let good = bearer(&h.rig.mint(&[Scope::ContentEdit]).token);
    let auth = (header::AUTHORIZATION, good.as_str());
    let (st, _) = post(
        &app,
        std::slice::from_ref(&auth),
        vec![b' '; rpc::MAX_LINE + 1],
    )
    .await;
    assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);
    let origin = (header::ORIGIN, "https://nocturne.example");
    let (st, _) = post(&app, &[auth.clone(), origin], LIST.into()).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let pre = Request::builder()
        .method("OPTIONS")
        .uri(http::PATH)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(pre).await.unwrap();
    assert_ne!(res.status(), StatusCode::OK);
    assert!(res
        .headers()
        .keys()
        .all(|k| !k.as_str().starts_with("access-control-")));
}

#[tokio::test]
async fn over_the_rate_limit_is_429() {
    let h = host_rig();
    let app = app(&h, 2);
    let good = bearer(&h.rig.mint(&[Scope::ContentEdit]).token);
    let auth = [(header::AUTHORIZATION, good.as_str())];
    for _ in 0..2 {
        assert_eq!(post(&app, &auth, LIST.into()).await.0, StatusCode::OK);
    }
    assert_eq!(
        post(&app, &auth, LIST.into()).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn same_inventory_as_stdio() {
    let h = host_rig();
    let app = app(&h, 50);
    let tok = h.rig.mint(&[Scope::ContentView, Scope::ContentEdit]).token;
    let (st, body) = post(
        &app,
        &[(header::AUTHORIZATION, bearer(&tok).as_str())],
        LIST.into(),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let via_http: Value = serde_json::from_slice(&body).unwrap();
    let mut out = Vec::new();
    stdio::serve(
        &h.server(&tok),
        &mut Cursor::new(format!("{LIST}\n")),
        &mut out,
    )
    .unwrap();
    let via_stdio: Value = serde_json::from_slice(out.trim_ascii_end()).unwrap();
    assert_eq!(via_http, via_stdio);
    let names = common::names(&via_http);
    assert!(names.contains(&"notes.add".to_string()), "{names:?}");
    // A notification gets 202 and no body.
    let note = json!({"jsonrpc": "2.0", "method": "ping"}).to_string();
    let (st, body) = post(
        &app,
        &[(header::AUTHORIZATION, bearer(&tok).as_str())],
        note.into(),
    )
    .await;
    assert_eq!((st, body.len()), (StatusCode::ACCEPTED, 0));
}
