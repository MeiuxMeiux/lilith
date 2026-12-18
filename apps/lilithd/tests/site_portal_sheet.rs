//! BETA-CUT follow-up: the member portal sheet left the skin sheet. A published page that mounts
//! a portal island links `/assets/portal.<hash>.css`, which lilithd serves 200, as CSS, immutable;
//! a page without one links no portal sheet, and the skin sheet no longer carries portal rules.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::{json, Value};

const IMMUTABLE: &str = "public, max-age=31536000, immutable";

async fn get(r: &Rig, path: &str) -> (u16, String, String, String) {
    let (code, res, text) = r.call("GET", path, None, false, None).await;
    let h = |k: &str| {
        let v = res.headers().get(k).and_then(|v| v.to_str().ok());
        v.unwrap_or("").to_string()
    };
    (code, h("content-type"), h("cache-control"), text)
}

async fn publish(r: &Rig, slug: &str, blocks: &[Value]) {
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, slug, "Nocturne").unwrap().id;
    Revisions::new(store, clock)
        .save(&id, blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();
}

/// The `href` of the first stylesheet link whose URL contains `needle`.
fn sheet(html: &str, needle: &str) -> Option<String> {
    html.split("<link rel=\"stylesheet\" href=\"")
        .skip(1)
        .find_map(|s| {
            let href = &s[..s.find('"')?];
            href.contains(needle).then(|| href.to_string())
        })
}

#[tokio::test]
async fn portal_sheet_is_linked_only_where_a_portal_island_mounts() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let island =
        json!({"kind": "plugin", "name": "household", "text": "Sign in to see your family."});
    publish(&r, "family", &[island]).await;
    publish(
        &r,
        "plain",
        &[json!({"kind": "paragraph", "text": "Nocturne"})],
    )
    .await;

    let (code, _, _, html) = get(&r, "/family").await;
    assert_eq!(code, 200, "{html}");
    let href = sheet(&html, "portal.").expect("portal page links the portal sheet");
    let (code, ct, cache, css) = get(&r, &href).await;
    assert_eq!(code, 200, "{href}");
    assert!(ct.starts_with("text/css"), "{ct}");
    assert_eq!(cache, IMMUTABLE);
    assert!(css.contains(".li-hh-card") && css.contains(".li-waiver-flow"));

    let (code, _, _, plain) = get(&r, "/plain").await;
    assert_eq!(code, 200, "{plain}");
    assert!(sheet(&plain, "portal.").is_none(), "{plain}");
    let skin = sheet(&plain, ".css").expect("skin sheet");
    let (_, _, _, skin_css) = get(&r, &skin).await;
    assert!(skin_css.contains(".li-site-footer") && !skin_css.contains(".li-hh-card"));
}
