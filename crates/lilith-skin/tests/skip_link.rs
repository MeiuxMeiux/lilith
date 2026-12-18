//! DD-52 (WCAG 2.4.1 bypass blocks): the first thing in <body> is a "Skip to content" link to
//! `#main`, and `<main>` carries `id="main"` (tabindex -1 so the jump moves keyboard focus).
//! The base stylesheet keeps it off screen until it has focus, with a ring.
mod common;
use common::*;
use lilith_skin::render::{portal_css, portal_href, Block, Page, Renderer, Site};
use lilith_skin::render::{BASE_CSS, PAGE_TEMPLATE, PORTAL_CSS, PORTAL_ISLANDS};

fn html() -> String {
    page_with(Vec::new())
}

fn page_with(blocks: Vec<Block>) -> String {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 4);
    let pg = Page {
        path: "/".into(),
        title: "T".into(),
        nav: vec![("/about".into(), "About".into())],
        blocks,
        ..Page::default()
    };
    r.render(&pg).unwrap().to_string()
}

#[test]
fn skip_link_is_first_in_body_and_targets_main() {
    let h = html();
    let body = &h[h.find("<body>").expect("body") + 6..];
    assert!(
        body.starts_with("<a class=\"li-skip\" href=\"#main\">Skip to content</a>"),
        "{body}"
    );
    assert!(h.contains("<main id=\"main\" tabindex=\"-1\""), "{h}");
    assert_eq!(h.matches("id=\"main\"").count(), 1);
}

#[test]
fn skip_link_hides_until_focused() {
    assert!(BASE_CSS.contains(".li-skip {"), "no .li-skip rule");
    assert!(
        BASE_CSS.contains(".li-skip:focus"),
        "no .li-skip:focus rule"
    );
}

/// DD-52 (WCAG 2.5.5): chrome links, portal buttons and flavor buttons are 44 px tall on a phone.
#[test]
fn touch_targets_are_44px() {
    for rule in [
        ".li-site-footer a, .li-nav-sheet a, .li-site-header .li-site-name, .li-nav-open, .li-nav-close, .li-hh-link { min-height: 2.75rem;",
        "min-height: 2.75rem; padding: 0.375rem 0.875rem;",
        ".li-flavor-try, .li-flavor-btn, .li-flavor-star { all: unset; box-sizing: border-box; display: inline-flex; align-items: center; justify-content: center; min-height: 2.75rem; min-width: 2.75rem;",
    ] {
        let both = format!("{BASE_CSS}{PORTAL_CSS}"); // portal buttons live in the portal sheet
        assert!(both.contains(rule), "missing: {rule}");
    }
}

/// BETA-CUT follow-up: the portal islands' sheet left the base sheet; only a page that mounts a
/// portal island links it, right after the skin sheet, under a content-hashed name.
#[test]
fn portal_sheet_only_on_portal_pages() {
    assert!(!BASE_CSS.contains(".li-hh-card") && !BASE_CSS.contains(".li-waiver-flow"));
    assert!(PORTAL_CSS.contains(".li-hh-card") && portal_css().contains(".li-waiver-flow"));
    let href = portal_href();
    let hash = &href["/assets/portal.".len()..href.len() - ".css".len()];
    assert!(
        href.starts_with("/assets/portal.") && href.ends_with(".css"),
        "{href}"
    );
    assert!(
        hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "{href}"
    );
    let link = format!("<link rel=\"stylesheet\" href=\"{href}\">");
    assert!(
        !html().contains("portal."),
        "a plain page links no portal sheet"
    );
    let plain = page_with(vec![Block::Island {
        name: "nav-x".into(),
        text: "x".into(),
    }]);
    assert!(!plain.contains(&link), "a non-portal island links none");
    for n in PORTAL_ISLANDS {
        let h = page_with(vec![Block::Island {
            name: (*n).into(),
            text: "x".into(),
        }]);
        let skin = h.find("<link rel=\"stylesheet\"").expect("skin");
        let at = h
            .find(&link)
            .unwrap_or_else(|| panic!("{n}: no portal link"));
        assert!(
            at > skin && at < h.find("</head>").unwrap(),
            "{n}: after the skin sheet"
        );
        assert_eq!(h.matches(&link).count(), 1, "{n}");
    }
}
