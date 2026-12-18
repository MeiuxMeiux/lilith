//! W1-05: content and roadmap mount at /p/<id> behind the kernel enabled gate; enable
//! needs step-up; disable answers 404 and keeps rows; the tick runs content.publish.
#![cfg(all(feature = "content", feature = "roadmap"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Status, Tree};
use rig::{parse, rig, Rig, Who};

async fn toggle(r: &Rig, w: &Who, id: &str, on: bool) -> u16 {
    let body = format!("{{\"enabled\":{on}}}");
    let url = format!("/admin/api/plugins/{id}");
    r.call("PUT", &url, Some(w), true, Some(&body)).await.0
}

fn nodes(r: &Rig) -> i64 {
    let sql = "SELECT COUNT(*) FROM content_nodes";
    r.booted
        .state
        .store
        .read(|c| Ok(c.one::<(i64,)>(sql, [])?.0))
        .unwrap()
}

#[tokio::test]
async fn content_mounts_behind_the_gate_and_disable_keeps_rows() {
    let r = rig();
    let owner = r.owner();
    assert_eq!(
        r.call("GET", "/p/content/ping", None, false, None).await.0,
        404
    );

    assert_eq!(
        toggle(&r, &owner, "content", true).await,
        401,
        "step-up first"
    );
    let owner = r.step_up(&owner);
    assert_eq!(toggle(&r, &owner, "content", true).await, 200);
    let (code, _, text) = r.call("GET", "/p/content/ping", None, false, None).await;
    assert_eq!((code, text.as_str()), (200, "content ok"));
    let (code, _, _) = r
        .call("GET", "/p/content/sitemap.xml", None, false, None)
        .await;
    assert_eq!(code, 200, "discover routes mount");

    let tree = Tree::new(r.booted.state.store.clone(), Arc::new(|| 1_700_000_000_000));
    tree.create(None, Kind::Page, "nocturne-about", "About")
        .unwrap();
    assert_eq!(nodes(&r), 1);

    assert_eq!(toggle(&r, &owner, "content", false).await, 200);
    assert_eq!(
        r.call("GET", "/p/content/ping", None, false, None).await.0,
        404
    );
    assert_eq!(nodes(&r), 1, "disable never deletes");
    assert_eq!(toggle(&r, &owner, "content", true).await, 200);
    assert_eq!(nodes(&r), 1, "re-enable keeps rows");
}

#[tokio::test]
async fn roadmap_mounts_and_catalog_and_nav_list_plugins() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let (code, _, text) = r
        .call("GET", "/admin/api/plugins", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200);
    let list = parse(&text)["plugins"].as_array().unwrap().clone();
    let ids: Vec<&str> = list.iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert!(ids.contains(&"content") && ids.contains(&"roadmap"));
    let road = &list[ids.iter().position(|i| *i == "roadmap").unwrap()];
    let vote = &road["permissions"][0]; // P11: the card previews default grants
    assert_eq!(vote["id"], "roadmap.vote");
    assert_eq!(vote["default_roles"][4], "member");

    assert_eq!(toggle(&r, &owner, "roadmap", true).await, 200);
    let (code, _, text) = r.call("GET", "/p/roadmap/ping", None, false, None).await;
    assert_eq!((code, text.as_str()), (200, "roadmap ok"));

    let (code, _, text) = r
        .call("GET", "/admin/api/nav", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200);
    let nav = parse(&text);
    let tags: Vec<&str> = nav["panels"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["tag"].as_str())
        .collect();
    for p in r.booted.state.compiled.iter() {
        let (m, _) = lilith_sdk::Manifest::parse(p.manifest()).unwrap();
        // Enabled: every panel is in nav. Disabled: none is (left out by design).
        let on = r.booted.state.plugins.is_enabled(&m.id).unwrap();
        for pn in p.panels() {
            let tag = format!("li-{}-{}", m.id, pn.id);
            let named = m.nav.iter().find(|n| n.id == pn.id);
            let mut ok = vec![tag.clone(), format!("li-{}", m.id)];
            ok.extend(named.and_then(|n| n.tag.clone()));
            let shown = ok.iter().any(|t| tags.contains(&t.as_str()));
            assert_eq!(shown, on, "{tag}: in nav iff {} is enabled", m.id);
        }
    }
}

#[test]
fn member_check_is_live() {
    let r = rig();
    let owner = r.owner();
    let check = lilithd::wire::roadmap::is_member(r.booted.state.store.clone());
    assert!(check(&owner.user.to_string()));
    assert!(!check("not-a-ulid"));
    assert!(!check(&lilith_store::Ulid::new().to_string()));
}

#[tokio::test]
async fn tick_runs_content_publish_once_per_minute_only_when_enabled() {
    let r = rig();
    let st = r.booted.state.clone();
    let q = lilithd::wire::queue(&st.store);
    let now = lilithd::wire::now_ms();
    assert_eq!(
        lilithd::wire::tick(&st.plugins, &q, now),
        Ok(0),
        "disabled: no job"
    );

    let owner = r.step_up(&r.owner());
    assert_eq!(toggle(&r, &owner, "content", true).await, 200);
    // Schedule from a clock an hour behind, so the post is already due for the host.
    let past = now - 3_600_000;
    let tree = Tree::new(st.store.clone(), Arc::new(move || past));
    let post = tree
        .create(None, Kind::Post, "nocturne-launch", "")
        .unwrap();
    tree.schedule(&post.id, past + 1_000).unwrap();

    assert_eq!(lilithd::wire::tick(&st.plugins, &q, now), Ok(1));
    assert_eq!(tree.get(&post.id).unwrap().status, Status::Published);
    assert_eq!(
        lilithd::wire::tick(&st.plugins, &q, now),
        Ok(0),
        "same minute"
    );
}
