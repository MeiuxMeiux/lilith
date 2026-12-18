//! W3-03: recovery-add over HTTP. A recovery code starts a passkey ceremony on the public
//! path and never yields a session (no `Set-Cookie`, ever); the code is reserved while a
//! ceremony is live, freed by a failed finish; CSRF applies once a session rides along;
//! the kernel limiter keys on client IP and the code.

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use rig::{parse, rig, Rig, Who};

const BEGIN: &str = "/admin/api/auth/recovery/begin";
const FINISH: &str = "/admin/api/auth/recovery/finish";

/// POST from `ip`, as `who` (cookie, plus CSRF when `csrf`). Returns any Set-Cookie.
async fn post(
    r: &Rig,
    url: &str,
    who: Option<(&Who, bool)>,
    body: &str,
    ip: u8,
) -> (u16, Option<String>, String) {
    let mut b = Request::post(url).header("content-type", "application/json");
    if let Some((w, csrf)) = who {
        b = b.header("cookie", w.cookie());
        if csrf {
            b = b.header("x-csrf-token", &w.issued.csrf);
        }
    }
    let mut req = b.body(Body::from(body.to_string())).unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 2, 0, ip], 4000))));
    let (code, res, text) = r.send(req).await;
    let cookie = res
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_string());
    (code, cookie, text)
}

/// A rig whose owner holds a fresh recovery set; returns the owner and one code.
async fn with_codes() -> (Rig, Who, String) {
    let r = rig();
    let up = r.step_up(&r.owner());
    let (code, _, body) = r
        .call(
            "POST",
            "/admin/api/account/recovery",
            Some(&up),
            true,
            Some("{}"),
        )
        .await;
    assert_eq!(code, 200);
    let first = parse(&body)["codes"][0].as_str().unwrap().to_string();
    (r, up, first)
}

fn code_body(code: &str) -> String {
    serde_json::json!({ "code": code }).to_string()
}

#[tokio::test]
async fn a_code_starts_a_ceremony_but_never_a_session() {
    let (r, _, code) = with_codes().await;
    let (st, cookie, body) = post(&r, BEGIN, None, &code_body("not-a-code-0000"), 1).await;
    assert_eq!((st, body.as_str()), (401, r#"{"error":"bad_code"}"#));
    assert!(cookie.is_none());

    let (st, cookie, body) = post(&r, BEGIN, None, &code_body(&code), 2).await;
    assert_eq!(st, 200, "{body}");
    assert!(cookie.is_none(), "recovery-add never sets a cookie");
    let challenge = parse(&body)["challenge"].as_str().unwrap().to_string();
    assert!(parse(&body)["options"].is_object());

    let (st, cookie, body) = post(&r, BEGIN, None, &code_body(&code), 3).await;
    assert_eq!((st, body.as_str()), (409, r#"{"error":"code_busy"}"#));
    assert!(cookie.is_none());

    // A bad attestation fails the finish, frees the code, and still sets nothing.
    let cred = r#"{"id":"AA","rawId":"AA","type":"public-key","response":{"attestationObject":"AA","clientDataJSON":"AA"}}"#;
    let finish = format!(r#"{{"challenge":"{challenge}","credential":{cred}}}"#);
    let (st, cookie, body) = post(&r, FINISH, None, &finish, 4).await;
    assert_eq!((st, body.as_str()), (400, r#"{"error":"passkey_refused"}"#));
    assert!(cookie.is_none());
    let (st, cookie, _) = post(&r, BEGIN, None, &code_body(&code), 5).await;
    assert_eq!(st, 200, "a failed finish frees the code");
    assert!(cookie.is_none());
}

#[tokio::test]
async fn csrf_applies_when_a_session_rides_along() {
    let (r, up, code) = with_codes().await;
    let (st, _, _) = post(&r, BEGIN, Some((&up, false)), &code_body(&code), 6).await;
    assert_eq!(st, 403, "a session without its CSRF token is refused");
    let (st, cookie, _) = post(&r, BEGIN, Some((&up, true)), &code_body(&code), 7).await;
    assert_eq!(st, 200);
    assert!(cookie.is_none(), "the signed-in session is left untouched");
}

#[tokio::test]
async fn the_limiter_keys_on_ip_and_on_the_code() {
    let (r, _, _) = with_codes().await;
    let guess = code_body("aaaa-bbbb-cccc-dddd");
    for _ in 0..5 {
        assert_eq!(post(&r, BEGIN, None, &guess, 8).await.0, 401);
    }
    let (st, cookie, body) = post(&r, BEGIN, None, &guess, 8).await;
    assert_eq!((st, body.as_str()), (429, r#"{"error":"rate_limited"}"#));
    assert!(cookie.is_none());
    // Many addresses cannot hammer one code either.
    assert_eq!(
        post(&r, BEGIN, None, &guess, 9).await.0,
        429,
        "code bucket empty"
    );
    // A fresh code from a fresh address is not throttled by the others.
    let other = code_body("eeee-ffff-gggg-hhhh");
    assert_eq!(post(&r, BEGIN, None, &other, 10).await.0, 401);
}
