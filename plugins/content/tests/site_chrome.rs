//! DS-06: site chrome settings: nav order and hidden links, socials -> sameAs, the
//! unconfirmed flag, and empty settings emitting nothing.

use lilith_plugin_content::site::{chrome, jsonld, Settings};
use lilith_skin::render::Chrome;
use serde_json::json;

const O: &str = "https://nocturne.test";

fn menu() -> Vec<(String, String)> {
    ["about", "mixes", "events", "contact"]
        .iter()
        .map(|s| (s.to_string(), s.to_uppercase()))
        .collect()
}

fn slugs(v: Vec<(String, String)>) -> Vec<String> {
    v.into_iter().map(|(s, _)| s).collect()
}

#[test]
fn nav_order_first_then_menu_order_and_hidden_dropped() {
    let s = Settings::from_value(
        json!({"nav": {"order": " events, /about/ ,ghost", "hidden": "contact"}}),
    );
    assert_eq!(slugs(s.nav(menu())), ["events", "about", "mixes"]);
    assert_eq!(
        slugs(Settings::default().nav(menu())),
        ["about", "mixes", "events", "contact"]
    );
}

#[test]
fn socials_feed_same_as_in_platform_order_https_only() {
    let s = Settings::from_value(json!({
        "identity": {"name": "Nocturne", "kind": "MusicGroup", "alternate_name": "DJ N"},
        "socials": {"youtube": "https://youtube.com/@n", "instagram": "https://instagram.com/n",
                    "tiktok": "http://tiktok.com/@n", "x": "  "},
        "contact": {"email": "booking@nocturne.test", "location": "Night City"},
    }));
    let ld = jsonld(&s, O, "Nocturne site");
    assert_eq!(ld.len(), 2);
    let who = &ld[0];
    assert_eq!(who["@type"], "MusicGroup");
    assert_eq!(who["@id"], "https://nocturne.test/#identity");
    assert_eq!(
        who["sameAs"],
        json!(["https://instagram.com/n", "https://youtube.com/@n"])
    );
    assert_eq!(who["email"], "booking@nocturne.test");
    assert_eq!(who["alternateName"], "DJ N");
    assert_eq!(who["address"]["addressLocality"], "Night City");
    assert_eq!(ld[1]["@type"], "WebSite");
    assert_eq!(ld[1]["publisher"]["@id"], "https://nocturne.test/#identity");
    let labels: Vec<_> = s.socials().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["Instagram", "YouTube"]);
}

#[test]
fn unconfirmed_fields_never_render() {
    let s = Settings::from_value(json!({
        "identity": {"name": "Nocturne", "alternate_name": "Rumoured"},
        "socials": {"instagram": "https://instagram.com/n", "spotify": "https://open.spotify.com/a"},
        "contact": {"phone": "+1 555 0100", "email": "a@b.test"},
        "footer": {"blurb": "Maybe true"},
        "unconfirmed": ["identity.alternate_name", "socials.spotify", "contact.phone", "footer.blurb"],
    }));
    let c = chrome(&s, O, "N");
    assert!(c.blurb.is_empty());
    assert_eq!(
        c.socials,
        [(
            "Instagram".to_string(),
            "https://instagram.com/n".to_string()
        )]
    );
    assert_eq!(
        c.contact,
        [("a@b.test".to_string(), "mailto:a@b.test".to_string())]
    );
    let ld = serde_json::to_string(&c.ld).unwrap();
    for gone in ["Rumoured", "spotify", "555", "telephone", "Maybe"] {
        assert!(!ld.contains(gone), "{gone} leaked: {ld}");
    }
}

#[test]
fn empty_or_bad_settings_emit_nothing() {
    for raw in [
        "",
        "not json",
        "{}",
        r#"{"identity":{"name":"  "},"socials":{}}"#,
    ] {
        let s = Settings::parse(raw);
        assert_eq!(chrome(&s, O, "N"), Chrome::default(), "{raw}");
    }
}

#[test]
fn contact_lines_and_styling_are_checked() {
    let s = Settings::from_value(json!({
        "identity": {"name": "N", "style": "upper"},
        "contact": {"email": "x<y>@z.test", "phone": "+44 (20) 7946-0000",
                    "booking_url": "https://book.test/n", "location": "Leeds"},
    }));
    let c = chrome(&s, O, "N");
    assert_eq!(c.name_style, "upper");
    let want = [
        ("+44 (20) 7946-0000", "tel:+442079460000"),
        ("Booking", "https://book.test/n"),
        ("Leeds", ""),
    ];
    let got: Vec<_> = c
        .contact
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    assert_eq!(got, want, "bad email dropped");
    let plain = Settings::from_value(json!({"identity": {"name": "N", "style": "plain"}}));
    assert!(chrome(&plain, O, "N").name_style.is_empty());
}

#[test]
fn socials_order_puts_listed_platforms_first() {
    let s = Settings::from_value(json!({
        "socials": {"instagram": "https://instagram.com/n", "youtube": "https://youtube.com/@n",
                    "x": "https://x.com/n", "order": ["x", "ghost", "youtube"]},
    }));
    let labels: Vec<_> = s.socials().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["X", "YouTube", "Instagram"]);
    let c = chrome(&s, O, "N");
    let urls: Vec<_> = c.socials.iter().map(|(_, u)| u.as_str()).collect();
    assert_eq!(urls[0], "https://x.com/n");
}

#[test]
fn motion_level_is_the_owner_default_skin_or_bad_is_none() {
    let s = |v: &str| Settings::from_value(json!({"motion": {"level": v}}));
    let m = |v: &str| chrome(&s(v), O, "N").motion;
    for lv in ["full", "calm", "off"] {
        assert_eq!(m(lv), lv);
    }
    for none in ["skin", "fast", ""] {
        assert!(m(none).is_empty(), "{none}");
    }
}
