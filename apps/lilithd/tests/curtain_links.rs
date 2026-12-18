//! DS-22 end to end: preview links are owner-minted, open the real site through a
//! cookie (a forged one does not), are never listed again and close at once on revoke.
#![cfg(all(feature = "content", feature = "curtain"))]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{parse, rig, Rig, Who};
use serde_json::json;

const SOON: &str = "Nocturne returns soon";
const REAL: &str = "The real about page";

fn publish(r: &Rig, slug: &str, text: &str) {
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, slug, slug).unwrap().id;
    let blocks = [json!({"kind": "heading", "level": 2, "text": text})];
    Revisions::new(store, clock)
        .save(&id, &blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();
}

async fn get(r: &Rig, url: &str, who: Option<&Who>, cookie: Option<&str>) -> (u16, String, String) {
    let mut b = axum::http::Request::builder().uri(url);
    if let Some(w) = who {
        b = b.header("cookie", w.cookie());
    }
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    let (code, res, body) = r.send(b.body(axum::body::Body::empty()).unwrap()).await;
    let robots = res
        .headers()
        .get("x-robots-tag")
        .map(|v| v.to_str().unwrap().to_string());
    (code, robots.unwrap_or_default(), body)
}

#[tokio::test]
async fn preview_links_open_the_site_until_revoked() {
    let r = rig();
    r.enable_all();
    let owner = r.step_up(&r.owner());
    let editor = r.editor(&owner);
    publish(&r, "coming-soon", SOON);
    publish(&r, "about", REAL);
    let (on, url) = (Some(r#"{"on": true}"#), "/p/curtain/admin/switch");
    assert_eq!(r.call("POST", url, Some(&owner), true, on).await.0, 200);
    let links = "/p/curtain/admin/links";
    let mint = Some(r#"{"label": "Nocturne press", "hours": 24}"#);
    assert_eq!(
        r.call("POST", links, Some(&editor), true, mint).await.0,
        403
    );
    let (code, _, body) = r.call("POST", links, Some(&owner), true, mint).await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    let door = v["path"].as_str().unwrap().to_string();
    let id = v["link"]["id"].as_str().unwrap().to_string();
    let (code, res, _) = r.call("GET", &door, None, false, None).await;
    assert_eq!(code, 303);
    let set = res.headers()["set-cookie"].to_str().unwrap();
    assert!(set.contains("HttpOnly") && set.contains("Secure"), "{set}");
    let jar = set.split(';').next().unwrap().to_string();
    let (_, robots, body) = get(&r, "/about", None, Some(&jar)).await;
    assert!(
        body.contains(REAL) && robots.contains("noindex"),
        "preview: {body}"
    );
    let bad = jar.replace(&jar[jar.len() - 4..], "0000");
    assert!(
        get(&r, "/about", None, Some(&bad)).await.2.contains(SOON),
        "forged cookie"
    );

    let revoke = format!("{links}/{id}/revoke");
    assert_eq!(
        r.call("POST", &revoke, Some(&owner), true, None).await.0,
        200
    );
    assert!(
        get(&r, "/about", None, Some(&jar)).await.2.contains(SOON),
        "revoked"
    );
    assert_eq!(r.call("GET", &door, None, false, None).await.0, 404);

    let (_, _, all) = r
        .call("GET", "/p/curtain/admin", Some(&owner), false, None)
        .await;
    assert!(
        all.contains("Nocturne press") && !all.contains(&door[17..]),
        "{all}"
    );
}
