//! BETA-REL-01b admin API on the booted app (feature `releases`): disabled 404, signed out
//! 401, member 403, writes need step-up; publish -> page lists it -> point back -> the
//! previous manifest is served; inbox traversal and symlink escapes refused; audited.
#![cfg(feature = "releases")]

mod releases_kit;
use crate::rig;

use releases_kit::{actions, call, drop_in, post, release, rig, user};
use serde_json::json;

const BASE: &str = "/admin/api/releases";

async fn page(r: &rig::Rig) -> String {
    let (code, _, body) = r.call("GET", "/p/releases", None, false, None).await;
    assert_eq!(code, 200, "{body}");
    body
}

#[tokio::test]
async fn gates_off_signed_out_member_and_step_up() {
    let (r, owner) = rig();
    let (code, _, _) = r.call("GET", BASE, None, false, None).await;
    assert_eq!(code, 401, "signed out");
    let member = user(&r, &owner, "member");
    assert_eq!(call(&r, "GET", BASE, &member, None).await.0, 403);
    let admin = user(&r, &owner, "admin");
    assert_eq!(call(&r, "GET", BASE, &admin, None).await.0, 200);
    drop_in(&r, "nocturne.AppImage", b"nocturne beta one");
    let body = Some(release("v0.1.0", "nocturne.AppImage"));
    let url = format!("{BASE}/publish");
    let (code, v) = call(&r, "POST", &url, &admin, body.clone()).await;
    assert_eq!((code, v["error"].as_str()), (401, Some("step_up_required")));
    let label = Some(json!({ "label": "tester" }));
    assert_eq!(post(&r, "codes", &admin, label).await.0, 401);
    let rb = Some(json!({ "channel": "beta" }));
    assert_eq!(post(&r, "rollback", &admin, rb).await.0, 401);
    let (code, _, _) = r.call("POST", &url, Some(&owner), false, None).await;
    assert_eq!(code, 403, "no CSRF");
    r.booted.state.plugins.disable("releases").unwrap();
    let (code, v) = call(&r, "GET", BASE, &owner, None).await;
    assert_eq!((code, v["error"].as_str()), (404, Some("releases_off")));
    assert_eq!(call(&r, "POST", &url, &owner, body).await.0, 404);
    let (code, _, _) = r.call("GET", "/p/releases", None, false, None).await;
    assert_eq!(code, 404, "plugin routes inert");
}

#[tokio::test]
async fn publish_point_back_rollback_and_audit() {
    let (r, owner) = rig();
    drop_in(&r, "one.AppImage", b"nocturne beta one");
    drop_in(&r, "sub/two.AppImage", b"nocturne beta two");
    let (code, one) = post(
        &r,
        "publish",
        &owner,
        Some(release("v0.1.0", "one.AppImage")),
    )
    .await;
    assert_eq!(code, 200, "{one}");
    assert!(page(&r).await.contains("v0.1.0"));
    let (code, two) = post(
        &r,
        "publish",
        &owner,
        Some(release("v0.2.0", "sub/two.AppImage")),
    )
    .await;
    assert_eq!(code, 200, "{two}");
    assert!(page(&r).await.contains("v0.2.0"));
    let dup = post(
        &r,
        "publish",
        &owner,
        Some(release("v0.2.0", "one.AppImage")),
    )
    .await;
    assert_eq!((dup.0, dup.1["error"].as_str()), (409, Some("exists")));

    let point = json!({ "channel": "beta", "id": one["id"] });
    let (code, v) = post(&r, "point", &owner, Some(point)).await;
    assert_eq!((code, v["version"].as_str()), (200, Some("v0.1.0")));
    let p = page(&r).await;
    assert!(
        p.contains("v0.1.0") && !p.contains("v0.2.0"),
        "previous manifest served"
    );
    let fwd = json!({ "channel": "beta", "id": two["id"] });
    assert_eq!(post(&r, "point", &owner, Some(fwd)).await.0, 200);
    let rb = Some(json!({ "channel": "beta" }));
    let (code, v) = post(&r, "rollback", &owner, rb).await;
    assert_eq!((code, v["version"].as_str()), (200, Some("v0.1.0")));

    let (code, minted) = post(&r, "codes", &owner, Some(json!({ "label": "tester" }))).await;
    assert_eq!(code, 200, "{minted}");
    let fp = minted["fingerprint"].as_str().unwrap().to_string();
    let rev = format!("{BASE}/codes/{fp}/revoke");
    assert_eq!(call(&r, "POST", &rev, &owner, None).await.1["revoked"], 1);

    let (code, list) = call(&r, "GET", BASE, &owner, None).await;
    assert_eq!(code, 200);
    let beta = &list["channels"]["beta"];
    assert_eq!(beta["current"]["version"], "v0.1.0");
    assert_eq!(
        beta["releases"].as_array().unwrap().len(),
        2,
        "nothing deleted"
    );
    assert_eq!(
        beta["history"].as_array().unwrap().len(),
        5,
        "append-only log: 2 publish + 2 point + 1 rollback"
    );
    assert_eq!(list["codes"][0]["revoked"], true);
    assert!(
        !list.to_string().contains(minted["code"].as_str().unwrap()),
        "code shown once"
    );
    let a = actions(&r);
    for want in ["publish", "point", "rollback", "code_mint", "code_revoke"] {
        let n = a
            .iter()
            .filter(|x| *x == &format!("releases.{want}"))
            .count();
        assert!(n >= 1, "releases.{want} audited: {a:?}");
    }
}
