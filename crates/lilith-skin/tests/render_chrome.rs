//! Site chrome: header + footer nav from `Page::nav`, same-origin links only, escaped
//! labels, aria-current on the page itself; the base stylesheet uses tokens only.
mod common;
use common::*;
use lilith_skin::render::{Page, Renderer, Site, BASE_CSS, PAGE_TEMPLATE};

fn render(path: &str, nav: &[(&str, &str)]) -> String {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let site = Site::new(
        "Noc<turne>",
        "https://nocturne.test",
        "/assets/islands.h.js",
    )
    .unwrap();
    let r = Renderer::new(&e, site, 4);
    let nav = nav
        .iter()
        .map(|(h, l)| (h.to_string(), l.to_string()))
        .collect();
    let pg = Page {
        path: path.into(),
        title: "T".into(),
        nav,
        ..Page::default()
    };
    r.render(&pg).unwrap().to_string()
}

#[test]
fn header_and_footer_list_safe_links_with_current_page() {
    let h = render(
        "/pricing",
        &[
            ("/features", "Features"),
            ("/pricing", "Pricing & plans"),
            ("//evil.test/x", "Evil"),
            ("javascript:alert(1)", "Js"),
            ("/x\"onmouseover=1", "Quote"),
            ("/about", "<b>About</b>"),
        ],
    );
    let header = &h[h.find("<header").unwrap()..h.find("</header>").unwrap()];
    assert!(header.contains("<a class=\"li-site-name\" href=\"/\">Noc&lt;turne&gt;</a>"));
    assert!(header.contains("<a href=\"/features\">Features</a>"));
    assert!(header.contains("<a href=\"/pricing\" aria-current=\"page\">Pricing &amp; plans</a>"));
    assert!(header.contains("&lt;b&gt;About&lt;/b&gt;"));
    for bad in ["evil.test", "javascript:", "onmouseover"] {
        assert!(!h.contains(bad), "{bad} leaked");
    }
    let footer = &h[h.find("<footer").unwrap()..h.find("</footer>").unwrap()];
    assert!(footer.contains("<a href=\"/features\">Features</a>"));
    assert!(!footer.contains("aria-current"));
    assert!(h.find("</main>").unwrap() < h.find("<footer").unwrap());
}

#[test]
fn no_nav_still_names_the_site() {
    let h = render("/", &[]);
    assert!(h.contains("class=\"li-site-name\""));
    assert!(!h.contains("<nav"));
}

/// BETA-SITE-02: the footer names the brand when one is set (escaped), else the site name;
/// the header keeps the site name either way.
#[test]
fn footer_shows_the_brand_else_the_site_name() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let foot = |brand: &str| {
        let mut site =
            Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
        site.brand = brand.into();
        let r = Renderer::new(&e, site, 4);
        let h = r.render(&Page::default()).unwrap().to_string();
        assert!(
            h.contains("href=\"/\">Nocturne</a>"),
            "header keeps the name"
        );
        h[h.find("<footer").unwrap()..h.find("</footer>").unwrap()].to_string()
    };
    assert!(foot("Moon<lit>").contains("<p>Moon&lt;lit&gt;</p>"));
    assert!(foot("").contains("<p>Nocturne</p>"), "no brand = site name");
    assert!(
        foot("  ").contains("<p>Nocturne</p>"),
        "blank brand = site name"
    );
}

#[test]
fn base_css_reads_tokens_only() {
    assert!(BASE_CSS.contains("var(--li-bg)"));
    let raw = regex_free_hex(BASE_CSS);
    assert!(raw.is_empty(), "raw colors: {raw:?}");
    for f in ["rgb(", "rgba(", "hsl(", "oklch(", "color-mix("] {
        assert!(!BASE_CSS.contains(f), "{f}");
    }
}

/// `#abc`-style hex tokens (3-8 hex digits after `#`).
fn regex_free_hex(css: &str) -> Vec<String> {
    css.match_indices('#')
        .map(|(i, _)| {
            css[i + 1..]
                .chars()
                .take_while(|c| c.is_ascii_hexdigit())
                .collect::<String>()
        })
        .filter(|h| (3..=8).contains(&h.len()))
        .collect()
}
