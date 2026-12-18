//! Profile file helpers (DD-36): multipart upload, raw GET of a file link, a kid.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lilith_plugin_household::kids::NewKid;
use tower::ServiceExt;

pub const PDF: &[u8] = b"%PDF-1.7\nNocturne permission slip\n%%EOF";

pub async fn upload(
    app: &axum::Router,
    p: &str,
    user: &str,
    kind: &str,
    b: &[u8],
) -> (StatusCode, serde_json::Value) {
    let mut body =
        format!("--XB\r\nContent-Disposition: form-data; name=\"kind\"\r\n\r\n{kind}\r\n")
            .into_bytes();
    body.extend(b"--XB\r\nContent-Disposition: form-data; name=\"file\"; filename=\"C:\\\\x\\\\wren.png\"\r\nContent-Type: image/png\r\n\r\n");
    body.extend(b);
    body.extend(b"\r\n--XB--\r\n");
    let req = Request::post(format!("{p}/files"))
        .header("content-type", "multipart/form-data; boundary=XB")
        .header("x-test-user", user)
        .body(Body::from(body))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let s = res.status();
    let b = res.into_body().collect().await.unwrap().to_bytes();
    (s, serde_json::from_slice(&b).unwrap_or_default())
}

pub async fn raw(app: &axum::Router, uri: &str, user: &str) -> (StatusCode, Vec<u8>, String) {
    let mut req = Request::get(uri);
    if !user.is_empty() {
        req = req.header("x-test-user", user);
    }
    let res = app
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (s, cc) = (
        res.status(),
        res.headers()
            .get("cache-control")
            .map(|v| v.to_str().unwrap().to_string()),
    );
    (
        s,
        res.into_body().collect().await.unwrap().to_bytes().to_vec(),
        cc.unwrap_or_default(),
    )
}

pub fn kid(r: &super::Rig) -> String {
    let k = NewKid {
        display_name: "Wren Nocturne".into(),
        birth_year: 2016,
        has_allergy: false,
        dietary: vec![],
    };
    r.h.add_kid("ada", &k).unwrap()
}
