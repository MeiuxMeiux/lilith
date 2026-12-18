//! SEC1-U5: pack install and uninstall each append one audit-chain row (actor, pack id,
//! version, digest; never file bytes) in the same write tx; a refused install writes none.
use crate::rig;
use axum::body::Body;
use axum::http::Request;
use lilith_kernel::audit::{verify, Verdict};
use rig::*;

const FIXTURE: &[u8] =
    include_bytes!("../../../crates/lilith-kernel/tests/fixtures/nocturne-skin.zip");

async fn upload(r: &Rig, w: &Who, bytes: &[u8]) -> serde_json::Value {
    let req = Request::builder()
        .method("POST")
        .uri("/admin/api/packs")
        .header("cookie", w.cookie())
        .header("x-csrf-token", &w.issued.csrf)
        .header("content-type", "application/zip")
        .body(Body::from(bytes.to_vec()))
        .unwrap();
    let (code, _, body) = r.send(req).await;
    assert_eq!(code, 200, "{body}");
    parse(&body)
}

type Rows = Vec<(String, String, String, String)>;

fn pack_rows(r: &Rig) -> Rows {
    let q = "SELECT actor, action, target, data FROM audit_log
             WHERE action LIKE 'pack.%' ORDER BY seq";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

fn intact(r: &Rig) {
    let v = verify(&r.booted.state.store).unwrap();
    assert!(matches!(v, Verdict::Intact { .. }), "{v:?}");
}

#[tokio::test]
async fn install_then_uninstall_writes_two_chained_rows() {
    let r = rig();
    let s = r.step_up(&r.owner());
    let v = upload(&r, &s, FIXTURE).await;
    let row = &v["installed"];
    let id = row["id"].as_str().expect("installed").to_string();
    let digest = row["digest"].as_str().unwrap().to_string();
    // Re-installing the active digest is a no-op: no second row.
    upload(&r, &s, FIXTURE).await;
    assert_eq!(pack_rows(&r).len(), 1);
    let url = format!("/admin/api/packs/{id}");
    let (code, _, body) = r.call("DELETE", &url, Some(&s), true, None).await;
    assert_eq!(code, 200, "{body}");
    let rows = pack_rows(&r);
    let acts: Vec<&str> = rows.iter().map(|x| x.1.as_str()).collect();
    assert_eq!(acts, ["pack.install", "pack.uninstall"]);
    for (actor, _, target, data) in &rows {
        assert_eq!(actor, &s.user.to_string());
        assert_eq!(target, &id);
        let d: serde_json::Value = serde_json::from_str(data).unwrap();
        assert_eq!(d["digest"], digest.as_str(), "{data}");
        assert_eq!(d["version"], row["version"], "{data}");
        assert!(data.len() < 300, "metadata only, no file bytes: {data}");
    }
    intact(&r);
    // Unknown id: 404, no row.
    let (code, _, _) = r.call("DELETE", &url, Some(&s), true, None).await;
    assert_eq!(code, 404);
    assert_eq!(pack_rows(&r).len(), 2);
}

#[tokio::test]
async fn refused_install_writes_no_row() {
    let r = rig();
    let s = r.step_up(&r.owner());
    let v = upload(&r, &s, b"not a zip").await;
    assert_eq!(v["rejected"]["reason"], "zip", "{v}");
    assert!(pack_rows(&r).is_empty());
    intact(&r);
}
