//! C6-06 feeds and sitemap: goldens (deterministic), required elements, per-area scope,
//! no unpublished content, hostile titles escaped in every format.

mod common;

use common::disc::{site, SECRETS};
use lilith_plugin_content::discover::Scope;
use lilith_plugin_content::Kind;

fn golden(name: &str, got: &str) {
    let path = format!("{}/tests/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, got).unwrap();
    }
    assert_eq!(got, std::fs::read_to_string(&path).unwrap(), "{name}");
}

#[test]
fn feeds_match_goldens_and_are_deterministic() {
    let s = site();
    let d = &s.disc;
    golden("feed_rss.xml", &d.rss(&Scope::Site).unwrap());
    golden("feed_atom.xml", &d.atom(&Scope::Site).unwrap());
    golden("feed.json", &d.json_feed(&Scope::Site).unwrap());
    golden("sitemap.xml", &d.sitemap().unwrap());
    assert_eq!(d.rss(&Scope::Site).unwrap(), d.rss(&Scope::Site).unwrap());
}

#[test]
fn feeds_carry_required_fields() {
    let s = site();
    let rss = s.disc.rss(&Scope::Site).unwrap();
    for want in [
        "<rss version=\"2.0\"",
        "<channel>",
        "<title>Nocturne</title>",
        "<link>https://nocturne.test/</link>",
        "<description>",
        "rel=\"self\"",
        "<guid isPermaLink=\"true\">https://nocturne.test/notes/first-light</guid>",
    ] {
        assert!(rss.contains(want), "rss lacks {want}");
    }
    let atom = s.disc.atom(&Scope::Site).unwrap();
    for want in [
        "<feed xmlns=\"http://www.w3.org/2005/Atom\">",
        "<id>",
        "<updated>",
        "<author>",
    ] {
        assert!(atom.contains(want), "atom lacks {want}");
    }
    let j: serde_json::Value =
        serde_json::from_str(&s.disc.json_feed(&Scope::Site).unwrap()).unwrap();
    assert_eq!(j["version"], "https://jsonfeed.org/version/1.1");
    let items = j["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for i in items {
        assert!(i["id"].is_string() && i["content_text"].is_string());
    }
    assert_eq!(items[0]["summary"], "Lanterns and moths.");
}

#[test]
fn nothing_unpublished_leaks() {
    let s = site();
    let d = &s.disc;
    let notes = Scope::Area(s.notes.clone());
    for out in [
        d.rss(&Scope::Site),
        d.atom(&Scope::Site),
        d.json_feed(&Scope::Site),
        d.rss(&notes),
        d.atom(&notes),
        d.json_feed(&notes),
        d.sitemap(),
    ] {
        let out = out.unwrap();
        for w in SECRETS {
            assert!(!out.contains(w), "{w} leaked:\n{out}");
        }
    }
    assert!(d.rss(&Scope::Area(s.draft.clone())).is_err());
}

#[test]
fn area_feed_is_scoped() {
    let s = site();
    let about = s.tree.child_by_slug(None, "about").unwrap().unwrap().id;
    s.tree
        .create(Some(&about), Kind::Post, "faq", "FAQ")
        .unwrap();
    let f = s.disc.atom(&Scope::Area(s.notes.clone())).unwrap();
    assert!(f.contains("<title>Nocturne - Notes</title>"));
    assert!(f.contains("/p/content/area/notes/atom.xml"));
    assert!(f.contains("First light") && !f.contains("About"));
}

const HOSTILE: &str = "<script>x</script> ]]> & \"q\" 'a' \u{1}\u{8}\u{1b}\u{7f}\u{fffe}end";

#[test]
fn hostile_titles_are_escaped_everywhere() {
    let s = site();
    let id = s.post(&s.notes, "hostile", HOSTILE, HOSTILE);
    s.publish(&id);
    let d = &s.disc;
    for xml in [
        d.rss(&Scope::Site).unwrap(),
        d.atom(&Scope::Site).unwrap(),
        d.sitemap().unwrap(),
    ] {
        assert!(!xml.contains("<script") && !xml.contains("]]>"), "{xml}");
        assert!(
            !xml.chars().any(|c| c.is_control() && c != '\n'),
            "control char"
        );
        assert!(!xml.contains('\u{fffe}'));
    }
    let rss = d.rss(&Scope::Site).unwrap();
    assert!(rss.contains("<title>&lt;script&gt;x&lt;/script&gt; ]]&gt; &amp; &quot;q&quot; &apos;a&apos; end</title>"), "{rss}");
    let j = d.json_feed(&Scope::Site).unwrap();
    assert!(!j.contains("\\u0001") && !j.chars().any(|c| c.is_control() && c != '\n'));
    let v: serde_json::Value = serde_json::from_str(&j).unwrap();
    assert_eq!(
        v["items"][0]["title"],
        "<script>x</script> ]]> & \"q\" 'a' end"
    );
}
