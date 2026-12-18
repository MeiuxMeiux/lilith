//! OH-29: `Chrome.footer_links` (label, site path) render as a footer link list before
//! the socials, escaped; anything but a same-site path is dropped; none = no list.
mod common;
use common::*;
use lilith_skin::render::{Chrome, Page, Renderer, Site, PAGE_TEMPLATE};
use std::sync::Arc;

fn render(links: &[(&str, &str)]) -> String {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 4);
    let chrome = Chrome {
        footer_links: links
            .iter()
            .map(|(l, h)| (l.to_string(), h.to_string()))
            .collect(),
        ..Chrome::default()
    };
    let page = Page {
        path: "/".into(),
        title: "Home".into(),
        chrome: Arc::new(chrome),
        ..Page::default()
    };
    r.render(&page).unwrap().to_string()
}

#[test]
fn footer_links_render_same_site_only() {
    let h = render(&[
        ("Privacy", "/privacy"),
        ("A <b>", "/accessibility"),
        ("Off", "https://other.test/x"),
        ("Host", "//evil.test"),
        ("Js", "javascript:alert(1)"),
        (" ", "/blank"),
    ]);
    let want = "<ul class=\"li-site-links\" aria-label=\"More\">\
        <li><a href=\"/privacy\">Privacy</a></li>\
        <li><a href=\"/accessibility\">A &lt;b&gt;</a></li></ul>";
    assert!(h.contains(want), "{h}");
    for bad in ["other.test", "evil.test", "javascript:", "/blank"] {
        assert!(!h.contains(bad), "{bad}");
    }
    assert!(!render(&[]).contains("li-site-links"), "none = no list");
}
