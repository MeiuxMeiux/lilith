//! DS-06: settings chrome on a page: the default renders exactly as before; set fields
//! show escaped, unsafe links are dropped, and extra JSON-LD nodes form one `@graph`.
mod common;
use common::*;
use lilith_skin::render::{jsonld, Chrome, Page, Renderer, Site, PAGE_TEMPLATE};
use serde_json::json;
use std::sync::Arc;

fn site() -> Site {
    let mut s = Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap();
    s.footer_blurb = "From brand.toml".into();
    s
}

fn page(chrome: Chrome) -> Page {
    let nav = vec![("/about".to_string(), "About".to_string())];
    Page {
        path: "/about".into(),
        title: "About".into(),
        nav,
        chrome: Arc::new(chrome),
        ..Page::default()
    }
}

#[test]
fn default_chrome_changes_nothing() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let r = Renderer::new(&e, site(), 4);
    let h = r.render(&page(Chrome::default())).unwrap();
    assert!(h.contains("<a class=\"li-site-name\" href=\"/\">Nocturne</a>"));
    assert!(h.contains("<p class=\"li-site-blurb\">From brand.toml</p>"));
    for none in ["li-site-social", "li-site-contact", "@graph", "li-name-"] {
        assert!(!h.contains(none), "{none}");
    }
    assert_eq!(
        jsonld(&r.site, &page(Chrome::default()))["@type"],
        "WebPage"
    );
}

#[test]
fn set_chrome_renders_escaped_and_drops_unsafe_links() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let r = Renderer::new(&e, site(), 4);
    let s = |a: &str, b: &str| (a.to_string(), b.to_string());
    let c = Chrome {
        name: "Noc<turne>".into(),
        name_style: "upper".into(),
        blurb: "Late sets".into(),
        socials: vec![
            s("Instagram", "https://instagram.com/n"),
            s("Bad", "javascript:alert(1)"),
            s("Plain", "http://x.test"),
        ],
        contact: vec![
            s("a@b.test", "mailto:a@b.test"),
            s("+1 555", "tel:+1555"),
            s("Leeds", ""),
            s("Evil", "tel:1;x"),
        ],
        ld: vec![json!({"@type": "Person", "name": "N"})],
        ..Chrome::default()
    };
    let pg = page(c);
    let h = r.render(&pg).unwrap();
    assert!(
        h.contains("<a class=\"li-site-name li-name-upper\" href=\"/\">Noc&lt;turne&gt;</a>"),
        "{h}"
    );
    assert!(
        h.contains("<p>Noc&lt;turne&gt;</p><p class=\"li-site-blurb\">Late sets</p>"),
        "{h}"
    );
    assert!(h.contains("<ul class=\"li-site-social\" aria-label=\"Social\"><li><a href=\"https://instagram.com/n\" rel=\"me noopener\">Instagram</a></li></ul>"), "{h}");
    assert!(!h.contains("javascript") && !h.contains("http://x.test"));
    let addr = "<address class=\"li-site-contact\"><a href=\"mailto:a@b.test\">a@b.test</a><a href=\"tel:+1555\">+1 555</a><span>Leeds</span><span>Evil</span></address>";
    assert!(h.contains(addr), "{h}");
    let v = jsonld(&r.site, &pg);
    assert_eq!(v["@context"], "https://schema.org");
    assert_eq!(v["@graph"][0]["@type"], "WebPage");
    assert!(v["@graph"][0].get("@context").is_none());
    assert_eq!(v["@graph"][1]["@type"], "Person");
    let bad = Chrome {
        name_style: "x\" onload=".into(),
        ..Chrome::default()
    };
    assert!(!r
        .render(&Page {
            path: "/b".into(),
            ..page(bad)
        })
        .unwrap()
        .contains("onload"));
}

#[test]
fn owner_motion_default_rides_on_html_and_only_known_levels() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let r = Renderer::new(&e, site(), 4);
    let at = |m: &str, p: &str| {
        let c = Chrome {
            motion: m.into(),
            ..Chrome::default()
        };
        r.render(&Page {
            path: p.into(),
            ..page(c)
        })
        .unwrap()
    };
    for (i, lv) in ["full", "calm", "off"].iter().enumerate() {
        let h = at(lv, &format!("/m{i}"));
        let want = format!("data-island=\"motion-transition\" data-li-motion-default=\"{lv}\">");
        assert!(h.contains(&want), "{h}");
    }
    for (i, bad) in ["", "skin", "x\" onload=", "FULL"].iter().enumerate() {
        assert!(
            !at(bad, &format!("/b{i}")).contains("motion-default"),
            "{bad}"
        );
    }
}

#[test]
fn contact_site_path_links_but_never_another_host() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let r = Renderer::new(&e, site(), 4);
    let s = |a: &str, b: &str| (a.to_string(), b.to_string());
    let contact = vec![s("Book", "/book"), s("H", "//e.test"), s("S", "/\\e.test")];
    let h = r
        .render(&page(Chrome {
            contact,
            ..Chrome::default()
        }))
        .unwrap();
    let addr = "<address class=\"li-site-contact\"><a href=\"/book\">Book</a><span>H</span><span>S</span></address>";
    assert!(h.contains(addr), "{h}");
}
