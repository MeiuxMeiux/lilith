//! DS-06: an owner saves identity, nav, footer, socials, contact and SEO in the content
//! plugin's settings (the same endpoint the auto-form uses); the public page then shows
//! them, an unconfirmed fact stays off the page, and the JSON-LD gains the identity.
#![cfg(feature = "content")]

use crate::rig;

use std::sync::Arc;

use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig, Who};
use serde_json::{json, Value};

async fn put(r: &Rig, owner: &Who, settings: Value) -> u16 {
    let body = json!({ "settings": settings }).to_string();
    let url = "/admin/api/plugins/content/settings";
    r.call("PUT", url, Some(owner), true, Some(&body)).await.0
}

fn ld(html: &str) -> Value {
    let tag = "application/ld+json\">";
    let start = html.find(tag).unwrap() + tag.len();
    serde_json::from_str(&html[start..start + html[start..].find("</script>").unwrap()]).unwrap()
}

#[tokio::test]
async fn settings_drive_the_chrome_and_unconfirmed_stays_private() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    assert_eq!(
        r.call("PUT", "/admin/api/plugins/content", Some(&owner), true, on)
            .await
            .0,
        200
    );
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    for (slug, title) in [("about", "About"), ("mixes", "Mixes"), ("press", "Press")] {
        let id = tree.create(None, Kind::Page, slug, title).unwrap().id;
        let blocks = [json!({"kind": "paragraph", "text": "Hello"})];
        Revisions::new(store.clone(), clock.clone())
            .save(&id, &blocks, "owner")
            .unwrap();
        tree.publish(&id).unwrap();
    }
    let (code, _, before) = r.call("GET", "/about", None, false, None).await;
    assert_eq!(code, 200, "{before}");
    assert!(!before.contains("li-site-social") && !before.contains("@graph"));

    let s = json!({
        "identity": {"name": "Nocturne", "style": "upper", "kind": "MusicGroup"},
        "nav": {"order": "mixes", "hidden": "press"},
        "footer": {"blurb": "Late sets, low light"},
        "socials": {"instagram": "https://instagram.com/nocturne", "spotify": "https://open.spotify.com/artist/n"},
        "contact": {"email": "booking@nocturne.test", "phone": "+1 555 0100"},
        "seo": {"description": "Nocturne plays late."},
        "unconfirmed": ["socials.spotify", "contact.phone"],
    });
    assert_eq!(put(&r, &owner, s).await, 200);
    let (_, _, h) = r.call("GET", "/about", None, false, None).await;
    assert!(
        h.contains("li-site-name li-name-upper\" href=\"/\">Nocturne</a>"),
        "{h}"
    );
    let main = h.find("aria-label=\"Main\"").unwrap();
    let nav = &h[main..main + h[main..].find("</nav>").unwrap()];
    assert!(
        nav.find("/mixes").unwrap() < nav.find("/about").unwrap(),
        "{nav}"
    );
    assert!(!nav.contains("/press"), "hidden link shown: {nav}");
    assert!(h.contains("Late sets, low light"));
    assert!(h.contains("href=\"https://instagram.com/nocturne\""));
    assert!(h.contains("href=\"mailto:booking@nocturne.test\""));
    assert!(
        h.contains("content=\"Nocturne plays late.\""),
        "seo default description"
    );
    for private in ["spotify", "+1 555 0100"] {
        assert!(!h.contains(private), "unconfirmed {private} on the page");
    }
    let v = ld(&h);
    assert_eq!(v["@graph"][1]["@type"], "MusicGroup");
    assert_eq!(
        v["@graph"][1]["sameAs"],
        json!(["https://instagram.com/nocturne"])
    );
    assert_eq!(v["@graph"][2]["@type"], "WebSite");

    let bad = json!({"socials": {"instagram": "http://instagram.com/n"}});
    if put(&r, &owner, bad).await == 200 {
        let (_, _, h) = r.call("GET", "/about", None, false, None).await;
        assert!(
            !h.contains("http://instagram.com"),
            "non-https social rendered"
        );
    }
    assert_eq!(put(&r, &owner, json!({})).await, 200);
    let (_, _, after) = r.call("GET", "/about", None, false, None).await;
    assert!(
        !after.contains("li-site-social") && !after.contains("@graph"),
        "cleared"
    );
}
