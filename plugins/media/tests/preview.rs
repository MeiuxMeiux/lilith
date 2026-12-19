//! Staff previews (card A2-05): any live item, published or not, for media.upload
//! holders only; `private, no-store` + sandbox CSP; the public route still 404s a draft.
use crate::common;
#[path = "../../../crates/lilith-media/tests/common/mod.rs"]
mod img;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use image::ImageFormat;
use lilith_plugin_media::{routes, Consent, Meta};
use tower::ServiceExt;

async fn call(
    app: &axum::Router,
    path: &str,
    who: Option<&str>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut r = Request::get(path);
    if let Some(w) = who {
        r = r.header("x-who", w);
    }
    let res = app
        .clone()
        .oneshot(r.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (p, b) = res.into_parts();
    (
        p.status,
        p.headers,
        to_bytes(b, 1 << 24).await.unwrap().to_vec(),
    )
}

#[tokio::test(flavor = "current_thread")]
async fn staff_see_drafts_public_still_404() {
    let (lib, _d) = common::library("preview_route");
    let png = img::bytes(&img::gradient(800, 400), ImageFormat::Png);
    let id = lib
        .upload(&png, &Meta::new(Consent::Ours), "admin-nyx")
        .unwrap();
    let app = routes::router(lib.clone(), common::staff());
    let p = |v: &str| format!("/items/{id}/preview/{v}");

    assert_eq!(
        call(&app, &p("small"), None).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&app, &p("small"), Some("member-sol")).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, &p("9999.webp"), Some("editor-luna")).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&app, &p("tiny"), Some("editor-luna")).await.0,
        StatusCode::NOT_FOUND
    );
    let unknown = "/items/01ARZ3NDEKTSV4RRFFQ69G5FAV/preview/small";
    assert_eq!(
        call(&app, unknown, Some("editor-luna")).await.0,
        StatusCode::NOT_FOUND
    );

    let (st, head, body) = call(&app, &p("768.jpg"), Some("editor-luna")).await;
    assert_eq!(st, StatusCode::OK, "an unpublished item shows to staff");
    assert_eq!(head["content-type"], "image/jpeg");
    assert_eq!(head["cache-control"], "private, no-store");
    assert_eq!(head["x-content-type-options"], "nosniff");
    assert_eq!(head["content-security-policy"], routes::CSP);
    assert!(body.starts_with(&[0xFF, 0xD8, 0xFF]));

    let small = call(&app, &p("small"), Some("admin-nyx")).await;
    let large = call(&app, &p("large"), Some("admin-nyx")).await;
    assert_eq!((small.0, large.0), (StatusCode::OK, StatusCode::OK));
    assert!(
        small.2.len() < large.2.len(),
        "tile is the smallest cut, crop a larger one"
    );

    assert_eq!(
        call(&app, &format!("/{id}/768.jpg"), None).await.0,
        StatusCode::NOT_FOUND,
        "public: no use yet"
    );
    lib.set_uses(
        "content:page:nocturne-home",
        std::slice::from_ref(&id),
        false,
    )
    .unwrap();
    assert_eq!(
        call(&app, &format!("/{id}/768.jpg"), None).await.0,
        StatusCode::NOT_FOUND,
        "public: draft use"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn no_sized_cuts_fall_back_to_the_original() {
    let (lib, _d) = common::library("preview_small");
    let png = img::bytes(&img::gradient(200, 100), ImageFormat::Png);
    let id = lib
        .upload(&png, &Meta::new(Consent::Ours), "admin-nyx")
        .unwrap();
    let app = routes::router(lib, common::staff());
    for v in ["small", "large", "orig.png"] {
        let (st, head, _) = call(
            &app,
            &format!("/items/{id}/preview/{v}"),
            Some("editor-luna"),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(head["content-type"], "image/png", "{v}");
    }
}
