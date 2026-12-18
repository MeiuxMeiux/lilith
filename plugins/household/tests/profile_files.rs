//! Private profile files (DD-36): no consent no kid photo, never publicly addressable,
//! every open and read logged, links expire.

mod common;

use common::files::{kid, raw, upload, PDF};
use common::web::{call, PNG};
use common::{rig, NOW};
#[tokio::test]
async fn no_consent_no_kid_photo() {
    let r = rig();
    let app = r.app();
    let id = kid(&r);
    let p = format!("/api/admin/profiles/kid/{id}");
    let (s, v) = upload(&app, &p, "staff", "photo", PNG).await;
    assert_eq!(
        (s.as_u16(), v["error"].as_str()),
        (409, Some("consent_required"))
    );
    assert_eq!(r.objects(), 0, "nothing stored without consent");
    assert_eq!(upload(&app, &p, "staff", "photo", PDF).await.0, 415);
    assert_eq!(upload(&app, &p, "staff", "doc", PDF).await.0, 200);
    assert_eq!(
        upload(&app, &p, "staff", "doc", b"MZ not a doc").await.0,
        415
    );
    assert_eq!(upload(&app, &p, "ada", "doc", PDF).await.0, 403);

    r.h.kid_photo("ada", &id, true, PNG).unwrap();
    let (s, f) = upload(&app, &p, "staff", "photo", PNG).await;
    assert_eq!(s, 200, "{f}");
    assert_eq!(
        (f["name"].as_str(), f["kind"].as_str(), f["by"].as_str()),
        (Some("wren.png"), Some("photo"), Some("staff Nocturne"))
    );
    let (_, v) = call(&app, "GET", &p, "staff", b"").await;
    assert_eq!(v["consent_photo"], true);
    assert_eq!(v["files"].as_array().unwrap().len(), 2);
    assert!(
        !v.to_string().contains("household-file"),
        "object keys never leave the server"
    );
}

#[tokio::test]
async fn files_are_private_links_expire_and_each_read_is_logged() {
    let r = rig();
    let app = r.app();
    kid(&r);
    let p = "/api/admin/profiles/guardian/ada";
    let (_, f) = upload(&app, p, "staff", "id", PNG).await;
    let fid = f["id"].as_str().unwrap().to_string();
    let bare = format!("/api/admin/files/{fid}/raw");
    assert_eq!(raw(&app, &bare, "staff").await.0, 404, "no link, no bytes");

    let (s, o) = call(
        &app,
        "POST",
        &format!("{p}/files/{fid}/open"),
        "staff",
        b"{}",
    )
    .await;
    assert_eq!(s, 200, "{o}");
    let url = o["url"].as_str().unwrap();
    assert!(url.starts_with(&format!("/p/household{bare}?exp=")));
    let uri = url.strip_prefix("/p/household").unwrap();
    assert_eq!(
        raw(&app, uri, "").await.0,
        401,
        "a link alone is not enough"
    );
    assert_eq!(raw(&app, uri, "ada").await.0, 403);
    let (s, bytes, cc) = raw(&app, uri, "staff").await;
    assert_eq!(
        (s.as_u16(), bytes.as_slice(), cc.as_str()),
        (200, PNG, "no-store")
    );
    let last = if uri.ends_with('0') { '1' } else { '0' };
    let forged = format!("{}{last}", &uri[..uri.len() - 1]);
    assert_eq!(raw(&app, &forged, "staff").await.0, 404);
    r.set(NOW + 61_000);
    assert_eq!(raw(&app, uri, "staff").await.0, 404, "links expire");

    let log = r.log();
    let opens = log
        .iter()
        .filter(|e| e.2 == "file.open" && e.1 == "ada" && e.4 == fid)
        .count();
    let reads = log
        .iter()
        .filter(|e| e.2 == "file.read" && e.3 == "view" && e.4 == fid)
        .count();
    assert_eq!((opens, reads), (1, 1));
    let other = format!("/api/admin/profiles/kid/{}/files/{fid}/open", kid(&r));
    assert_eq!(call(&app, "POST", &other, "staff", b"{}").await.0, 404);
}
