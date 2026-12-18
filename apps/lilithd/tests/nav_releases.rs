//! BETA-REL-01c: the releases panel (`li-releases`, perm `releases.manage`) is in the nav only
//! while the plugin is enabled and only for a user holding `releases.manage`, read live.
#![cfg(feature = "releases")]

mod releases_kit;
use crate::rig;

use releases_kit::user;
use rig::{parse, Rig, Who};

/// (status, the releases panel as (tag, perm) if listed) for `who`.
async fn panel(r: &Rig, who: &Who) -> (u16, Option<(String, String)>) {
    let (code, _, body) = r
        .call("GET", "/admin/api/nav", Some(who), false, None)
        .await;
    let v = parse(&body);
    let s = |p: &serde_json::Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    let hit = v["panels"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["plugin"] == "releases")
        .map(|p| (s(p, "tag"), s(p, "perm")));
    (code, hit)
}

#[tokio::test]
async fn releases_panel_needs_enabled_plugin_and_releases_manage() {
    let (r, owner) = releases_kit::rig();
    let admin = user(&r, &owner, "admin");
    let want = Some(("li-releases".to_string(), "releases.manage".to_string()));
    for who in [&owner, &admin] {
        assert_eq!(panel(&r, who).await, (200, want.clone()));
    }
    for role in ["moderator", "support", "member", "editor"] {
        let w = user(&r, &owner, role);
        let (code, hit) = panel(&r, &w).await;
        assert_eq!(hit, None, "{role} ({code}) lacks releases.manage");
    }
    r.booted.state.plugins.disable("releases").unwrap();
    let admin = r.who(admin.user);
    assert_eq!(
        panel(&r, &admin).await,
        (200, None),
        "plugin off = no panel"
    );
}
