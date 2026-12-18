//! W5-04a: the commerce admin spaces (Counter, Fulfilment, Finance) per role, from the
//! real `plugins/commerce/plugin.toml` on the live app. Owner and admin see all three;
//! editor sees the catalog panel under Counter only; support, moderator and member see
//! no commerce space and no commerce panel. The server filters; the UI never re-filters.
#![cfg(feature = "commerce")]

mod commerce_kit;
use crate::rig;

use std::collections::BTreeSet;

use commerce_kit::{member, rig};
use rig::{parse, Rig, Who};
use serde_json::Value;

const SPACES: [&str; 3] = ["counter", "fulfilment", "finance"];

/// (status, commerce spaces, commerce panels as `id@space`, tags) for `who`.
async fn view(r: &Rig, who: &Who) -> (u16, BTreeSet<String>, BTreeSet<String>, Vec<String>) {
    let (code, _, body) = r
        .call("GET", "/admin/api/nav", Some(who), false, None)
        .await;
    let v = parse(&body);
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
    let spaces = list("spaces")
        .iter()
        .map(|x| s(x, "id"))
        .filter(|id| SPACES.contains(&id.as_str()))
        .collect();
    let mine: Vec<Value> = list("panels")
        .into_iter()
        .filter(|p| p["plugin"] == "commerce")
        .collect();
    let panels = mine
        .iter()
        .map(|p| format!("{}@{}", s(p, "id"), s(p, "space")))
        .collect();
    let tags = mine.iter().map(|p| s(p, "tag")).collect();
    (code, spaces, panels, tags)
}

fn set(xs: &[&str]) -> BTreeSet<String> {
    xs.iter().map(|x| x.to_string()).collect()
}

const ALL: [&str; 4] = [
    "commerce-counter@counter",
    "commerce-catalog@counter",
    "commerce-fulfilment@fulfilment",
    "commerce-finance@finance",
];

#[tokio::test]
async fn owner_and_admin_see_all_three_spaces() {
    let r = rig();
    let owner = r.owner();
    let admin = member(&r, &owner, "Nocturne Admin", "admin");
    for who in [&owner, &admin] {
        let (code, spaces, panels, mut tags) = view(&r, who).await;
        assert_eq!(code, 200);
        assert_eq!(spaces, set(&SPACES));
        assert_eq!(panels, set(&ALL));
        tags.sort();
        let want =
            ["catalog", "counter", "finance", "fulfilment"].map(|t| format!("li-commerce-{t}"));
        assert_eq!(tags, want);
    }
}

#[tokio::test]
async fn editor_sees_only_the_catalog_under_counter() {
    let r = rig();
    let owner = r.owner();
    let ed = member(&r, &owner, "Nocturne Editor", "editor");
    let (code, spaces, panels, _) = view(&r, &ed).await;
    assert_eq!(code, 200);
    assert_eq!(spaces, set(&["counter"]));
    assert_eq!(panels, set(&["commerce-catalog@counter"]));
}

#[tokio::test]
async fn support_and_moderator_see_no_commerce_space() {
    let r = rig();
    let owner = r.owner();
    for role in ["support", "moderator"] {
        let who = member(&r, &owner, &format!("Nocturne {role}"), role);
        let (_, spaces, panels, _) = view(&r, &who).await;
        assert!(spaces.is_empty(), "{role}: {spaces:?}");
        assert!(panels.is_empty(), "{role}: {panels:?}");
    }
}

#[tokio::test]
async fn member_gets_no_spaces_at_all() {
    let r = rig();
    let owner = r.owner();
    let m = member(&r, &owner, "Nocturne Member", "member");
    let (code, spaces, panels, _) = view(&r, &m).await;
    assert_eq!(code, 403);
    assert!(spaces.is_empty() && panels.is_empty());
}

#[tokio::test]
async fn disabled_commerce_lists_no_commerce_panel() {
    let r = rig();
    let owner = r.owner();
    r.booted.state.plugins.disable("commerce").unwrap();
    let (code, spaces, panels, _) = view(&r, &owner).await;
    assert_eq!(code, 200);
    assert!(spaces.is_empty() && panels.is_empty());
}
