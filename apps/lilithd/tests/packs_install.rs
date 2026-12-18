//! W1-10b: /admin/api/packs installs through the kernel Installer. A stepped-up owner
//! installs the committed Nocturne skin pack; junk is rejected with the panel's reason
//! code; uninstall restores (nothing) and never deletes files.
use crate::rig;
use axum::body::Body;
use axum::http::Request;
use rig::*;

const FIXTURE: &[u8] =
    include_bytes!("../../../crates/lilith-kernel/tests/fixtures/nocturne-skin.zip");

async fn upload(r: &Rig, w: &Who, bytes: &[u8]) -> (u16, serde_json::Value) {
    let req = Request::builder()
        .method("POST")
        .uri("/admin/api/packs")
        .header("cookie", w.cookie())
        .header("x-csrf-token", &w.issued.csrf)
        .header("content-type", "application/zip")
        .body(Body::from(bytes.to_vec()))
        .unwrap();
    let (code, _, body) = r.send(req).await;
    (code, parse(&body))
}

#[tokio::test]
async fn owner_installs_lists_and_uninstalls_a_skin_pack() {
    let r = rig();
    let o = r.owner();
    assert_eq!(upload(&r, &o, FIXTURE).await.0, 401, "step-up first");
    let s = r.step_up(&o);
    let (code, v) = upload(&r, &s, FIXTURE).await;
    assert_eq!(code, 200, "{v}");
    let row = &v["installed"];
    assert_eq!(
        (row["kind"].as_str(), row["state"].as_str()),
        (Some("skin"), Some("active")),
        "{v}"
    );
    assert!(row.get("dir").is_none(), "no server path in the row: {v}");
    let id = row["id"].as_str().unwrap().to_string();
    let (code, _, body) = r
        .call("GET", "/admin/api/packs", Some(&s), false, None)
        .await;
    assert_eq!(code, 200);
    assert_eq!(parse(&body)["packs"][0]["id"], id.as_str());
    let (code, v) = upload(&r, &s, b"not a zip").await;
    assert_eq!(
        (code, v["rejected"]["reason"].as_str()),
        (200, Some("zip")),
        "{v}"
    );
    let url = format!("/admin/api/packs/{id}");
    let (code, _, body) = r.call("DELETE", &url, Some(&s), true, None).await;
    assert_eq!(
        (code, parse(&body)["restored"].is_null()),
        (200, true),
        "{body}"
    );
    let (code, _, _) = r.call("DELETE", &url, Some(&s), true, None).await;
    assert_eq!(code, 404);
    let (_, _, body) = r
        .call("GET", "/admin/api/packs", Some(&s), false, None)
        .await;
    assert_eq!(parse(&body)["packs"].as_array().map(Vec::len), Some(0));
    let kept = r.dir.path().join("data/packs").join(&id);
    assert!(
        std::fs::read_dir(&kept).unwrap().next().is_some(),
        "files stay on disk"
    );
}
