#![cfg(feature = "mail")]
//! W1-08: the Postmark token's vault probe. "Test this key" makes one free, replayed GET
//! to Postmark `/server` and reports `ok:true` on a 2xx without echoing the provider body;
//! a secret with no probe is 404. The call needs a stepped-up session, CSRF and RBAC.

use crate::rig;

use lilith_egress::replay::fixture_path;
use lilith_plugin_mail::send::{HOST, TOKEN_SECRET};
use rig::rig;

/// Record a `GET https://<HOST>/server` reply in the rig's replay fixtures dir.
fn fixture(dir: &std::path::Path, status: &str, body: &str) {
    let fx = dir.join("fixtures");
    std::fs::create_dir_all(&fx).unwrap();
    let url = format!("https://{HOST}/server");
    let path = fixture_path(&fx, "GET", &url);
    std::fs::write(
        &path,
        format!("status {status}\ncontent-type: application/json\n\n{body}"),
    )
    .unwrap();
}

#[tokio::test]
async fn test_key_probes_postmark_through_egress_replay() {
    let r = rig();
    r.booted
        .vault
        .put(TOKEN_SECRET, b"pm-fake-token-7c2d40")
        .unwrap();
    fixture(
        r.dir.path(),
        "200",
        r#"{"Name":"Nocturne","ApiTokens":["x"]}"#,
    );
    let me = r.step_up(&r.owner());
    let url = format!("/admin/api/vault/test/{TOKEN_SECRET}");
    let (code, _res, body) = r.call("POST", &url, Some(&me), true, None).await;
    assert_eq!(code, 200, "{body}");
    assert_eq!(
        body,
        format!(r#"{{"name":"{TOKEN_SECRET}","ok":true,"status":200}}"#)
    );
    assert!(
        !body.contains("Nocturne"),
        "the provider body is never echoed"
    );
}

#[tokio::test]
async fn a_secret_without_a_probe_is_404() {
    let r = rig();
    let me = r.step_up(&r.owner());
    let (code, _res, body) = r
        .call(
            "POST",
            "/admin/api/vault/test/no_such_secret",
            Some(&me),
            true,
            None,
        )
        .await;
    assert_eq!(code, 404, "{body}");
    assert!(body.contains("no_probe"), "{body}");
}
