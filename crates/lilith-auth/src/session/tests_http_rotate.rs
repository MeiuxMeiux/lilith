//! HTTP: rotation cookie after a role change, revoke kills the next request.

use axum::http::StatusCode;

use super::tests_http::{call, set_cookie_of};
use super::tests_rig::*;

#[tokio::test]
async fn role_change_rotates_cookie_on_next_request() {
    let r = rig();
    let i = r.sign_in(r.admin);
    r.set_role(r.admin, "support");
    let res = call(&r, "POST", "/post", Some(&i.token), Some(&i.csrf)).await;
    assert_eq!(
        res.status(),
        StatusCode::OK,
        "csrf of the presented token still counts"
    );
    let cookie = set_cookie_of(&res).expect("rotated cookie");
    let new = cookie
        .split(';')
        .next()
        .unwrap()
        .split_once('=')
        .unwrap()
        .1
        .to_owned();
    assert_ne!(new, i.token);
    assert_eq!(
        call(&r, "GET", "/me", Some(&i.token), None).await.status(),
        StatusCode::OK,
        "SEC-A12: an in-flight request on the old cookie rides the grace"
    );
    r.clock.advance(r.s.policy().grace_ms);
    assert_eq!(
        call(&r, "GET", "/me", Some(&i.token), None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&r, "GET", "/me", Some(&new), None).await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn revoked_session_next_request_is_401() {
    let r = rig();
    let i = r.sign_in(r.editor);
    assert_eq!(
        call(&r, "GET", "/me", Some(&i.token), None).await.status(),
        StatusCode::OK
    );
    r.s.revoke(&r.store, r.admin, i.id).unwrap();
    assert_eq!(
        call(&r, "GET", "/me", Some(&i.token), None).await.status(),
        StatusCode::UNAUTHORIZED
    );
}
