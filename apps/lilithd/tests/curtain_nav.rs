//! DS-94: the curtain plugin lists one admin panel, `li-admin-curtain`, behind
//! `curtain.manage` (owner only), while enabled. The panel drives the existing
//! `/p/curtain/admin` API; this test never flips the switch.
#![cfg(feature = "curtain")]

use crate::rig;

use rig::{parse, Rig, Who};

/// The curtain panel as (tag, perm), if the nav lists it for `who`.
async fn panel(r: &Rig, who: &Who) -> Option<(String, String)> {
    let (code, _, body) = r
        .call("GET", "/admin/api/nav", Some(who), false, None)
        .await;
    assert_eq!(code, 200);
    let v = parse(&body);
    let s = |p: &serde_json::Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    v["panels"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["plugin"] == "curtain")
        .map(|p| (s(p, "tag"), s(p, "perm")))
}

#[tokio::test]
async fn curtain_panel_reaches_the_owner_nav_while_enabled() {
    let r = rig::rig();
    let owner = r.owner();
    let plugins = &r.booted.state.plugins;
    if !plugins.is_enabled("curtain").unwrap() {
        plugins.enable("curtain").unwrap();
    }
    let owner = r.who(owner.user);
    let want = Some(("li-admin-curtain".to_string(), "curtain.manage".to_string()));
    assert_eq!(panel(&r, &owner).await, want);

    plugins.disable("curtain").unwrap();
    let owner = r.who(owner.user);
    assert_eq!(panel(&r, &owner).await, None, "disabled = no panel");
}
