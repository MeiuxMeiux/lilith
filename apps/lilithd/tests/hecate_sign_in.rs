//! W3-02b2: passphrase sign-in on the public auth path: the normal `__Host-` session,
//! every miss the same shape, a lock -> 429, the owner switch refuses, and the kernel
//! limiter keys on both client IP and target account.
#![cfg(feature = "passphrase")]

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilith_auth::session::COOKIE;
use lilith_store::Ulid;
use rig::{parse, rig, Rig, Who};

const SIGN: &str = "/admin/api/auth/passphrase";
const PHRASE: &str = "velvet ash and gilt";

/// A rig whose owner has a passphrase (set through the route, stepped up).
async fn with_phrase() -> (Rig, Who) {
    let r = rig();
    let o = r.owner();
    let up = r.step_up(&o);
    let body = format!(r#"{{"passphrase":"{PHRASE}"}}"#);
    let put = "/admin/api/account/passphrase";
    let (code, _, _) = r.call("PUT", put, Some(&up), true, Some(&body)).await;
    assert_eq!(code, 200);
    (r, up)
}

async fn sign(r: &Rig, user: &str, phrase: &str, ip: [u8; 4]) -> (u16, String, Option<String>) {
    let body = serde_json::json!({ "user": user, "passphrase": phrase }).to_string();
    let mut req = Request::post(SIGN)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from((ip, 4000))));
    let (code, res, body) = r.send(req).await;
    let cookie = res
        .headers()
        .get("set-cookie")
        .map(|v| v.to_str().unwrap().to_string());
    (code, body, cookie)
}

#[tokio::test]
async fn sign_in_issues_the_normal_session_and_misses_look_alike() {
    let (r, o) = with_phrase().await;
    let me = o.user.to_string();
    let wrong = sign(&r, &me, "not the right phrase", [10, 0, 0, 1]).await;
    let nobody = sign(&r, &Ulid::new().to_string(), PHRASE, [10, 0, 0, 2]).await;
    let junk = sign(&r, "not-an-id", PHRASE, [10, 0, 0, 3]).await;
    for (code, body, cookie) in [&wrong, &nobody, &junk] {
        assert_eq!(
            (*code, body.as_str()),
            (401, r#"{"error":"bad_passphrase"}"#)
        );
        assert!(cookie.is_none());
    }
    let (code, body, cookie) = sign(&r, &me, PHRASE, [10, 0, 0, 4]).await;
    assert_eq!(code, 200, "{body}");
    let cookie = cookie.unwrap();
    assert!(cookie.starts_with(&format!("{COOKIE}=")) && cookie.contains("HttpOnly"));
    assert!(parse(&body)["csrf"].as_str().is_some_and(|c| !c.is_empty()));
    let pair = cookie.split(';').next().unwrap().to_string();
    let req = Request::get("/admin/api/account/ways-in").header("cookie", pair);
    let (code, _, body) = r.send(req.body(Body::empty()).unwrap()).await;
    assert_eq!(
        (code, parse(&body)["passphrase"].clone()),
        (200, true.into())
    );
}

#[tokio::test]
async fn repeats_lock_and_the_switch_refuses() {
    let (r, o) = with_phrase().await;
    let me = o.user.to_string();
    for i in 0..5 {
        let (code, _, _) = sign(&r, &me, "wrong wrong wrong", [10, 0, 1, i]).await;
        assert_eq!(code, 401);
    }
    let (code, body, _) = sign(&r, &me, PHRASE, [10, 0, 1, 9]).await;
    assert_eq!((code, body.as_str()), (429, r#"{"error":"locked"}"#));

    let (r, o) = with_phrase().await;
    let up = r.step_up(&o);
    let off = r#"{"passphrase":false}"#;
    let sw = "/admin/api/settings/passphrase";
    assert_eq!(r.call("PUT", sw, Some(&up), true, Some(off)).await.0, 200);
    let (code, body, cookie) = sign(&r, &o.user.to_string(), PHRASE, [10, 0, 2, 1]).await;
    assert_eq!(
        (code, body.as_str()),
        (403, r#"{"error":"passphrase_off"}"#)
    );
    assert!(cookie.is_none());
}

#[tokio::test]
async fn limiter_keys_on_ip_and_on_account() {
    let r = rig();
    // one IP spraying many accounts
    for _ in 0..10 {
        assert_eq!(
            sign(&r, &Ulid::new().to_string(), "x", [10, 1, 0, 1])
                .await
                .0,
            401
        );
    }
    let (code, body, _) = sign(&r, &Ulid::new().to_string(), "x", [10, 1, 0, 1]).await;
    assert_eq!((code, body.as_str()), (429, r#"{"error":"rate_limited"}"#));
    // many IPs hammering one account
    let target = Ulid::new().to_string();
    for i in 0..10 {
        assert_eq!(sign(&r, &target, "x", [10, 2, 0, i]).await.0, 401);
    }
    assert_eq!(sign(&r, &target, "x", [10, 2, 1, 1]).await.0, 429);
    assert_eq!(
        sign(&r, &Ulid::new().to_string(), "x", [10, 3, 0, 1])
            .await
            .0,
        401
    );
}
