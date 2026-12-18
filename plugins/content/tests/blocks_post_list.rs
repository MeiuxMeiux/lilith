//! `post_list`: hidden posts never list; newest first; real `?page=n` links; tag filter;
//! reading time; prev/next by date; post page feed link + Article JSON-LD; bad shapes.
mod common;

use common::disc::{site, Site, SECRETS};
use lilith_plugin_content::blocks::post_list::{post_page, query::minutes, PostList};
use lilith_plugin_content::discover::Base;
use lilith_skin::render::posts::{PostList as SkinList, PostPage};
use serde_json::json;

fn block(v: serde_json::Value) -> PostList {
    serde_json::from_value(v).unwrap()
}

fn fill(s: &Site, b: &PostList, n: u32, tag: Option<&str>) -> SkinList {
    let now = s.clock.now();
    let r = s.store.read(|c| Ok(b.fill(c, n, tag, now)));
    r.unwrap().unwrap()
}

fn titles(l: &SkinList) -> Vec<&str> {
    l.items.iter().map(|c| c.title.as_str()).collect()
}

/// Notes area plus three more published posts (five visible, newest last added).
fn bigger() -> Site {
    let s = site();
    for i in 1..=3 {
        let (slug, title) = (format!("night-{i}"), format!("Night {i}"));
        let id = s.post(&s.notes, &slug, &title, "Lanterns.");
        s.publish(&id);
    }
    s
}

#[test]
fn hidden_posts_never_list_and_order_is_newest_first() {
    let s = bigger();
    let l = fill(&s, &block(json!({"area": "notes"})), 1, None);
    assert_eq!(
        titles(&l),
        ["Night 3", "Night 2", "Night 1", "Moth hour", "First light"]
    );
    let html = l.html();
    for bad in SECRETS {
        assert!(!html.contains(bad), "leaked {bad}");
    }
    let lab = fill(&s, &block(json!({"area": "lab"})), 1, None);
    assert!(lab.items.is_empty());
}

#[test]
fn pagination_has_real_links_and_clamps() {
    let s = bigger();
    let b = block(json!({"area": "notes", "page_size": 2}));
    let p2 = fill(&s, &b, 2, None);
    assert_eq!(titles(&p2), ["Night 1", "Moth hour"]);
    assert_eq!(p2.page, 2);
    let hrefs: Vec<&str> = p2.pages.iter().map(|p| p.1.as_str()).collect();
    assert_eq!(hrefs, ["/notes", "/notes?page=2", "/notes?page=3"]);
    let h = p2.html();
    assert!(h.contains("<a href=\"/notes\" rel=\"prev\">1</a>"));
    assert!(h.contains("<a href=\"/notes?page=3\" rel=\"next\">3</a>"));
    assert_eq!(fill(&s, &b, 99, None).page, 3, "past the end clamps");
    assert_eq!(titles(&fill(&s, &b, 0, None)), ["Night 3", "Night 2"]);
}

#[test]
fn tag_filter_from_block_or_request() {
    let s = bigger();
    s.disc.tag(&s.first, "Moon").unwrap();
    let moon = block(json!({"area": "notes", "tag": "moon"}));
    let own = fill(&s, &moon, 1, Some("other"));
    assert_eq!(titles(&own), ["First light"]);
    let req = fill(&s, &block(json!({"area": "notes"})), 1, Some("MOON"));
    assert_eq!(titles(&req), ["First light"]);
    assert_eq!(req.pages[0].1, "/notes?tag=moon");
    assert_eq!(req.items[0].tags[0].1, "/notes?tag=moon");
    s.disc.untag(&s.first, "Moon").unwrap();
    assert!(fill(&s, &moon, 1, None).items.is_empty());
}

#[test]
fn reading_time_and_excerpt() {
    let m = |n: usize| minutes(&"w ".repeat(n));
    assert_eq!((m(0), m(200), m(201)), (1, 1, 2));
    let s = site();
    let l = fill(&s, &block(json!({"area": "notes"})), 1, None);
    let c = &l.items[0];
    assert_eq!((c.excerpt.as_str(), c.minutes), ("Lanterns and moths.", 1));
    assert!(c.date.len() == 10 && c.at.ends_with('Z'));
}

fn page(s: &Site, id: &str) -> Option<PostPage> {
    let base = Base::parse("https://nocturne.test").unwrap();
    let now = s.clock.now();
    let r = s
        .store
        .read(|c| Ok(post_page(c, &base, "Nocturne", "notes", id, now, None)));
    r.unwrap().unwrap()
}

#[test]
fn post_page_prev_next_and_head() {
    let s = site();
    let p = page(&s, &s.first).unwrap();
    assert_eq!(p.prev, None);
    let head = p.head();
    assert_eq!(p.next.unwrap().0, "/notes/moth-hour");
    assert_eq!(p.url, "https://nocturne.test/notes/first-light");
    assert_eq!(p.feed, "https://nocturne.test/p/content/area/notes/rss.xml");
    assert!(head.contains("rel=\"alternate\"") && head.contains("\"@type\":\"Article\""));
    assert!(page(&s, &s.draft).is_none() && page(&s, &s.gone).is_none());
}

#[test]
fn cover_setting_flows_to_cards() {
    let s = site();
    let cover = json!({"src": "/p/media/01M/w800", "alt": "Moon", "width": 800, "height": 450});
    s.tree
        .set_setting(&s.first, "cover", &cover.to_string())
        .unwrap();
    let l = fill(&s, &block(json!({"area": "notes"})), 1, None);
    let c = l.items[1].cover.as_ref().unwrap();
    assert_eq!((c.width, c.height, c.focus), (800, 450, (50, 50)));
    assert!(l.html().contains("width=\"800\" height=\"450\""));
}

#[test]
fn bad_shapes_refused() {
    assert!(block(json!({"area": "notes"})).ok());
    for bad in BAD.split('|') {
        assert!(!block(serde_json::from_str(bad).unwrap()).ok(), "{bad}");
    }
}

const BAD: &str = r#"{"area":"../etc"}|{"area":"Notes"}|{"area":"notes","page_size":0}|{"area":"notes","page_size":51}|{"area":"notes","tag":"a b"}"#;
