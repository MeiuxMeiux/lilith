//! Routes: share mint/revoke/resolve behind perm + csrf, always no-store.

use crate::common;

use std::sync::atomic::Ordering;

use axum::body::Body;
use axum::http::Request;
use common::{app, as_, call, get, hv};

#[tokio::test]
async fn shares_need_perm_and_csrf_and_are_never_cached() {
    let (app, _, clock) = app();
    let body = r#"{"target":"/notes/first","ttl_secs":60}"#;
    assert_eq!(
        call(
            &app,
            Request::post("/shares").body(Body::from(body)).unwrap()
        )
        .await
        .0,
        401
    );
    assert_eq!(
        call(&app, as_("POST", "/shares", "member", true, body))
            .await
            .0,
        403
    );
    assert_eq!(
        call(&app, as_("POST", "/shares", "editor", false, body))
            .await
            .0,
        403
    );
    let bad = call(
        &app,
        as_(
            "POST",
            "/shares",
            "editor",
            true,
            r#"{"target":"https://x"}"#,
        ),
    )
    .await;
    assert_eq!((bad.0, hv(&bad.1, "cache-control")), (400, "no-store"));
    let (code, h, b, _) = call(&app, as_("POST", "/shares", "editor", true, body)).await;
    assert_eq!((code, hv(&h, "cache-control")), (201, "no-store"));
    let v: serde_json::Value = serde_json::from_slice(&b).unwrap();
    let (tok, id) = (v["token"].as_str().unwrap(), v["id"].as_str().unwrap());
    assert_eq!(v["url"], format!("https://nocturne.example/p/echo/s/{tok}"));
    let (code, h, _, _) = call(&app, get(&format!("/s/{tok}"))).await;
    assert_eq!(
        (code, hv(&h, "location"), hv(&h, "cache-control")),
        (303, "/notes/first", "no-store")
    );
    clock.fetch_add(60_000, Ordering::SeqCst);
    let (code, h, _, _) = call(&app, get(&format!("/s/{tok}"))).await;
    assert_eq!((code, hv(&h, "cache-control")), (404, "no-store"));
    clock.fetch_sub(60_000, Ordering::SeqCst);
    assert_eq!(
        call(
            &app,
            as_("DELETE", &format!("/shares/{id}"), "member", true, "")
        )
        .await
        .0,
        403
    );
    let (code, h, _, _) = call(
        &app,
        as_("DELETE", &format!("/shares/{id}"), "editor", true, ""),
    )
    .await;
    assert_eq!((code, hv(&h, "cache-control")), (204, "no-store"));
    assert_eq!(call(&app, get(&format!("/s/{tok}"))).await.0, 404);
    assert_eq!(
        call(&app, as_("DELETE", "/shares/nope", "editor", true, ""))
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn revoke_is_the_creators_or_a_managers() {
    let (app, _, _) = app();
    let body = r#"{"target":"/notes/first"}"#;
    let mint = |who: &'static str| {
        let app = app.clone();
        async move {
            let (_, _, b, _) = call(&app, as_("POST", "/shares", who, true, body)).await;
            let v: serde_json::Value = serde_json::from_slice(&b).unwrap();
            v["id"].as_str().unwrap().to_string()
        }
    };
    let del = |who: &'static str, id: String| {
        let app = app.clone();
        async move {
            let uri = format!("/shares/{id}");
            call(&app, as_("DELETE", &uri, who, true, "")).await.0
        }
    };
    let id = mint("editor").await;
    assert_eq!(del("writer", id.clone()).await, 404, "not theirs");
    assert_eq!(del("editor", id).await, 204, "creator");
    let id = mint("writer").await;
    assert_eq!(del("admin", id).await, 204, "echo.share.manage");
}
