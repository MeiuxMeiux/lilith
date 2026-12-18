//! DS-55/73: `lilith new --kit artist` writes pages, settings and five mail templates; a re-run
//! writes nothing; an edit is a conflict, never overwritten; an unknown kit is a usage error;
//! pages parse with the content parser; flags win; preset has curtain/events/calendar, coin off.
mod common;
use common::*;
use lilith_plugin_content::portable::fixture;
use lilith_plugin_content::ContentBlock;

const PAGES: &[&str] = &[
    "home",
    "about",
    "mixes",
    "gigs",
    "gallery",
    "press",
    "links",
    "book",
    "contact",
    "coming-soon",
    "coin",
];
const SETTINGS: &[&str] = &[
    "nav.toml",
    "socials.toml",
    "content.toml",
    "identity.toml",
    "intake/requests.toml",
    "coin/coin.toml",
];
const MAIL: &str = "welcome booking-received booking-confirmed booking-declined contact-received";

fn product_plugins(dir: &std::path::Path) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join("lilith.toml")).expect("lilith.toml");
    let t: toml::Table = text.parse().expect("toml");
    let p = t["product"]["plugins"].as_array().expect("plugins");
    p.iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect()
}

#[test]
fn artist_kit_writes_pages_and_settings_and_reruns_clean() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--profile", "site", "--kit", "artist"]);
    assert_eq!(code, 0, "{v}");
    let created = names(&v, "created");
    for p in PAGES {
        let f = format!("site/pages/{p}.toml");
        assert!(created.contains(&f), "{f} not created: {created:?}");
    }
    for s in SETTINGS {
        let f = format!("site/settings/{s}");
        assert!(created.contains(&f), "{f} not created: {created:?}");
    }
    for m in MAIL.split(' ') {
        let text = std::fs::read_to_string(dir.join(format!("mail/{m}.md"))).expect("mail");
        assert!(text.contains(&format!("id = \"{m}\"")) && text.contains("{{fill:tagline}}"));
        assert!(text.contains("\nNocturne\n"), "{m}: signed with the title");
    }
    let home = std::fs::read_to_string(dir.join("site/pages/home.toml")).expect("home");
    assert!(home.contains("next_event"), "kit home replaces the stub");
    let id = std::fs::read_to_string(dir.join("site/settings/identity.toml")).expect("id");
    assert!(id.contains("name = \"Nocturne\"") && id.contains("info@nocturne.example"));
    let plugins = product_plugins(&dir);
    let want = ["content", "mail", "intake", "media", "tickets", "roadmap"];
    for p in want
        .iter()
        .chain(&["curtain", "events", "calendar", "changelog"])
    {
        assert!(plugins.contains(&p.to_string()), "{p} not in {plugins:?}");
    }
    let off = v["next"].to_string().contains("coin ships off");
    assert!(
        off && !plugins.contains(&"coin".into()),
        "coin ships off: {v}"
    );
    let before = snapshot(&dir);
    let (code, v) = new_json(&dir, &["--profile", "site", "--kit", "artist"]);
    assert_eq!(code, 0, "{v}");
    assert!(names(&v, "created").is_empty() && names(&v, "conflict").is_empty());
    assert_eq!(snapshot(&dir), before, "re-run changed a file");
}

#[test]
fn edited_kit_page_is_conflict_not_overwritten() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    assert_eq!(new_json(&dir, &["--kit", "artist"]).0, 0);
    let mine = "slug = \"about\"\ntitle = \"Mine\"\n";
    std::fs::write(dir.join("site/pages/about.toml"), mine).expect("edit");
    let (code, v) = new_json(&dir, &["--kit", "artist"]);
    assert_eq!(code, 6, "conflict exits 6: {v}");
    assert_eq!(
        names(&v, "conflict"),
        vec!["site/pages/about.toml".to_string()]
    );
    let now = std::fs::read_to_string(dir.join("site/pages/about.toml")).expect("read");
    assert_eq!(now, mine);
}

#[test]
fn unknown_kit_and_kit_without_site_are_usage_errors() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--kit", "bakery"]);
    assert_eq!(code, 2, "{v}");
    assert!(v.to_string().contains("unknown kit"), "{v}");
    let (code, v) = new_json(&dir, &["--profile", "server", "--kit", "artist"]);
    assert_eq!(code, 2, "{v}");
    assert!(!dir.exists(), "a usage error writes nothing");
}

#[test]
fn every_kit_page_parses_with_the_content_parser() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    assert_eq!(new_json(&dir, &["--kit", "artist"]).0, 0);
    let docs = fixture::docs(&dir.join("site")).expect("pages parse");
    assert_eq!(docs.len(), PAGES.len());
    for d in &docs {
        assert!(PAGES.contains(&d.slug.as_str()), "stray page {}", d.slug);
        assert!(!d.body.is_empty(), "{} has no blocks", d.slug);
        for b in &d.body {
            assert!(
                ContentBlock::parse(b).is_some(),
                "{}: bad block {b}",
                d.slug
            );
        }
    }
    let mixes = docs.iter().find(|d| d.slug == "mixes").expect("mixes");
    assert_eq!(
        mixes.body[0]["kind"], "mix_list",
        "mix list kept as a stored block"
    );
}

#[test]
fn plugins_flag_wins_over_the_kit_preset() {
    let t = tempfile::tempdir().expect("tempdir");
    let dir = t.path().join("nocturne");
    let (code, v) = new_json(&dir, &["--kit", "artist", "--plugins", "content,mail"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(product_plugins(&dir), vec!["content", "mail"]);
    assert!(
        dir.join("site/pages/mixes.toml").is_file(),
        "kit files still written"
    );
}
