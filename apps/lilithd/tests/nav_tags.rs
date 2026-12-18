//! DS-62: a `[[nav]]` entry's `tag` names the element the shell mounts, so plugin panels
//! whose UI ships as li-booking / li-admin-mail / li-admin-media land on that element
//! (not the derived li-<plugin>-<panel>), with the entry's perm, while enabled.
#![cfg(all(feature = "intake", feature = "mail"))]

use crate::rig;

use rig::{parse, Rig, Who};

/// The panel of `plugin` as (tag, perm), if the nav lists it for `who`.
async fn panel(r: &Rig, who: &Who, plugin: &str) -> Option<(String, String)> {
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
        .find(|p| p["plugin"] == plugin)
        .map(|p| (s(p, "tag"), s(p, "perm")))
}

#[tokio::test]
async fn named_tags_reach_the_nav_while_enabled() {
    let r = rig::rig();
    let owner = r.owner();
    for id in ["intake", "mail"] {
        if !r.booted.state.plugins.is_enabled(id).unwrap() {
            r.booted.state.plugins.enable(id).unwrap();
        }
    }
    let owner = r.who(owner.user);
    let want = |t: &str, p: &str| Some((t.to_string(), p.to_string()));
    let booking = panel(&r, &owner, "intake").await;
    assert_eq!(booking, want("li-booking", "intake.read"));
    let mail = panel(&r, &owner, "mail").await;
    assert_eq!(mail, want("li-admin-mail", "mail.view"));

    r.booted.state.plugins.disable("intake").unwrap();
    let owner = r.who(owner.user);
    assert_eq!(
        panel(&r, &owner, "intake").await,
        None,
        "disabled = no panel"
    );
}
