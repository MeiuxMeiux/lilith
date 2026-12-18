//! BETA-REL-01d releases end to end on the booted app (feature `releases`): owner publishes
//! two fixtures from the inbox (step-up), mints a beta code; an anonymous visitor sees the
//! locked page, unlocks (Anansi-guarded POST), downloads bytes matching sha256; wrong,
//! expired and revoked grants are refused; point back serves the previous manifest only;
//! the audit chain verifies after. Temp data dir, no bucket, no network.
#![cfg(feature = "releases")]

mod releases_kit;
use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilith_kernel::audit::{verify, Verdict};
use releases_kit::{call, drop_in, post, release, rig};
use serde_json::json;
use sha2::{Digest, Sha256};

const ONE: &[u8] = b"nocturne beta one: fixture artifact";
const TWO: &[u8] = b"nocturne beta two: fixture artifact, newer";

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// Anonymous POST /p/releases/unlock from one client: (status, page).
async fn unlock(r: &rig::Rig, code: &str) -> (u16, String) {
    let mut req = Request::builder()
        .method("POST")
        .uri("/p/releases/unlock")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(format!("code={code}")))
        .unwrap();
    let peer: SocketAddr = "198.51.100.20:40000".parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(peer));
    let (code, _, body) = r.send(req).await;
    (code, body)
}

/// The `/p/releases/dl/<grant>/<sha>` links on an unlocked page.
fn links(page: &str) -> Vec<String> {
    page.split("href=\"")
        .skip(1)
        .filter_map(|s| s.split('"').next())
        .filter(|h| h.starts_with("/p/releases/dl/"))
        .map(str::to_string)
        .collect()
}

/// Anonymous GET: (status, body).
async fn get(r: &rig::Rig, url: &str) -> (u16, String) {
    let (code, _, body) = r.call("GET", url, None, false, None).await;
    (code, body)
}

#[tokio::test]
async fn publish_unlock_download_point_back_audited() {
    let (r, owner) = rig();
    drop_in(&r, "one.AppImage", ONE);
    drop_in(&r, "two.AppImage", TWO);
    let (code, one) = post(
        &r,
        "publish",
        &owner,
        Some(release("v0.1.0", "one.AppImage")),
    )
    .await;
    assert_eq!(code, 200, "{one}");
    let (code, two) = post(
        &r,
        "publish",
        &owner,
        Some(release("v0.2.0", "two.AppImage")),
    )
    .await;
    assert_eq!(code, 200, "{two}");
    let (code, minted) = post(&r, "codes", &owner, Some(json!({ "label": "tester" }))).await;
    assert_eq!(code, 200, "{minted}");
    let beta = minted["code"].as_str().unwrap().to_string();

    let (code, locked) = get(&r, "/p/releases").await;
    assert_eq!(code, 200);
    assert!(
        links(&locked).is_empty(),
        "locked page has no download links"
    );
    assert_eq!(unlock(&r, "WRONG-CODE").await.0, 403, "bad code refused");

    let (code, page) = unlock(&r, &beta).await;
    assert_eq!(code, 200, "{page}");
    let dl = links(&page);
    assert_eq!(dl.len(), 1, "{page}");
    assert!(dl[0].ends_with(&sha(TWO)), "current is v0.2.0");
    let (code, bytes) = get(&r, &dl[0]).await;
    assert_eq!(code, 200);
    assert_eq!(sha(bytes.as_bytes()), sha(TWO), "bytes match sha256");
    let grant = dl[0].split('/').nth(4).unwrap().to_string();

    let wrong = format!("/p/releases/dl/{}/{}", "ab".repeat(24), sha(TWO));
    assert_eq!(get(&r, &wrong).await.0, 404, "unknown grant refused");
    let unserved = format!("/p/releases/dl/{grant}/{}", sha(ONE));
    assert_eq!(
        get(&r, &unserved).await.0,
        404,
        "not-current artifact refused"
    );

    let back = json!({ "channel": "beta", "id": one["id"] });
    let (code, v) = post(&r, "point", &owner, Some(back)).await;
    assert_eq!((code, v["version"].as_str()), (200, Some("v0.1.0")));
    let (_, p) = get(&r, "/p/releases").await;
    assert!(
        p.contains("v0.1.0") && !p.contains("v0.2.0"),
        "previous manifest served"
    );
    let (code, bytes) = get(&r, &unserved).await;
    assert_eq!(code, 200, "previous artifact now served");
    assert_eq!(sha(bytes.as_bytes()), sha(ONE));
    assert_eq!(get(&r, &dl[0]).await.0, 404, "v0.2.0 no longer served");

    let st = &r.booted.state;
    let expire = "UPDATE releases_grants SET expires_at = 0";
    st.store
        .write(|c| c.execute(expire, []).map(|_| ()))
        .unwrap();
    assert_eq!(get(&r, &unserved).await.0, 404, "expired grant refused");

    let (_, fresh) = unlock(&r, &beta).await;
    let link = links(&fresh).pop().expect("fresh grant link");
    assert_eq!(get(&r, &link).await.0, 200);
    let fp = minted["fingerprint"].as_str().unwrap();
    let rev = format!("/admin/api/releases/codes/{fp}/revoke");
    assert_eq!(call(&r, "POST", &rev, &owner, None).await.1["revoked"], 1);
    assert_eq!(get(&r, &link).await.0, 404, "revoked code's grant refused");
    assert_eq!(unlock(&r, &beta).await.0, 403, "revoked code refused");

    let v = verify(&st.store).unwrap();
    assert!(matches!(v, Verdict::Intact { .. }), "{v:?}");
}
