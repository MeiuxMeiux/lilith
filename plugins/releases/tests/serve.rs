//! SECURITY-REVIEW-2 R2/R3: `/dl` holds at most `DL_SLOTS` streams (then 503 +
//! Retry-After until a body ends), a stored file whose bytes drift after the hash verdict
//! was cached is refused, and publish and serve share one size limit (`MAX_SIZE`).

use crate::common;

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use common::{art, rel, sha, shelf};
use lilith_plugin_releases::model::MAX_SIZE;
use lilith_plugin_releases::{LocalFiles, Releases, DL_SLOTS};
use lilith_sdk::Plugin;
use tower::ServiceExt;

async fn send(app: &axum::Router, method: &str, uri: &str, body: &str) -> axum::response::Response {
    let req = Request::builder().method(method).uri(uri);
    let req = req.header("content-type", "application/x-www-form-urlencoded");
    let req = req.body(Body::from(body.to_string())).unwrap();
    app.clone().oneshot(req).await.unwrap()
}

#[tokio::test]
async fn downloads_beyond_the_slots_wait_until_a_body_ends() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("nocturne.AppImage");
    std::fs::write(&src, vec![7u8; 300 * 1024]).unwrap();
    let files = LocalFiles::new(dir.path().join("store"));
    let (sum, size) = files.add(&src).unwrap();
    let (s, _) = shelf("serve-slots");
    let mut r = rel("v0.2.0-beta", &[("linux", &sum)]);
    r.artifacts[0].size = size;
    s.publish(&r, "owner").unwrap();
    let code = s.mint_code("tester").unwrap();
    let app = Releases::new(s, files).routes().unwrap();
    let res = send(&app, "POST", "/unlock", &format!("code={code}")).await;
    let page = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let page = String::from_utf8_lossy(&page);
    let at = page.find("/p/releases/dl/").unwrap() + "/p/releases".len();
    let dl = page[at..at + page[at..].find('"').unwrap()].to_string();

    let mut held = Vec::new();
    for _ in 0..DL_SLOTS {
        let res = send(&app, "GET", &dl, "").await;
        assert_eq!(res.status(), StatusCode::OK);
        held.push(res);
    }
    let busy = send(&app, "GET", &dl, "").await;
    assert_eq!(busy.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(busy.headers()[header::RETRY_AFTER], "30");
    let done = held.pop().unwrap();
    let body = to_bytes(done.into_body(), usize::MAX).await.unwrap();
    assert_eq!(body.len() as u64, size, "streamed whole");
    assert_eq!(send(&app, "GET", &dl, "").await.status(), StatusCode::OK);
}

#[test]
fn drift_after_the_cached_verdict_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("a");
    std::fs::write(&src, b"original").unwrap();
    let files = LocalFiles::new(dir.path().join("store"));
    let (sum, _) = files.add(&src).unwrap();
    assert!(files.read(&sum).is_some(), "verdict cached");
    let stored = files.path(&sum).unwrap();
    std::fs::write(&stored, b"tampered").unwrap();
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&stored)
        .unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    f.set_modified(later).unwrap();
    assert!(files.read(&sum).is_none(), "same length, new bytes");
}

#[test]
fn publish_and_serve_share_one_size_limit() {
    let mut r = rel("v0.3.0-beta", &[("linux", &sha('a'))]);
    r.artifacts[0].size = MAX_SIZE;
    assert!(r.check().is_ok());
    r.artifacts = vec![art("linux", &sha('a'))];
    r.artifacts[0].size = MAX_SIZE + 1;
    assert!(r.check().is_err(), "publish refuses over MAX_SIZE");

    let dir = tempfile::tempdir().unwrap();
    let files = LocalFiles::new(dir.path());
    let big = sha('d');
    let f = std::fs::File::create(dir.path().join(&big)).unwrap();
    f.set_len(MAX_SIZE + 1).unwrap();
    assert!(files.open(&big).is_none(), "serve refuses over MAX_SIZE");
}
