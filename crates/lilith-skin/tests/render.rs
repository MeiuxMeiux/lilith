mod common;
use common::*;
use lilith_skin::render::{Block, Page, Renderer, Site, PAGE_TEMPLATE};
use std::path::Path;

fn setup(t: &Path) -> lilith_skin::Engine {
    engine(t, &[("page.html", PAGE_TEMPLATE)])
}
fn site() -> Site {
    Site::new(
        "Nocturne",
        "https://nocturne.test/",
        "/assets/islands.abc123.js",
    )
    .unwrap()
}
fn page(path: &str, tags: &[&str], blocks: Vec<Block>) -> Page {
    Page {
        path: path.into(),
        title: "T".into(),
        description: "D".into(),
        blocks,
        tags: tags.iter().map(|s| s.to_string()).collect(),
        ..Page::default()
    }
}
fn p(text: &str) -> Block {
    Block::Paragraph { text: text.into() }
}

/// Fixture page (kind/heading/body/items) -> typed blocks.
fn fixture(name: &str) -> Page {
    let raw = std::fs::read_to_string(repo().join(format!("fixtures/nocturne/pages/{name}.toml")))
        .unwrap();
    let v: toml::Value = toml::from_str(&raw).unwrap();
    let s = |v: &toml::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut blocks = vec![];
    for b in v["blocks"].as_array().unwrap() {
        let level = if s(b, "kind") == "hero" { 1 } else { 2 };
        blocks.push(Block::Heading {
            level,
            text: s(b, "heading"),
        });
        if b.get("body").is_some() {
            blocks.push(p(&s(b, "body")));
        }
        if let Some(items) = b.get("items").and_then(|i| i.as_array()) {
            let items = items
                .iter()
                .map(|i| i.as_str().unwrap().to_string())
                .collect();
            blocks.push(Block::List {
                ordered: false,
                items,
            });
        }
        if s(b, "kind") == "cta" {
            blocks.push(Block::Cta {
                label: "Start".into(),
                href: "/pricing".into(),
            });
        }
    }
    blocks.push(Block::Island {
        name: "theme-toggle".into(),
        text: "Theme: dark".into(),
    });
    let mut pg = page(&format!("/{}", s(&v, "slug")), &["pages"], blocks);
    pg.title = s(&v, "title");
    pg.description = s(&v, "summary");
    pg
}

#[test]
fn nocturne_pages_render_complete_html_without_js() {
    let t = tempfile::tempdir().unwrap();
    let e = setup(t.path());
    let r = Renderer::new(&e, site(), 16);
    for n in [
        "home",
        "about",
        "changelog",
        "contact",
        "features",
        "pricing",
    ] {
        let pg = fixture(n);
        let h = r.render(&pg).unwrap();
        assert!(
            h.starts_with("<!doctype html>") && h.ends_with("</html>"),
            "{n}"
        );
        assert!(h.contains(&format!("<title>{}</title>", pg.title)), "{n}");
        assert_eq!(
            h.matches("<h1").count(),
            1,
            "{n}: exactly one h1 (DOGFOOD-03)"
        );
        assert!(
            h.contains("<div data-island=\"theme-toggle\"><p>Theme: dark</p></div>"),
            "{n}"
        );
        assert!(h.contains("<script type=\"module\" src=\"/assets/islands.abc123.js\"></script>"));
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
        assert!(!h.contains("http://") && h.matches("https://").all(|_| true));
        assert!(
            h.contains("rel=\"canonical\" href=\"https://nocturne.test/"),
            "{n}"
        );
    }
    let home = r.render(&fixture("home")).unwrap();
    assert!(home.contains("Focus after dark") && home.contains("href=\"/pricing\""));
}

#[test]
/// DS-80: `<html>`/`<main>` carry the motion islands, so even a plain page loads the
/// islands module, once, as an external file.
fn plain_page_loads_the_islands_module_once() {
    let t = tempfile::tempdir().unwrap();
    let e = setup(t.path());
    let r = Renderer::new(&e, site(), 4);
    let h = r.render(&page("/x", &[], vec![p("hi")])).unwrap();
    assert_eq!(h.matches("type=\"module\"").count(), 1, "{h}");
}
