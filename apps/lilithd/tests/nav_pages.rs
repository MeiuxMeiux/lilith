//! W7-04c: the Pages panel (`li-admin-pages`, perm `content.edit`, space home) is in the
//! nav only while the content plugin is enabled and only for a user holding
//! `content.edit`, read live per request.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;

use pages_kit::user;
use rig::{parse, Rig, Who};

/// (status, the pages panel as (tag, perm, space) if listed) for `who`.
async fn pages_panel(r: &Rig, who: &Who) -> (u16, Option<(String, String, String)>) {
    let (code, _, body) = r
        .call("GET", "/admin/api/nav", Some(who), false, None)
        .await;
    let v = parse(&body);
    let s = |p: &serde_json::Value, k: &str| p[k].as_str().unwrap_or("").to_string();
    let hit = v["panels"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["id"] == "pages")
        .map(|p| (s(p, "tag"), s(p, "perm"), s(p, "space")));
    (code, hit)
}

#[tokio::test]
async fn pages_panel_needs_content_on_and_content_edit() {
    let r = rig::rig();
    let owner = r.owner();
    let admin = user(&r, &owner, "admin", None);
    let editor = user(&r, &owner, "editor", None);
    let writer = user(
        &r,
        &owner,
        "writer",
        Some(&["content.view", "content.edit"]),
    );
    assert_eq!(pages_panel(&r, &owner).await, (200, None), "content off");
    assert_eq!(pages_panel(&r, &editor).await.1, None, "content off");

    r.booted.state.plugins.enable("content").unwrap();
    let want = Some((
        "li-admin-pages".into(),
        "content.edit".into(),
        "home".into(),
    ));
    for (name, who) in [
        ("owner", &owner),
        ("admin", &admin),
        ("editor", &editor),
        ("writer", &writer),
    ] {
        assert_eq!(pages_panel(&r, who).await, (200, want.clone()), "{name}");
    }
    for role in ["moderator", "support", "member"] {
        let w = user(&r, &owner, role, None);
        let (code, hit) = pages_panel(&r, &w).await;
        assert_eq!(hit, None, "{role} ({code}) lacks content.edit");
    }

    r.booted.state.plugins.disable("content").unwrap();
    assert_eq!(pages_panel(&r, &editor).await.1, None, "disabled again");
}
