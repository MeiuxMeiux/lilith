//! OH-07 post fields: excerpt (own `summary` setting), cover (library image or 422),
//! tags (content_tags; untag keeps the row), audited, `content.edit` only. Plus the
//! schedule e2e: a post scheduled ahead stays off /updates until a tick after its time.
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use kit::{count, go, on, page, user, URL};
use serde_json::json;

#[tokio::test]
async fn excerpt_and_tags_round_trip() {
    let (r, owner) = on();
    let id = page(&r, &owner, "first-light").await;
    let url = format!("{URL}/{id}/post");
    let (code, v) = go(&r, &owner, "GET", &url, None).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v, json!({"excerpt": "", "cover": null, "tags": []}));

    let body = json!({"excerpt": "  Nocturne at dusk.  ", "tags": ["Night", "sky"]});
    let (code, v) = go(&r, &owner, "PUT", &url, Some(body)).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["excerpt"], "Nocturne at dusk.");
    assert_eq!(v["tags"], json!(["Night", "sky"]));

    let (code, v) = go(&r, &owner, "PUT", &url, Some(json!({"tags": ["sky"]}))).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["tags"], json!(["sky"]));
    let rows = "SELECT COUNT(*) FROM content_tags";
    assert_eq!(count(&r, rows), 2, "untag keeps the row");

    let (code, v) = go(&r, &owner, "PUT", &url, Some(json!({"excerpt": ""}))).await;
    assert_eq!((code, &v["excerpt"]), (200, &json!("")), "empty clears");
    let (_, again) = go(&r, &owner, "GET", &url, None).await;
    assert_eq!(again, v);
    let audits = "SELECT COUNT(*) FROM audit_log WHERE action = 'page.post'";
    assert_eq!(count(&r, audits), 3);
}

#[tokio::test]
async fn refusals_are_named() {
    let (r, owner) = on();
    let id = page(&r, &owner, "second-light").await;
    let url = format!("{URL}/{id}/post");
    let cases = [
        (json!({}), "empty"),
        (json!({"excerpt": "x".repeat(201)}), "bad_excerpt"),
        (
            json!({"cover": {"media": "nope", "alt": "Nocturne"}}),
            "bad_cover",
        ),
        (
            json!({"cover": {"media": "nope", "alt": "  "}}),
            "bad_cover",
        ),
        (
            json!({"tags": (0..13).map(|i| format!("t{i}")).collect::<Vec<_>>()}),
            "too_many_tags",
        ),
    ];
    for (body, want) in cases {
        let (code, v) = go(&r, &owner, "PUT", &url, Some(body)).await;
        assert_eq!((code, v["error"].as_str()), (422, Some(want)), "{v}");
    }
    let (code, v) = go(
        &r,
        &owner,
        "PUT",
        &url,
        Some(json!({"tags": ["ok", "no way"]})),
    )
    .await;
    assert_eq!(code, 422);
    assert_eq!(v, json!({"error": "bad_tag", "tag": "no way"}));
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM content_tags"),
        0,
        "nothing half-written"
    );
    let (code, _) = go(&r, &owner, "GET", &format!("{URL}/missing/post"), None).await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn clearing_a_cover_and_the_perm_gate() {
    let (r, owner) = on();
    let id = page(&r, &owner, "third-light").await;
    let url = format!("{URL}/{id}/post");
    let (code, v) = go(&r, &owner, "PUT", &url, Some(json!({"cover": null}))).await;
    assert_eq!((code, &v["cover"]), (200, &json!(null)), "{v}");
    let viewer = user(&r, &owner, "reader", Some(&["content.view"]));
    let (code, _) = go(&r, &viewer, "GET", &url, None).await;
    assert_eq!(code, 403);
    let (code, _) = go(&r, &viewer, "PUT", &url, Some(json!({"excerpt": "x"}))).await;
    assert_eq!(code, 403);
}

/// Sync test (no runtime at boot, so no background ticker): only our ticks publish.
#[test]
fn scheduled_post_shows_on_updates_after_the_tick() {
    let (r, owner) = on();
    let mut rt = tokio::runtime::Builder::new_current_thread();
    let rt = rt.enable_all().build().unwrap();
    rt.block_on(scheduled(&r, &owner));
}

async fn scheduled(r: &rig::Rig, owner: &rig::Who) {
    use lilith_plugin_content::{Kind::*, Revisions, Tree};
    use lilithd::wire::{now_ms, queue, tick};
    let st = &r.booted.state;
    let clock: lilith_plugin_content::Clock = std::sync::Arc::new(now_ms);
    let tree = Tree::new(st.store.clone(), clock.clone());
    let revs = Revisions::new(st.store.clone(), clock);
    let node = |parent, kind, slug, title, block| {
        let id = tree.create(parent, kind, slug, title).unwrap().id;
        revs.save(&id, &[block], "nocturne-editor").unwrap();
        id
    };
    let list = json!({"kind": "post_list", "area": "updates"});
    let area = node(None, Area, "updates", "Updates", list);
    tree.publish(&area).unwrap();
    let text = json!({"kind": "paragraph", "text": "Night notes."});
    let post = node(Some(&area), Post, "moonrise", "Moonrise", text);

    let body = json!({"to": "scheduled", "at_ms": now_ms() + 1_500});
    let (code, v) = go(
        r,
        owner,
        "POST",
        &format!("{URL}/{post}/status"),
        Some(body),
    )
    .await;
    assert_eq!(v["status"].as_str(), Some("scheduled"), "{code} {v}");
    let q = queue(&st.store);
    tick(&st.plugins, &q, now_ms()).unwrap();
    let (code, h) = kit::public(r, "/updates").await;
    assert!(code == 200 && !h.contains("Moonrise"), "early: {h}");

    std::thread::sleep(std::time::Duration::from_millis(1_700));
    // The next minute's key, as the real 60 s ticker's next run would carry.
    tick(&st.plugins, &q, now_ms() + 60_000).unwrap();
    let (_, h) = kit::public(r, "/updates").await;
    assert!(h.contains("Moonrise"), "missing after the tick: {h}");
    assert_eq!(kit::public(r, "/updates/moonrise").await.0, 200);
}
