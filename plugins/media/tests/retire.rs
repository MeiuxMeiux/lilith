//! Retire and restore (card A2-08): media.manage + CSRF + an audit row; 409 naming the
//! page while a published page uses the item; public dark after retire, back after
//! restore; bytes stay on disk. Bulk: retire_bulk.rs, kit: retire_kit.rs.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use tower::ServiceExt;

use super::retire_kit::{call, files, rig, HOME};

#[tokio::test(flavor = "current_thread")]
async fn retire_refuses_in_use_then_restores_unchanged() {
    let (lib, dir, host, app, [used, free, _]) = rig("retire_route");
    let public = format!("/{used}/768.jpg");
    let get = |p: &str| Request::get(p).body(Body::empty()).unwrap();
    assert_eq!(
        app.clone().oneshot(get(&public)).await.unwrap().status(),
        StatusCode::OK
    );

    let retire = |id: &str| format!("/items/{id}/retire");
    assert_eq!(
        call(&app, "POST", &retire(&free), "editor-luna", "")
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let no_csrf = Request::post(retire(&free))
        .header("x-who", "admin-nyx")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(no_csrf).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );

    let (st, body) = call(&app, "POST", &retire(&used), "admin-nyx", "").await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        body,
        json!({ "error": "in_use", "pages": ["Page nocturne-home"] })
    );

    let before = files(dir.path());
    let item = lib.get(&used).unwrap();
    lib.set_uses(HOME, &[], true).unwrap();
    assert_eq!(
        call(&app, "POST", &retire(&used), "admin-nyx", "").await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "POST", &retire(&used), "admin-nyx", "").await.0,
        StatusCode::NOT_FOUND
    );
    assert!(
        lib.list().unwrap().iter().all(|i| i.id != used),
        "left the library"
    );
    let (st, r) = call(&app, "GET", "/retired", "admin-nyx", "").await;
    assert_eq!(
        (st, r["items"][0]["id"].as_str()),
        (StatusCode::OK, Some(used.as_str()))
    );
    assert_eq!(
        call(&app, "GET", "/retired", "editor-luna", "").await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(files(dir.path()), before, "bytes still on disk");

    lib.set_uses(HOME, std::slice::from_ref(&used), true)
        .unwrap();
    assert_eq!(
        app.clone().oneshot(get(&public)).await.unwrap().status(),
        StatusCode::NOT_FOUND,
        "dark"
    );
    let restore = format!("/items/{used}/restore");
    assert_eq!(
        call(&app, "POST", &restore, "admin-nyx", "").await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "POST", &restore, "admin-nyx", "").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.clone().oneshot(get(&public)).await.unwrap().status(),
        StatusCode::OK,
        "back"
    );
    assert_eq!(lib.get(&used).unwrap(), item, "unchanged");
    let log = host.1.lock().unwrap().clone();
    assert_eq!(
        log,
        [
            format!("admin-nyx media.retire media:{used}"),
            format!("admin-nyx media.restore media:{used}")
        ]
    );
}
