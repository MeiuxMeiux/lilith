//! UI review 2026-12-15 #3/#5: a bare page (the curtain teaser) wears the header name and
//! the footer copy, socials and contact, but no main nav, no Menu sheet, no footer page
//! links and no "Report a problem" link: under the curtain every one of them leads back
//! to the teaser. Bare and full renders of one path are cached apart.
mod common;
use common::*;
use lilith_skin::render::{Chrome, Page, Renderer, Site, PAGE_TEMPLATE};
use std::sync::Arc;

fn page(bare: bool) -> Page {
    let chrome = Chrome {
        socials: vec![("Bandcamp".into(), "https://nocturne.example/b".into())],
        footer_links: vec![("Privacy".into(), "/privacy".into())],
        ..Chrome::default()
    };
    Page {
        path: "/coming-soon".into(),
        title: "Soon".into(),
        nav: vec![("/about".into(), "About".into())],
        report_link: true,
        bare,
        chrome: Arc::new(chrome),
        ..Page::default()
    }
}

#[test]
fn bare_page_drops_every_link_back_into_the_site() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 8);
    let bare = r.render(&page(true)).unwrap().to_string();
    for gone in [
        "<nav",
        "li-nav-open",
        "href=\"/about\"",
        "href=\"/privacy\"",
        "li-report-link",
    ] {
        assert!(!bare.contains(gone), "{gone} in {bare}");
    }
    assert!(bare.contains("class=\"li-site-name\" href=\"/\""), "{bare}");
    assert!(bare.contains("Bandcamp"), "socials stay: {bare}");

    let full = r.render(&page(false)).unwrap().to_string();
    for kept in [
        "<nav",
        "href=\"/about\"",
        "href=\"/privacy\"",
        "li-report-link",
    ] {
        assert!(
            full.contains(kept),
            "{kept} missing (cache kept the bare page?)"
        );
    }
    assert!(
        !r.render(&page(true)).unwrap().contains("<nav"),
        "bare cached apart"
    );
}
