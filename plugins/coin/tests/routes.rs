//! Routes: the public show leaks no token data; every admin route needs a session, the
//! live permission and (for writes) a fresh step-up, checked before any body is read;
//! a confirmed repoint answers `{ok, old, destination}`.

use crate::common;

use axum::http::StatusCode;
use common::fake::{app, call};
use lilith_plugin_coin::routes::{MANAGE, REPOINT};

const TO: &str = r#"{"destination":"https://nocturne.example/tonight"}"#;
const PATH: &str = "/admin/coins/brass/repoint";

#[tokio::test(flavor = "current_thread")]
async fn gates_then_repoints() {
    let r = common::rig("coin_routes");
    r.svc
        .put(
            "owner",
            &common::coin("brass", &format!("https://{}", common::HOST)),
        )
        .unwrap();
    let wire = r.wire;
    let app = app(r.svc.clone(), r.egress);
    let (code, body) = call(&app, "/show/brass", &[], "").await;
    assert_eq!(code, StatusCode::OK);
    assert!(
        !body.contains("coin_token") && !body.contains("key_id"),
        "{body}"
    );
    let (who, perm, step) = (("x-who", "m1"), ("x-perms", REPOINT), ("x-step", "1"));
    assert_eq!(call(&app, PATH, &[], TO).await.0, StatusCode::UNAUTHORIZED);
    let (c, b) = call(&app, PATH, &[who, ("x-perms", MANAGE), step], TO).await;
    assert_eq!((c, b.contains("forbidden")), (StatusCode::FORBIDDEN, true));
    let (c, b) = call(&app, PATH, &[who, perm], "{not json").await;
    assert_eq!(
        (c, b.contains("step_up")),
        (StatusCode::FORBIDDEN, true),
        "gate before body"
    );
    assert_eq!(wire.seen.lock().unwrap().len(), 0);
    let (c, b) = call(&app, PATH, &[who, perm, step], TO).await;
    assert_eq!(c, StatusCode::OK, "{b}");
    assert!(
        b.contains("\"old\":\"https://nocturne.example/listen\""),
        "{b}"
    );
    let (c, b) = call(&app, "/admin", &[who, perm], "").await;
    assert_eq!(c, StatusCode::OK);
    assert!(
        b.contains("\"has_token\":true") && b.contains("tonight"),
        "{b}"
    );
}

/// The RBAC table for the admin routes: each row is denied without a session, without
/// the permission, and (writes) without a fresh step-up; nothing is stored or sent.
#[tokio::test(flavor = "current_thread")]
async fn every_admin_route_denies() {
    let r = common::rig("coin_deny");
    let base = format!("https://{}", common::HOST);
    let set = serde_json::to_string(&common::coin("brass", &base)).unwrap();
    let wire = r.wire;
    let svc = r.svc.clone();
    let app = app(r.svc.clone(), r.egress);
    let who = ("x-who", "m1");
    let step = ("x-step", "1");
    let rows: [(&str, &str, &str, bool); 3] = [
        ("/admin", "", MANAGE, false),
        ("/admin/coins", set.as_str(), MANAGE, true),
        (PATH, TO, REPOINT, true),
    ];
    for (uri, body, need, stepped) in rows {
        let (c, b) = call(&app, uri, &[], body).await;
        assert_eq!(
            (c, b.contains("sign_in")),
            (StatusCode::UNAUTHORIZED, true),
            "{uri}"
        );
        let (c, _) = call(&app, uri, &[who, ("x-perms", "site.edit"), step], body).await;
        assert_eq!(c, StatusCode::FORBIDDEN, "{uri} without {need}");
        if stepped {
            let (c, b) = call(&app, uri, &[who, ("x-perms", need)], body).await;
            assert_eq!(
                (c, b.contains("step_up")),
                (StatusCode::FORBIDDEN, true),
                "{uri}"
            );
        }
    }
    assert!(svc.list().unwrap().is_empty(), "no denied write stored");
    assert_eq!(wire.seen.lock().unwrap().len(), 0, "no denied call sent");
    let (c, b) = call(
        &app,
        "/admin/coins",
        &[who, ("x-perms", MANAGE), step],
        &set,
    )
    .await;
    assert_eq!(c, StatusCode::OK, "{b}");
    let bad = r#"{"destination":"https://169.254.169.254/latest"}"#;
    let (c, _) = call(&app, PATH, &[who, ("x-perms", REPOINT), step], bad).await;
    assert_eq!(c, StatusCode::BAD_REQUEST);
    let extra = r#"{"destination":"https://nocturne.example/x","token":"y"}"#;
    let (c, _) = call(&app, PATH, &[who, ("x-perms", REPOINT), step], extra).await;
    assert_eq!(c, StatusCode::BAD_REQUEST, "unknown fields refused");
    assert_eq!(
        call(&app, "/show/nope", &[], "").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(wire.seen.lock().unwrap().len(), 0);
}
