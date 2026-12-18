//! Public routes end to end through the plugin router: the page shows the code form,
//! a bad code is 403, a good one lists the beta artifacts behind a grant, the download
//! serves only a currently served artifact whose bytes still match, help page renders.

use crate::common;

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use common::{rel, shelf};
use lilith_plugin_releases::{LocalFiles, Releases};
use lilith_sdk::Plugin;
use tower::ServiceExt;

async fn call(app: &axum::Router, method: &str, uri: &str, body: &str) -> (StatusCode, String) {
    let req = Request::builder().method(method).uri(uri);
    let req = req.header("content-type", "application/x-www-form-urlencoded");
    let res = app
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let code = res.status();
    let b = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (code, String::from_utf8_lossy(&b).into_owned())
}

fn link(html: &str) -> String {
    let at = html.find("/p/releases/dl/").expect("a download link");
    let rest = &html[at + "/p/releases".len()..];
    rest[..rest.find('"').unwrap()].to_string()
}

#[tokio::test]
async fn code_gate_then_download_from_the_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("nocturne.AppImage");
    std::fs::write(&src, b"nocturne beta build").unwrap();
    let files = LocalFiles::new(dir.path().join("store"));
    let (sum, size) = files.add(&src).unwrap();
    let (s, _) = shelf("routes-gate");
    let mut r = rel("v0.1.0-beta", &[("linux", &sum)]);
    r.artifacts[0].size = size;
    r.notes = "Nocturne <b>first</b> beta".into();
    s.publish(&r, "owner").unwrap();
    let code = s.mint_code("tester").unwrap();
    let app = Releases::new(s.clone(), files).routes().unwrap();

    let (st, page) = call(&app, "GET", "/", "").await;
    assert_eq!(st, StatusCode::OK);
    assert!(page.contains("<li-input name=\"code\"") && page.contains("v0.1.0-beta"));
    assert!(page.contains("&lt;b&gt;first") && !page.contains("<b>first"));
    assert!(!page.contains(&sum), "no artifact before a code");
    for bad in ["<select", "<script", "style=", "type=\"checkbox\""] {
        assert!(!page.contains(bad), "{bad}");
    }

    let (st, page) = call(&app, "POST", "/unlock", "code=WRONG-CODE").await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert!(page.contains("did not unlock") && !page.contains(&sum));

    let (st, page) = call(&app, "POST", "/unlock", &format!("code={code}")).await;
    assert_eq!(st, StatusCode::OK);
    assert!(page.contains(&format!("sha256 {sum}")) && page.contains("19 B"));
    let dl = link(&page);
    let (st, bytes) = call(&app, "GET", &dl, "").await;
    assert_eq!(
        (st, bytes.as_str()),
        (StatusCode::OK, "nocturne beta build")
    );

    let other = dl.replace(&sum, &"b".repeat(64));
    assert_eq!(call(&app, "GET", &other, "").await.0, StatusCode::NOT_FOUND);
    let fake = format!("/dl/{}/{sum}", "0".repeat(48));
    assert_eq!(call(&app, "GET", &fake, "").await.0, StatusCode::NOT_FOUND);

    let fp = s.codes().unwrap()[0].fingerprint.clone();
    s.revoke_code(&fp).unwrap();
    assert_eq!(call(&app, "GET", &dl, "").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rolled_away_artifacts_stop_serving_and_help_page_renders() {
    let dir = tempfile::tempdir().unwrap();
    let files = LocalFiles::new(dir.path().join("store"));
    let (s, _) = shelf("routes-roll");
    let mut sums = Vec::new();
    for (i, v) in ["v0.1.0", "v0.1.1"].iter().enumerate() {
        let src = dir.path().join(format!("b{i}"));
        std::fs::write(&src, format!("build {i}")).unwrap();
        let (sum, size) = files.add(&src).unwrap();
        let mut r = rel(v, &[("linux", &sum)]);
        r.artifacts[0].size = size;
        s.publish(&r, "owner").unwrap();
        sums.push(sum);
    }
    let code = s.mint_code("tester").unwrap();
    let app = Releases::new(s.clone(), files).routes().unwrap();
    let g = s.unlock(&code).unwrap().unwrap();
    assert_eq!(
        call(&app, "GET", &format!("/dl/{g}/{}", sums[0]), "")
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    s.rollback("beta", "owner").unwrap();
    let (st, b) = call(&app, "GET", &format!("/dl/{g}/{}", sums[0]), "").await;
    assert_eq!((st, b.as_str()), (StatusCode::OK, "build 0"));
    assert_eq!(
        call(&app, "GET", &format!("/dl/{g}/{}", sums[1]), "")
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    let (st, help) = call(&app, "GET", "/install", "").await;
    assert_eq!(st, StatusCode::OK);
    assert!(help.contains("Installing an unsigned app") && help.contains("sha256sum"));
    let _ = Arc::new(());
}
