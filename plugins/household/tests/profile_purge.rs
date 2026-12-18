//! The season purge clears profile files (DD-36): rows marked, objects deleted, links dead.

mod common;

use common::files::{kid, raw, upload, PDF};
use common::web::call;
use common::{rig, DAY, NOW};

#[tokio::test]
async fn purge_clears_files() {
    let r = rig();
    let app = r.app();
    kid(&r);
    let p = "/api/admin/profiles/guardian/ada";
    let (_, f) = upload(&app, p, "staff", "doc", PDF).await;
    let fid = f["id"].as_str().unwrap().to_string();
    let (_, o) = call(
        &app,
        "POST",
        &format!("{p}/files/{fid}/open"),
        "staff",
        b"{}",
    )
    .await;
    assert_eq!(r.objects(), 1);
    r.h.set_season_end("admin", NOW + DAY).unwrap();
    r.set(NOW + 2 * DAY);
    assert!(r.h.purge("admin").unwrap() >= 1);
    assert_eq!(r.objects(), 0, "the object is deleted");
    let (_, v) = call(&app, "GET", p, "staff", b"").await;
    assert_eq!(v["files"], serde_json::json!([]));
    let uri = o["url"]
        .as_str()
        .unwrap()
        .strip_prefix("/p/household")
        .unwrap();
    assert_eq!(raw(&app, uri, "staff").await.0, 404);
    assert!(r.log().iter().any(|e| e.2 == "file.purge" && e.4 == fid));
}
