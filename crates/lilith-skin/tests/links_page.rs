//! A full page with a `Links` block passes the same no-inline / CSP checks as render.rs.
mod common;
use common::*;
use lilith_skin::render::{Block, LinkItem, Page, Renderer, Site, PAGE_TEMPLATE};

#[test]
fn links_page_has_no_inline_script_style_or_third_party_assets() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 4);
    let item = |l: &str, h: &str| LinkItem {
        label: l.into(),
        href: h.into(),
        note: Some("<style>x</style>".into()),
    };
    let pg = Page {
        path: "/links".into(),
        title: "Links".into(),
        blocks: vec![Block::Links {
            title: Some("Elsewhere".into()),
            items: vec![
                item("Shop", "/shop"),
                item("Blog", "https://blog.nocturne.test/"),
                item("Bad", "javascript:alert(1)"),
            ],
        }],
        ..Page::default()
    };
    let h = r.render(&pg).unwrap();
    assert!(h.contains("<nav class=\"li-links\""), "{h}");
    assert_eq!(h.matches("class=\"li-link\"").count(), 2);
    assert!(
        !h.contains(" style=") && !h.contains("<style"),
        "inline style"
    );
    for s in h.split("<script").skip(1) {
        let tag = &s[..s.find('>').unwrap()];
        assert!(
            tag.contains(" src=") || tag.contains("ld+json"),
            "inline script: {tag}"
        );
    }
    assert!(!h.contains("javascript:"));
    // DS-80: the only islands are the page motion markers (transition + reveal).
    let islands: Vec<&str> = h
        .split("data-island=\"")
        .skip(1)
        .map(|s| &s[..s.find('"').unwrap()])
        .collect();
    assert_eq!(islands, ["motion-transition", "motion-reveal"]);
    assert!(!h.contains("<img") && !h.contains("<iframe") && !h.contains("favicon"));
}
