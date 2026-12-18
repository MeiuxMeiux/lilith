//! Settings inheritance: nearest ancestor wins, child overrides parent, clear = inherit.

mod common;

use lilith_plugin_content::{Error, Kind};

#[test]
fn resolves_nearest_ancestor() {
    let (t, _) = common::tree_at(1_000);
    let area = t.create(None, Kind::Area, "journal", "").unwrap();
    let page = t.create(Some(&area.id), Kind::Page, "night", "").unwrap();
    let post = t.create(Some(&page.id), Kind::Post, "first", "").unwrap();
    t.set_setting(&area.id, "comments", "on").unwrap();
    t.set_setting(&area.id, "theme", "dusk").unwrap();
    t.set_setting(&page.id, "comments", "off").unwrap();

    let c = t.setting(&post.id, "comments").unwrap().unwrap();
    assert_eq!(
        (c.value.as_str(), c.from.as_str()),
        ("off", page.id.as_str())
    );
    let th = t.setting(&post.id, "theme").unwrap().unwrap();
    assert_eq!(
        (th.value.as_str(), th.from.as_str()),
        ("dusk", area.id.as_str())
    );
    assert_eq!(t.setting(&post.id, "missing").unwrap(), None);

    // The child overrides; clearing makes it inherit again.
    t.set_setting(&post.id, "theme", "dawn").unwrap();
    assert_eq!(t.setting(&post.id, "theme").unwrap().unwrap().value, "dawn");
    t.clear_setting(&post.id, "theme").unwrap();
    assert_eq!(t.setting(&post.id, "theme").unwrap().unwrap().value, "dusk");

    let all = t.settings(&post.id).unwrap();
    assert_eq!(all["comments"].value, "off");
    assert_eq!(all["theme"].from, area.id);
}

#[test]
fn inheritance_follows_moves_and_rejects_bad_keys() {
    let (t, _) = common::tree_at(1_000);
    let a = t.create(None, Kind::Area, "a", "").unwrap();
    let b = t.create(None, Kind::Area, "b", "").unwrap();
    let p = t.create(Some(&a.id), Kind::Page, "p", "").unwrap();
    t.set_setting(&a.id, "layout", "wide").unwrap();
    t.set_setting(&b.id, "layout", "narrow").unwrap();
    assert_eq!(t.setting(&p.id, "layout").unwrap().unwrap().value, "wide");
    t.move_to(&p.id, Some(&b.id), None).unwrap();
    assert_eq!(t.setting(&p.id, "layout").unwrap().unwrap().value, "narrow");
    assert!(matches!(
        t.set_setting(&p.id, "Bad Key", "x"),
        Err(Error::BadKey(_))
    ));
    assert!(matches!(
        t.set_setting("nope", "k", "x"),
        Err(Error::NotFound(_))
    ));
}
