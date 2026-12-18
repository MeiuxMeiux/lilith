//! REL-20: the downloads page from the signed release: per file a signature link, how to
//! verify (the public keys are served beside it), and the previous version kept for
//! rollback, which follows the rollback log. Nothing extra while the switch is off.

mod releases_fx;
use crate::rig;

use releases_fx::*;
use rig::rig;

async fn page(r: &rig::Rig) -> String {
    r.call("GET", "/downloads", None, false, None).await.2
}

#[tokio::test]
async fn page_lists_sig_verify_and_previous_version() {
    let r = rig();
    keys(&r, PUB);
    let up = r.step_up(&r.owner());
    let keys_url = "/downloads/release-keys.pub";
    assert_eq!(
        r.call("GET", keys_url, None, false, None).await.0,
        404,
        "off"
    );
    let on = Some(r#"{"rollout":true}"#);
    let put = r
        .call("PUT", "/admin/api/downloads", Some(&up), true, on)
        .await;
    assert_eq!(put.0, 200);
    for v in ["v1.0.0", "v1.1.0"] {
        let b = body(v);
        assert_eq!(r.call("POST", URL, Some(&up), true, Some(&b)).await.0, 200);
    }
    let html = page(&r).await;
    assert!(html.contains("v1.1.0 on stable"), "{html}");
    let sig_link = "href=\"https://dl.nocturne.example/v1.1.0.AppImage.sig\"";
    assert!(html.contains(sig_link), "{html}");
    assert!(
        html.contains("How to verify") && html.contains(keys_url),
        "{html}"
    );
    assert!(html.contains("v1.0.0, kept for rollback"), "{html}");
    assert!(
        html.contains("dl.nocturne.example/v1.0.0.AppImage\""),
        "{html}"
    );
    let (code, _, served) = r.call("GET", keys_url, None, false, None).await;
    assert_eq!((code, served.trim()), (200, PUB));

    // After a rollback to v1.0.0 there is nothing older to offer.
    let back = format!("{URL}/rollback");
    assert_eq!(
        r.call("POST", &back, Some(&up), true, Some("{}")).await.0,
        200
    );
    let html = page(&r).await;
    assert!(html.contains("v1.0.0 on stable"), "{html}");
    assert!(!html.contains("Previous version"), "{html}");

    // A forged earlier publish (signed for another version) is never listed.
    let r2 = rig();
    keys(&r2, PUB);
    let up2 = r2.step_up(&r2.owner());
    r2.call("PUT", "/admin/api/downloads", Some(&up2), true, on)
        .await;
    let forged = serde_json::json!({"of": 1, "version": "v1.0.0",
        "manifest": manifest("v1.0.0"), "sig": sig("v1.1.0")});
    let q = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by) \
             VALUES ('core.releases.stable', 1, ?1, 0, 'test')";
    let st = &r2.booted.state;
    st.store
        .write(|c| c.execute(q, [forged.to_string()]))
        .unwrap();
    let b = body("v1.2.0");
    assert_eq!(
        r2.call("POST", URL, Some(&up2), true, Some(&b)).await.0,
        200
    );
    let html = page(&r2).await;
    assert!(html.contains("v1.2.0 on stable"), "{html}");
    assert!(!html.contains("Previous version"), "{html}");
}
