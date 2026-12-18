//! Body limits: a hard ceiling before routing (`upload_limit`), a default extractor
//! limit (`body_limit`) that one route may raise with `DefaultBodyLimit::max`.

use super::tests::{assert_secure, opts, send};
use super::*;
use axum::body::Bytes;
use axum::extract::DefaultBodyLimit;
use axum::http::{Method, StatusCode};
use axum::routing::post;

#[tokio::test]
async fn oversize_body_is_413() {
    let small = HttpOptions {
        body_limit: 16,
        upload_limit: 16,
        ..opts()
    };
    let res = send(app(&small), Method::POST, "/healthz", vec![b'x'; 17]).await;
    assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_secure(&res);
    let big = vec![b'x'; DEFAULT_BODY_LIMIT + 1];
    let res = send(app(&opts()), Method::POST, "/healthz", big).await;
    assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn a_route_may_raise_its_limit_up_to_the_ceiling_only() {
    let o = HttpOptions {
        body_limit: 16,
        upload_limit: 64,
        ..opts()
    };
    let echo = |b: Bytes| async move { b.len().to_string() };
    let routes = Router::new()
        .route("/up", post(echo).layer(DefaultBodyLimit::max(64)))
        .route("/plain", post(echo));
    let app = || with_layers(routes.clone(), &o);
    assert_eq!(
        send(app(), Method::POST, "/up", vec![b'x'; 40])
            .await
            .status(),
        StatusCode::OK
    );
    let plain = send(app(), Method::POST, "/plain", vec![b'x'; 40]).await;
    assert_eq!(
        plain.status(),
        StatusCode::PAYLOAD_TOO_LARGE,
        "default still applies"
    );
    let over = send(app(), Method::POST, "/up", vec![b'x'; 65]).await;
    assert_eq!(over.status(), StatusCode::PAYLOAD_TOO_LARGE, "ceiling");
    assert_secure(&over);
    assert_eq!(
        send(app(), Method::POST, "/plain", vec![b'x'; 16])
            .await
            .status(),
        StatusCode::OK
    );
}
