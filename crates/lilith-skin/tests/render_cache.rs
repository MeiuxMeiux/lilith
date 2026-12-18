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
fn p(text: &str) -> Block {
    Block::Paragraph { text: text.into() }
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

#[test]
fn cache_hit_then_publish_evicts_exactly_dependents() {
    let t = tempfile::tempdir().unwrap();
    let e = setup(t.path());
    let r = Renderer::new(&e, site(), 16);
    let (a, b, c) = (
        page("/a", &["post:1", "nav"], vec![p("a")]),
        page("/b", &["post:2"], vec![p("b")]),
        page("/c", &["nav"], vec![p("c")]),
    );
    let first = r.render(&a).unwrap();
    for x in [&b, &c] {
        r.render(x).unwrap();
    }
    assert!(
        std::sync::Arc::ptr_eq(&first, &r.render(&a).unwrap()),
        "hit"
    );
    assert_eq!(r.publish(&["nav"]), 2);
    assert_eq!(r.cached(), 1);
    assert_eq!(r.publish(&["nope"]), 0);
    assert!(
        !std::sync::Arc::ptr_eq(&first, &r.render(&a).unwrap()),
        "rebuilt"
    );
}

#[test]
fn cache_is_bounded_and_keyed_by_skin() {
    let t = tempfile::tempdir().unwrap();
    let e = engine(t.path(), &[]);
    let r = Renderer::new(&e, site(), 3);
    for i in 0..10 {
        r.render(&page(&format!("/p{i}"), &[], vec![p("x")]))
            .unwrap();
    }
    assert_eq!(r.cached(), 3);
    let before = r.render(&page("/p9", &[], vec![p("x")])).unwrap();
    let d = skin(t.path(), "paper", &[("page.html", "paper:{{ title }}")]);
    assert!(e.activate_dir(&d).is_none());
    let after = r.render(&page("/p9", &[], vec![p("x")])).unwrap();
    assert_ne!(before, after);
    assert_eq!(&*after, "paper:T");
    assert_eq!(&*before, "default:nocturne");
}
