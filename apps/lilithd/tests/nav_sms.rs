//! W6-07e: the sms setup panel (`li-sms-setup`, perm `sms.manage`) is in the nav only
//! while the plugin is enabled and only for a user holding `sms.manage`, read live.
#![cfg(feature = "sms")]

use crate::rig;
use crate::sms_kit;

use rig::{parse, Rig, Who};
use sms_kit::member;

/// (status, the sms panel as (tag, perm) if listed) for `who`.
async fn sms_panel(r: &Rig, who: &Who) -> (u16, Option<(String, String)>) {
    let (code, _, body) = r
        .call("GET", "/admin/api/nav", Some(who), false, None)
        .await;
    let v = parse(&body);
    let s = |p: &serde_json::Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    let hit = v["panels"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["plugin"] == "sms")
        .map(|p| (s(p, "tag"), s(p, "perm")));
    (code, hit)
}

#[tokio::test]
async fn sms_panel_needs_enabled_plugin_and_sms_manage() {
    let r = rig::rig();
    let owner = r.owner();
    let admin = member(&r, &owner, "Nocturne Admin", "admin");
    assert_eq!(
        sms_panel(&r, &admin).await,
        (200, None),
        "disabled = no panel"
    );

    // Enabling adds the plugin's default role grants: a privilege change, so the server
    // rotates the session on the next request (SEC-A1). Re-mint as a browser would
    // after following the rotated Set-Cookie; the old cookies are dead by design.
    r.booted.state.plugins.enable("sms").unwrap();
    let (owner, admin) = (r.who(owner.user), r.who(admin.user));
    let want = Some(("li-sms-setup".to_string(), "sms.manage".to_string()));
    for who in [&owner, &admin] {
        assert_eq!(sms_panel(&r, who).await, (200, want.clone()));
    }
    for role in ["moderator", "support", "member", "editor"] {
        let w = member(&r, &owner, &format!("Nocturne {role}"), role);
        let (code, hit) = sms_panel(&r, &w).await;
        assert_eq!(hit, None, "{role} ({code}) lacks sms.manage");
    }

    r.booted.state.plugins.disable("sms").unwrap();
    assert_eq!(sms_panel(&r, &admin).await, (200, None), "disabled again");
}
