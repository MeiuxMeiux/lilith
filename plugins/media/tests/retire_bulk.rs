//! Bulk retire (card A2-08): only unused items retire, in-use ones come back with the
//! page names, unknown ids are listed; media.manage only; one audit row per item.
use axum::http::StatusCode;
use serde_json::json;

use super::retire_kit::{call, rig};

#[tokio::test(flavor = "current_thread")]
async fn bulk_retires_only_unused() {
    let (lib, _d, host, app, [used, free, spare]) = rig("retire_bulk");
    let gone = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
    let ids = json!({ "ids": [used, free, spare, gone] }).to_string();
    assert_eq!(
        call(&app, "POST", "/retire", "editor-luna", &ids).await.0,
        StatusCode::FORBIDDEN
    );
    let empty = call(&app, "POST", "/retire", "admin-nyx", r#"{"ids":[]}"#)
        .await
        .0;
    assert_eq!(empty, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        call(&app, "POST", "/retire", "admin-nyx", "nope").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let (st, r) = call(&app, "POST", "/retire", "admin-nyx", &ids).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(r["retired"], json!([free, spare]));
    assert_eq!(
        r["in_use"],
        json!([{ "id": used, "pages": ["Page nocturne-home"] }])
    );
    assert_eq!(r["missing"], json!([gone]));
    let live: Vec<_> = lib.list().unwrap().into_iter().map(|i| i.id).collect();
    assert_eq!(live, [used]);
    let log = host.1.lock().unwrap().clone();
    let want = [
        format!("admin-nyx media.retire media:{free}"),
        format!("admin-nyx media.retire media:{spare}"),
    ];
    assert_eq!(log, want);
}
