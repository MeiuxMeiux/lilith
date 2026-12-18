//! DS-95: the coin plugin lists one admin panel, `li-admin-coin`, behind `coin.manage`
//! (owner only), while enabled. The panel drives the existing `/p/coin/admin` API.
#![cfg(feature = "coin")]

use crate::rig;

use rig::{parse, Rig, Who};

/// The coin panel as (tag, perm), if the nav lists it for `who`.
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
        .find(|p| p["plugin"] == "coin")
        .map(|p| (s(p, "tag"), s(p, "perm")))
}

#[tokio::test]
async fn coin_panel_reaches_the_owner_nav_only_while_enabled() {
    let r = rig::rig();
    let owner = r.owner();
    let plugins = &r.booted.state.plugins;
    assert!(!plugins.is_enabled("coin").unwrap(), "off by default");
    let who = r.who(owner.user);
    assert_eq!(panel(&r, &who).await, None, "disabled = no panel");
    plugins.enable("coin").unwrap();
    let who = r.who(owner.user);
    let want = Some(("li-admin-coin".to_string(), "coin.manage".to_string()));
    assert_eq!(panel(&r, &who).await, want);
}
