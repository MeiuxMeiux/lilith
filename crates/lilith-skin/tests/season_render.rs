//! Renderer hook: an active season adds `data-season` on `<html>` and one same-origin
//! stylesheet link (no style attr/tag); without one the page is byte-identical to before.
mod common;
use common::*;
use lilith_skin::render::{Block, Page, Renderer, Site, PAGE_TEMPLATE};
use lilith_skin::SeasonLink;

/// PAGE_TEMPLATE as it was before the season hook (plus the DD-52 skip link and main id).
const OLD: &str = "<!doctype html><html lang=\"en\" data-island=\"motion-transition\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>{{ title }}</title>{{ head|safe }}<link rel=\"stylesheet\" href=\"{{ css }}\"></head><body><a class=\"li-skip\" href=\"#main\">Skip to content</a>{{ header|safe }}<main id=\"main\" tabindex=\"-1\" data-island=\"motion-reveal\">{{ body|safe }}</main>{{ footer|safe }}{{ scripts|safe }}</body></html>";

fn page() -> Page {
    Page {
        path: "/".into(),
        title: "Nocturne".into(),
        blocks: vec![Block::Heading {
            level: 1,
            text: "Hello".into(),
        }],
        nav: vec![("/about".into(), "About".into())],
        ..Page::default()
    }
}

fn render(tpl: &str, season: Option<&SeasonLink>) -> String {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", tpl)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 4);
    r.render_season(&page(), season).unwrap().to_string()
}

#[test]
fn page_without_season_is_byte_identical_to_before() {
    assert_eq!(render(PAGE_TEMPLATE, None), render(OLD, None));
}

#[test]
fn page_golden_with_season() {
    let s = SeasonLink::new("winter", "/assets/season-winter.0123abcd.css").unwrap();
    let got = render(PAGE_TEMPLATE, Some(&s));
    let want = render(OLD, None)
        .replacen(
            "data-island=\"motion-transition\">",
            "data-island=\"motion-transition\" data-season=\"winter\">",
            1,
        )
        .replacen(
            "</head>",
            "<link rel=\"stylesheet\" href=\"/assets/season-winter.0123abcd.css\"></head>",
            1,
        );
    assert_eq!(got, want);
    for bad in ["<style", " style=", "<script>"] {
        assert!(!got.contains(bad), "{bad}");
    }
}

#[test]
fn season_and_plain_pages_are_cached_apart() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 4);
    let s = SeasonLink::new("winter", "/assets/season-winter.ab.css").unwrap();
    let plain = r.render(&page()).unwrap();
    let seasoned = r.render_season(&page(), Some(&s)).unwrap();
    assert!(!plain.contains("data-season") && seasoned.contains("data-season"));
    assert_eq!(r.cached(), 2);
}

#[test]
fn season_link_refuses_unsafe_ids_and_hrefs() {
    for (id, href) in [
        ("Winter", "/assets/season.css"),
        ("w\"x", "/assets/season.css"),
        ("winter", "https://cdn.test/assets/season.css"),
        ("winter", "//cdn.test/assets/season.css"),
        ("winter", "/assets/season\".css"),
        ("winter", "/assets/skin.css"),
        ("winter", "/assets/season.js"),
        ("winter", "/assets/season/../x.css"),
    ] {
        assert!(SeasonLink::new(id, href).is_none(), "{id} {href}");
    }
}
