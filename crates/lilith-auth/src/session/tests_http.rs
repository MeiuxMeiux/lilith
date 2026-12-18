//! HTTP behaviour through the real layer and extractors (tower oneshot, no ports).

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{middleware, Router};
use tower::ServiceExt;

use super::http::{layer, CsrfGuard, RequireSession, RequireStepUp, SessionState};
use super::tests_rig::*;
use super::*;

fn app(r: &Rig) -> Router {
    let st = SessionState {
        store: r.store.clone(),
        sessions: r.s.clone(),
    };
    Router::new()
        .route(
            "/me",
            get(|RequireSession(s): RequireSession| async move { s.csrf() }),
        )
        .route(
            "/post",
            post(|_: CsrfGuard, _: RequireSession| async { "ok" }),
        )
        .route(
            "/keys",
            post(|_: CsrfGuard, _: RequireStepUp| async { "ok" }),
        )
        .layer(middleware::from_fn_with_state(st, layer))
}

pub(super) async fn call(
    r: &Rig,
    method: &str,
    uri: &str,
    tok: Option<&str>,
    csrf: Option<&str>,
) -> Response {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = tok {
        b = b.header(header::COOKIE, format!("theme=dark; {COOKIE}={t}"));
    }
    if let Some(c) = csrf {
        b = b.header(CSRF_HEADER, c);
    }
    app(r)
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

pub(super) fn set_cookie_of(res: &Response) -> Option<String> {
    res.headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_owned())
}

#[tokio::test]
async fn no_session_is_401() {
    let r = rig();
    assert_eq!(
        call(&r, "GET", "/me", None, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let res = call(&r, "GET", "/me", Some(&"a".repeat(64)), None).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert!(
        set_cookie_of(&res).unwrap().contains("Max-Age=0"),
        "dead cookie is cleared"
    );
}

#[tokio::test]
async fn csrf_missing_or_bad_is_403() {
    let r = rig();
    let i = r.sign_in(r.editor);
    let t = Some(&*i.token);
    assert_eq!(
        call(&r, "POST", "/post", t, None).await.status(),
        StatusCode::FORBIDDEN
    );
    let bad = "f".repeat(64);
    assert_eq!(
        call(&r, "POST", "/post", t, Some(&bad)).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&r, "POST", "/post", None, Some(&i.csrf))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&r, "POST", "/post", t, Some(&i.csrf)).await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn sensitive_route_needs_fresh_step_up() {
    let r = rig();
    let i = r.sign_in(r.owner);
    let res = call(&r, "POST", "/keys", Some(&i.token), Some(&i.csrf)).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    let hint = res
        .headers()
        .get(header::WWW_AUTHENTICATE)
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(hint, "StepUp max_age=300");
    let up = r.s.step_up(&r.store, &i.token, who(r.owner)).unwrap();
    let ok = call(&r, "POST", "/keys", Some(&up.token), Some(&up.csrf)).await;
    assert_eq!(ok.status(), StatusCode::OK);
    r.clock.advance(5 * MIN + 1);
    let stale = call(&r, "POST", "/keys", Some(&up.token), Some(&up.csrf)).await;
    assert_eq!(stale.status(), StatusCode::UNAUTHORIZED);
    assert!(stale.headers().contains_key(header::WWW_AUTHENTICATE));
}
