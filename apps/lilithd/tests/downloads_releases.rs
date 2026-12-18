//! BETA-REL-01a updater-feed releases in the database: publish needs settings.edit, CSRF
//! and step-up, refuses agent tokens, needs configured release keys (none = 409 and no DB
//! feed) and a signature that verifies against them. The page renders only a verified
//! manifest (SECURITY-REVIEW-2 D1).

mod releases_fx;
use crate::rig;

use releases_fx::*;
use rig::{parse, rig};

#[tokio::test]
async fn publish_is_gated_and_checked() {
    let r = rig();
    keys(&r, &format!("# Nocturne release key\n{PUB}\n"));
    let owner = r.owner();
    let editor = r.editor(&owner);
    let ok = body("v1.0.0");
    let ok = Some(ok.as_str());
    assert_eq!(r.call("POST", URL, None, false, ok).await.0, 401);
    assert_eq!(
        r.call("POST", URL, Some(&owner), true, ok).await.0,
        401,
        "step-up"
    );
    let up = r.step_up(&owner);
    assert_eq!(
        r.call("POST", URL, Some(&up), false, ok).await.0,
        403,
        "CSRF"
    );
    let ed = r.step_up(&editor);
    assert_eq!(r.call("POST", URL, Some(&ed), true, ok).await.0, 403);
    let other = "/admin/api/downloads/releases/nightly";
    assert_eq!(r.call("POST", other, Some(&up), true, ok).await.0, 404);
    let beta = "/admin/api/downloads/releases/beta";
    let (code, _, b) = r.call("POST", beta, Some(&up), true, ok).await;
    assert_eq!(
        (code, parse(&b)["error"].as_str()),
        (422, Some("channel_mismatch"))
    );
    for (bad, why) in [
        (signed("v1.1.0", sig("v1.0.0")), "signature"),
        (signed("v1.0.0", ""), "signature"),
        (signed("v1.0.0", "c2ln"), "signature"),
    ] {
        let (code, _, b) = r.call("POST", URL, Some(&up), true, Some(&bad)).await;
        assert_eq!(
            (code, parse(&b)["error"].as_str()),
            (422, Some(why)),
            "{bad}"
        );
    }
    let (code, _, b) = r.call("POST", URL, Some(&up), true, ok).await;
    assert_eq!(code, 200, "{b}");
    assert_eq!(parse(&b)["version"], "v1.0.0");
    let (code, _, b) = r.call("GET", URL, Some(&editor), false, None).await;
    assert_eq!(code, 403, "{b}");
}

#[tokio::test]
async fn agent_tokens_cannot_publish_or_roll_back() {
    let r = rig();
    keys(&r, PUB);
    let up = r.step_up(&r.owner());
    let b = body("v1.0.0");
    for (url, payload) in [
        (URL.to_string(), b.as_str()),
        (format!("{URL}/rollback"), "{}"),
    ] {
        let req = axum::http::Request::builder()
            .method("POST")
            .uri(&url)
            .header("cookie", up.cookie())
            .header("x-csrf-token", &up.issued.csrf)
            .header("authorization", "Bearer lia_x")
            .header("content-type", "application/json")
            .body(axum::body::Body::from(payload.to_string()))
            .unwrap();
        let (code, _, _) = r.send(req).await;
        assert_eq!(code, 403, "{url}");
    }
}

#[tokio::test]
async fn no_release_keys_means_no_publish_and_no_db_feed() {
    let r = rig();
    let up = r.step_up(&r.owner());
    let on = Some(r#"{"rollout":true}"#);
    r.call("PUT", "/admin/api/downloads", Some(&up), true, on)
        .await;
    let b = body("v1.0.0");
    let (code, _, e) = r.call("POST", URL, Some(&up), true, Some(&b)).await;
    assert_eq!(
        (code, parse(&e)["error"].as_str()),
        (409, Some("no_release_keys"))
    );
    keys(&r, PUB);
    assert_eq!(r.call("POST", URL, Some(&up), true, Some(&b)).await.0, 200);
    assert_eq!(served(&r).await, manifest("v1.0.0"));
    keys(&r, &format!("{PUB}\nnot-a-key\n"));
    let (code, _, _) = r
        .call("GET", "/downloads/stable/manifest.json", None, false, None)
        .await;
    assert_eq!(code, 404, "a bad keys file = no keys = the DB feed is off");
    assert_eq!(r.call("POST", URL, Some(&up), true, Some(&b)).await.0, 409);
}

#[tokio::test]
async fn page_renders_only_a_verified_manifest() {
    let r = rig();
    keys(&r, PUB);
    let up = r.step_up(&r.owner());
    let on = Some(r#"{"rollout":true}"#);
    r.call("PUT", "/admin/api/downloads", Some(&up), true, on)
        .await;
    let dir = r.booted.state.data.join("downloads/stable");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), manifest("v1.2.0")).unwrap();
    for (s, shown) in [
        (sig("v1.2.0"), true),
        (sig("v1.1.0"), false),
        ("c2ln", false),
    ] {
        std::fs::write(dir.join("manifest.json.sig"), format!("{s}\n")).unwrap();
        let (_, _, html) = r.call("GET", "/downloads", None, false, None).await;
        assert_eq!(html.contains("v1.2.0 on stable"), shown, "{s}: {html}");
        assert_eq!(html.contains("No release is published"), !shown, "{html}");
    }
}
