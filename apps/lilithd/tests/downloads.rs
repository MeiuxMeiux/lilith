//! W6-02b downloads: the page and the manifest files are dark until an admin flips the
//! rollout switch (off by default); the flip needs settings.edit + CSRF, refuses agent
//! tokens, is append-only and audited; the page is CSP clean (no inline script/style).

use crate::rig;

use rig::{parse, rig};

const MANIFEST: &str = r#"{"channel":"stable","version":"v1.2.0","released":1,"expires":2,
"rollout":100,"notes":"Nocturne <b>fixes</b>","assets":[{"os":"linux","arch":"x86_64",
"url":"https://dl.nocturne.example/nocturne.AppImage","sha256":"abababababababababababababababababababababababababababababababab","size":2097152}]}"#;

fn publish(r: &rig::Rig) {
    let dir = r.booted.state.data.join("downloads/stable");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), MANIFEST).unwrap();
    std::fs::write(dir.join("manifest.json.sig"), "c2ln\n").unwrap();
}

#[tokio::test]
async fn dark_by_default_then_open_after_the_switch() {
    let r = rig();
    publish(&r);
    let (code, _, html) = r.call("GET", "/downloads", None, false, None).await;
    assert_eq!(code, 200);
    assert!(html.contains("not open yet") && !html.contains("v1.2.0"));
    for f in ["manifest.json", "manifest.json.sig"] {
        let (code, _, _) = r
            .call("GET", &format!("/downloads/stable/{f}"), None, false, None)
            .await;
        assert_eq!(code, 404, "{f} must be dark while the switch is off");
    }
    let owner = r.owner();
    let (code, _, b) = r
        .call(
            "PUT",
            "/admin/api/downloads",
            Some(&owner),
            true,
            Some(r#"{"rollout":true}"#),
        )
        .await;
    assert_eq!(code, 200, "{b}");
    let (_, _, html) = r.call("GET", "/downloads", None, false, None).await;
    assert!(
        html.contains("No release is published") && !html.contains("v1.2.0"),
        "an unverified manifest is never rendered (D1): {html}"
    );
    assert!(!html.contains("<script") && !html.contains("<style") && !html.contains("style="));
    let (code, res, body) = r
        .call("GET", "/downloads/stable/manifest.json", None, false, None)
        .await;
    assert_eq!((code, body.as_str()), (200, MANIFEST));
    assert_eq!(res.headers()["content-type"], "application/json");
    let (_, _, b) = r
        .call("GET", "/admin/api/downloads", Some(&owner), false, None)
        .await;
    assert_eq!(parse(&b)["rollout"], true);
}

#[tokio::test]
async fn flip_needs_perm_csrf_and_no_agent_token_and_is_audited() {
    let r = rig();
    let owner = r.owner();
    let editor = r.editor(&owner);
    let on = Some(r#"{"rollout":true}"#);
    assert_eq!(
        r.call("PUT", "/admin/api/downloads", None, false, on)
            .await
            .0,
        401
    );
    assert_eq!(
        r.call("PUT", "/admin/api/downloads", Some(&owner), false, on)
            .await
            .0,
        403,
        "no CSRF"
    );
    assert_eq!(
        r.call("PUT", "/admin/api/downloads", Some(&editor), true, on)
            .await
            .0,
        403
    );
    assert_eq!(
        r.call("GET", "/admin/api/downloads", Some(&editor), false, None)
            .await
            .0,
        403
    );
    assert_eq!(
        r.call("PUT", "/admin/api/downloads", Some(&owner), true, on)
            .await
            .0,
        200
    );
    let off = Some(r#"{"rollout":false}"#);
    assert_eq!(
        r.call("PUT", "/admin/api/downloads", Some(&owner), true, off)
            .await
            .0,
        200
    );
    let st = &r.booted.state;
    let (revs,): (i64,) = st
        .store
        .read(|c| {
            c.one(
                "SELECT COUNT(*) FROM plugin_settings_revs WHERE plugin = 'core.downloads'",
                [],
            )
        })
        .unwrap();
    assert_eq!(revs, 2, "append-only: both flips kept");
    let (audits,): (i64,) = st
        .store
        .read(|c| {
            c.one(
                "SELECT COUNT(*) FROM audit_log WHERE action = 'downloads.rollout'",
                [],
            )
        })
        .unwrap();
    assert_eq!(audits, 2);
}
