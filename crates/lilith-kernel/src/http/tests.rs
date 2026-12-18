//! In-process tests (tower oneshot): no ports, no network.

use super::*;
use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
    response::Response,
};
use http_body_util::BodyExt;

use tower::ServiceExt;

pub(super) fn opts() -> HttpOptions {
    HttpOptions {
        slug: "nocturne".into(),
        body_limit: DEFAULT_BODY_LIMIT,
        upload_limit: DEFAULT_BODY_LIMIT,
        assets_dir: None,
    }
}

pub(super) async fn send(app: Router, method: Method, uri: &str, body: Vec<u8>) -> Response {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-length", body.len())
        .body(Body::from(body))
        .unwrap();
    app.oneshot(req).await.unwrap()
}

pub(super) async fn get(app: Router, uri: &str) -> Response {
    send(app, Method::GET, uri, Vec::new()).await
}

pub(super) async fn text(res: Response) -> String {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

pub(super) fn hdr<'a>(res: &'a Response, name: &str) -> &'a str {
    res.headers().get(name).unwrap().to_str().unwrap()
}

pub(super) fn assert_secure(res: &Response) {
    let csp = hdr(res, "content-security-policy");
    for part in [
        "default-src 'self'",
        "script-src 'self'",
        "style-src 'self'",
        "frame-ancestors 'none'",
        "object-src 'none'",
        "base-uri 'none'",
    ] {
        assert!(csp.contains(part), "CSP lacks {part}: {csp}");
    }
    assert!(!csp.contains("unsafe") && !csp.contains("nonce-"), "{csp}");
    assert!(hdr(res, "strict-transport-security").starts_with("max-age="));
    assert_eq!(hdr(res, "x-content-type-options"), "nosniff");
    assert_eq!(hdr(res, "referrer-policy"), "no-referrer");
    assert_eq!(hdr(res, "cross-origin-opener-policy"), "same-origin");
    assert_eq!(hdr(res, "cross-origin-resource-policy"), "same-origin");
    assert!(hdr(res, "permissions-policy").contains("camera=()"));
    assert_eq!(hdr(res, "x-request-id").len(), 36);
}

#[tokio::test]
async fn healthz_is_ok_and_secure() {
    let res = get(app(&opts()), "/healthz").await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_secure(&res);
    assert_eq!(text(res).await, "ok");
}

#[tokio::test]
async fn version_reports_product_and_api() {
    let res = get(app(&opts()), "/version").await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = text(res).await;
    assert!(body.contains("\"product\":\"nocturne\""), "{body}");
    assert!(body.contains(env!("CARGO_PKG_VERSION")), "{body}");
}

#[tokio::test]
async fn errors_carry_headers_too() {
    let res = get(app(&opts()), "/nope").await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
    assert_secure(&res);
}

#[tokio::test]
async fn client_request_id_is_replaced() {
    let req = Request::get("/healthz")
        .header("x-request-id", "forged")
        .body(Body::empty())
        .unwrap();
    let res = app(&opts()).oneshot(req).await.unwrap();
    assert_ne!(hdr(&res, "x-request-id"), "forged");
}

#[tokio::test]
async fn serve_keys_limits_by_peer_addr() {
    use crate::limits::{Limit, RateLimit, Salt, SystemClock as Clk};
    let lim = Limit {
        burst: 1,
        per_sec: 0.001,
    };
    let rl = RateLimit::new(Salt::generate(), std::sync::Arc::new(Clk), lim, 8);
    let routes = Router::new().route("/x", axum::routing::get(|| async { "ok" }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let app = with_layers(rl.apply(routes), &opts());
    let server = tokio::spawn(serve(listener, app, async { stopped.await.unwrap() }));
    let status = |from: &'static str| async move {
        let sock = tokio::net::TcpSocket::new_v4().unwrap();
        sock.bind(format!("{from}:0").parse().unwrap()).unwrap();
        let mut s = sock.connect(addr).await.unwrap().into_std().unwrap();
        tokio::task::spawn_blocking(move || {
            use std::io::{Read, Write};
            let mut out = String::new();
            s.set_nonblocking(false).unwrap();
            s.write_all(b"GET /x HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\r\n")
                .unwrap();
            s.read_to_string(&mut out)
                .map(|_| out[9..12].to_string())
                .unwrap()
        })
        .await
        .unwrap()
    };
    assert_eq!(status("127.0.0.1").await, "200");
    assert_eq!(status("127.0.0.1").await, "429");
    assert_eq!(status("127.0.0.2").await, "200", "other peer, own bucket");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}
