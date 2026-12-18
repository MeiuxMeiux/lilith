//! Header nav sheet: one Menu control (a `#li-nav` fragment link, so it works without JS)
//! and the same links inside the sheet wrapper; the header's `nav` island pulls in the
//! islands loader; no nav = no control, no island, no script. CSS stays token-only.
mod common;
use common::*;
use lilith_skin::render::{Page, Renderer, Site, BASE_CSS, PAGE_TEMPLATE};

fn render(nav: &[(&str, &str)]) -> String {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    let r = Renderer::new(&e, site, 4);
    let pg = Page {
        path: "/gigs".into(),
        title: "Gigs".into(),
        nav: nav
            .iter()
            .map(|(h, l)| (h.to_string(), l.to_string()))
            .collect(),
        ..Page::default()
    };
    r.render(&pg).unwrap().to_string()
}

fn header(h: &str) -> &str {
    &h[h.find("<header").unwrap()..h.find("</header>").unwrap()]
}

#[test]
fn nav_has_one_menu_control_and_a_sheet_holding_every_link() {
    let h = render(&[("/", "Home"), ("/gigs", "Gigs"), ("/book", "Book")]);
    let head = header(&h);
    assert!(head.contains(
        "<nav class=\"li-site-nav\" id=\"li-nav\" aria-label=\"Main\" data-island=\"nav\">"
    ));
    assert_eq!(head.matches("class=\"li-nav-open\"").count(), 1);
    assert!(head.contains(
        "href=\"#li-nav\" aria-controls=\"li-nav-sheet\" aria-expanded=\"false\">Menu</a>"
    ));
    let sheet = &head[head.find("id=\"li-nav-sheet\"").unwrap()..];
    assert!(sheet.contains("class=\"li-nav-close\""));
    assert!(sheet.contains("<a href=\"/gigs\" aria-current=\"page\">Gigs</a>"));
    assert_eq!(sheet.matches("<li>").count(), 3);
    assert!(h.contains("<script type=\"module\" src=\"/assets/islands.h.js\"></script>"));
}

#[test]
fn no_nav_means_no_menu_island() {
    let h = render(&[]);
    assert!(!h.contains("li-nav-open") && !h.contains("data-island=\"nav\""));
    // DS-80: the page motion markers still load the islands module.
    assert_eq!(h.matches("type=\"module\"").count(), 1);
}

#[test]
fn sheet_css_is_token_only_thin_scrolled_and_motion_gated() {
    let css = &BASE_CSS[BASE_CSS.find("li-nav-open").expect("nav.css served")..];
    assert!(css.contains("scrollbar-width: thin") && css.contains("overscroll-behavior: contain"));
    assert!(css.contains("@media (min-width: 48rem) { .li-nav-sheet { display: contents; } }"));
    let anim = css.find("animation:").unwrap();
    assert!(css[..anim]
        .rfind("prefers-reduced-motion: no-preference")
        .is_some());
    for raw in ["#fff", "#000", "rgb(", "hsl("] {
        assert!(!css.contains(raw), "raw color {raw}");
    }
}
