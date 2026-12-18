//! Product head links: a product's icon, apple-touch-icon and manifest links land in every
//! page head (the product's own `page.html` included); unset = the head is unchanged.
mod common;
use common::*;
use lilith_skin::render::{Chrome, Page, Renderer, Site, PAGE_TEMPLATE};
use std::sync::Arc;

fn site() -> Site {
    Site::new("Nocturne", "https://nocturne.test", "/assets/islands.h.js").unwrap()
}

fn page(path: &str, links: &[(&str, &str)]) -> Page {
    let chrome = Chrome {
        head_links: links
            .iter()
            .map(|(r, h)| (r.to_string(), h.to_string()))
            .collect(),
        ..Chrome::default()
    };
    Page {
        path: path.into(),
        title: "Runs".into(),
        chrome: Arc::new(chrome),
        ..Page::default()
    }
}

#[test]
fn unset_leaves_the_head_alone() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let r = Renderer::new(&e, site(), 4);
    let h = r.render(&page("/runs", &[])).unwrap();
    for none in ["rel=\"icon\"", "apple-touch-icon", "rel=\"manifest\""] {
        assert!(!h.contains(none), "{none}");
    }
}

#[test]
fn set_links_render_on_every_page_escaped_and_same_site_only() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[("page.html", PAGE_TEMPLATE)]);
    let r = Renderer::new(&e, site(), 4);
    let links = [
        ("icon", "/brand/favicon.svg"),
        ("icon", "/brand/icon-32.png"),
        ("apple-touch-icon", "/brand/icon-180.png"),
        ("manifest", "/site.webmanifest"),
        ("icon", "https://elsewhere.test/x.svg"),
        ("icon", "//elsewhere.test/x.svg"),
        ("icon", "javascript:alert(1)"),
        ("stylesheet", "/evil.css"),
        ("icon", "/a\"b.svg"),
    ];
    for path in ["/", "/runs", "/runs/late"] {
        let h = r.render(&page(path, &links)).unwrap();
        let head = h.split("</head>").next().unwrap();
        for want in [
            "<link rel=\"icon\" href=\"/brand/favicon.svg\" type=\"image/svg+xml\">",
            "<link rel=\"icon\" href=\"/brand/icon-32.png\" type=\"image/png\">",
            "<link rel=\"apple-touch-icon\" href=\"/brand/icon-180.png\" type=\"image/png\">",
            "<link rel=\"manifest\" href=\"/site.webmanifest\">",
        ] {
            assert!(head.contains(want), "{path}: {want}");
        }
        for drop in ["elsewhere", "javascript", "evil.css", "a\"b", "a&quot;b"] {
            assert!(!h.contains(drop), "{path}: {drop}");
        }
    }
}

#[test]
fn a_product_page_template_wears_them() {
    let t = tempfile::tempdir().unwrap();
    let own = "<html><head>{{ head|safe }}</head><body>{{ body|safe }}</body></html>";
    let e = engine(t.path(), &[("page.html", own)]);
    let r = Renderer::new(&e, site(), 4);
    let h = r
        .render(&page("/", &[("manifest", "/site.webmanifest")]))
        .unwrap();
    assert!(h.contains("<link rel=\"manifest\" href=\"/site.webmanifest\">"));
}
