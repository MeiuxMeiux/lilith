//! W3-03: the add-device link as the account screen gets it (link + QR SVG, shown once,
//! origin from config even under a spoofed Host), and the public redeem on the new
//! device: it starts a ceremony, never sets a cookie, and a second redeem is refused.

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use rig::{parse, rig, Rig, Who};

const LINK: &str = "/admin/api/account/devices/link";
const ORIGIN: &str = "http://localhost:8787";

/// POST as `who` with CSRF and extra headers, from a fixed client address.
async fn post(
    r: &Rig,
    url: &str,
    who: Option<&Who>,
    body: &str,
    extra: &[(&str, &str)],
) -> (u16, Option<String>, String) {
    let mut b = Request::post(url).header("content-type", "application/json");
    if let Some(w) = who {
        b = b
            .header("cookie", w.cookie())
            .header("x-csrf-token", &w.issued.csrf);
    }
    for (k, v) in extra {
        b = b.header(*k, *v);
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 1, 0, 1], 4000))));
    let (code, res, text) = r.send(req).await;
    let cookie = res
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_string());
    (code, cookie, text)
}

#[tokio::test]
async fn link_carries_the_configured_origin_even_under_a_spoofed_host() {
    let r = rig();
    let up = r.step_up(&r.owner());
    let spoof = [
        ("host", "evil.example"),
        ("x-forwarded-host", "evil.example"),
        ("forwarded", "host=evil.example"),
    ];
    let (code, _, body) = post(&r, LINK, Some(&up), "{}", &spoof).await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    let link = v["link"].as_str().unwrap();
    let token = link
        .strip_prefix(&format!("{ORIGIN}/admin/add-device#"))
        .expect(link);
    assert_eq!(token.len(), 64);
    assert!(
        !body.contains("evil"),
        "Host never reaches the link or the QR"
    );
    assert!(
        v.get("token").is_none(),
        "the token appears once, inside the link"
    );
    let svg = v["svg"].as_str().unwrap();
    assert!(svg.starts_with("<svg ") && svg.contains("currentColor"));
    assert!(!svg.contains("<script") && !svg.contains("href"));
    assert!(v["expires_ms"].as_i64().unwrap() > 0);
}

#[tokio::test]
async fn redeem_starts_a_ceremony_without_a_session_and_only_once() {
    let r = rig();
    let up = r.step_up(&r.owner());
    let (_, _, body) = post(&r, LINK, Some(&up), "{}", &[]).await;
    let link = parse(&body)["link"].as_str().unwrap().to_string();
    let token = link.rsplit('#').next().unwrap();
    let redeem = serde_json::json!({ "token": token }).to_string();
    let begin = "/admin/api/auth/link/begin";
    let (code, cookie, body) = post(&r, begin, None, &redeem, &[]).await;
    assert_eq!(code, 200, "{body}");
    assert!(cookie.is_none(), "redeem never sets a cookie");
    let v = parse(&body);
    assert!(v["challenge"].as_str().is_some() && v["options"].is_object());
    let (code, cookie, body) = post(&r, begin, None, &redeem, &[]).await;
    assert_eq!((code, body.as_str()), (409, r#"{"error":"link_busy"}"#));
    assert!(cookie.is_none());
    let bad = r#"{"token":"not-a-real-token"}"#;
    let (code, _, body) = post(&r, begin, None, bad, &[]).await;
    assert_eq!((code, body.as_str()), (404, r#"{"error":"link_unknown"}"#));
    let finish = r#"{"challenge":"nope","credential":{"id":"AA","rawId":"AA","type":"public-key","response":{"attestationObject":"AA","clientDataJSON":"AA"}}}"#;
    let (code, cookie, _) = post(&r, "/admin/api/auth/link/finish", None, finish, &[]).await;
    assert_eq!(code, 400);
    assert!(cookie.is_none());
}
