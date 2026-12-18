//! The admin panel contract: drafts, publish behind a fresh step-up, the docs list.

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::web::{call, Fake};
use lilith_plugin_waivers::WaiversPlugin;
use lilith_sdk::Plugin;

#[tokio::test]
async fn drafts_publish_behind_step_up_and_list_in_panel_shape() {
    let r = common::rig();
    let app = WaiversPlugin::new(r.w.clone(), Arc::new(Fake))
        .routes()
        .unwrap();
    let doc = r#"{"slug":"night-run","title":"Nocturne night run"}"#;
    let id = call(&app, "POST", "/api/docs", "admin", doc).await.1["id"]
        .as_str()
        .unwrap()
        .to_string();
    let base = format!("/api/admin/docs/{id}/versions");
    let d = r#"{"body_md":"Nocturne runs are after dark.","season_end":"2027-03-31"}"#;
    assert_eq!(
        call(&app, "POST", &base, "ada", d).await.0,
        StatusCode::FORBIDDEN
    );
    let (code, dr) = call(&app, "POST", &base, "admin", d).await;
    assert_eq!(dr["n"], 1, "{code} {dr}");
    let bad = r#"{"body_md":"x","season_end":"2027-02-30"}"#;
    assert_eq!(
        call(&app, "POST", &base, "admin", bad).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (_, list) = call(&app, "GET", "/api/admin/docs", "admin", "").await;
    let v = &list["docs"][0]["versions"][0];
    assert_eq!(
        (v["n"].as_i64(), v["season_end"].as_str()),
        (Some(1), Some("2027-03-31"))
    );
    assert!(v["published_at"].is_null(), "a draft is not live: {v}");
    assert_eq!(
        call(&app, "GET", "/api/docs/night-run", "", "").await.0,
        StatusCode::NOT_FOUND
    );
    let publ = format!("{base}/1/publish");
    let (code, e) = call(&app, "POST", &publ, "admin+stale", "{}").await;
    assert_eq!(
        (code, e["error"].as_str()),
        (StatusCode::FORBIDDEN, Some("step_up"))
    );
    assert_eq!(
        call(&app, "POST", &publ, "admin", "{}").await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "POST", &publ, "admin", "{}").await.0,
        StatusCode::CONFLICT
    );
    let (_, list) = call(&app, "GET", "/api/admin/docs", "admin", "").await;
    assert!(list["docs"][0]["versions"][0]["published_at"]
        .as_str()
        .is_some_and(|s| s.ends_with('Z')));
    // Drafts 2 and 3; publishing 3 leaves 2 behind it for good.
    let d2 = r#"{"body_md":"Nocturne v2","valid_days":30}"#;
    call(&app, "POST", &base, "admin", d2).await;
    assert_eq!(call(&app, "POST", &base, "admin", d2).await.1["n"], 3);
    assert_eq!(
        call(&app, "POST", &format!("{base}/3/publish"), "admin", "{}")
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "POST", &format!("{base}/2/publish"), "admin", "{}")
            .await
            .0,
        StatusCode::CONFLICT
    );
    // The old direct publish route asks for the step-up too.
    let v = r#"{"body_md":"Nocturne v4","valid_days":30}"#;
    let (code, _) = call(
        &app,
        "POST",
        "/api/docs/night-run/versions",
        "admin+stale",
        v,
    )
    .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(
        r.actions()
            .iter()
            .filter(|a| *a == "waivers.publish")
            .count(),
        2
    );
}
