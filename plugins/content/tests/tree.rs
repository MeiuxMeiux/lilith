//! Tree shape: slugs unique per parent (case-folded), ordering, cycle-safe moves.

mod common;

use lilith_plugin_content::{Error, Kind};

#[test]
fn slug_is_unique_per_parent_case_folded() {
    let (t, _) = common::tree_at(1_000);
    let area = t.create(None, Kind::Area, "journal", "Journal").unwrap();
    t.create(Some(&area.id), Kind::Post, "Moon-Notes", "")
        .unwrap();
    let dup = t.create(Some(&area.id), Kind::Post, "moon-notes", "");
    assert!(matches!(dup, Err(Error::SlugTaken { .. })), "{dup:?}");
    // Same slug under another parent (or the root) is fine.
    t.create(None, Kind::Page, "moon-notes", "").unwrap();
    let found = t.child_by_slug(Some(&area.id), "MOON-NOTES").unwrap();
    assert_eq!(found.unwrap().slug, "Moon-Notes");
    assert!(matches!(
        t.create(None, Kind::Page, "a b", ""),
        Err(Error::BadSlug(_))
    ));
    assert!(matches!(
        t.create(None, Kind::Page, "", ""),
        Err(Error::BadSlug(_))
    ));
}

#[test]
fn rename_and_move_keep_slugs_unique() {
    let (t, _) = common::tree_at(1_000);
    let a = t.create(None, Kind::Area, "a", "").unwrap();
    let b = t.create(None, Kind::Area, "b", "").unwrap();
    let x = t.create(Some(&a.id), Kind::Page, "about", "").unwrap();
    let y = t.create(Some(&b.id), Kind::Page, "About", "").unwrap();
    let r = t.move_to(&y.id, Some(&a.id), None);
    assert!(matches!(r, Err(Error::SlugTaken { .. })), "{r:?}");
    assert_eq!(t.get(&y.id).unwrap().parent.as_deref(), Some(b.id.as_str()));
    let r = t.rename(&x.id, "a");
    assert!(r.is_ok(), "{r:?}");
    let r = t.rename(&b.id, "A");
    assert!(matches!(r, Err(Error::SlugTaken { .. })), "{r:?}");
}

#[test]
fn move_cannot_create_a_cycle() {
    let (t, _) = common::tree_at(1_000);
    let area = t.create(None, Kind::Area, "docs", "").unwrap();
    let page = t.create(Some(&area.id), Kind::Page, "guide", "").unwrap();
    let sec = t
        .create(Some(&page.id), Kind::Section, "intro", "")
        .unwrap();
    for target in [&sec.id, &page.id, &area.id] {
        let r = t.move_to(&area.id, Some(target), None);
        assert!(matches!(r, Err(Error::Cycle { .. })), "{r:?}");
    }
    let r = t.move_to(&page.id, Some(&sec.id), None);
    assert!(matches!(r, Err(Error::Cycle { .. })), "{r:?}");
    // Nothing moved; a legal move still works.
    assert_eq!(t.get(&area.id).unwrap().parent, None);
    let moved = t.move_to(&sec.id, None, Some(0)).unwrap();
    assert_eq!((moved.parent, moved.position), (None, 0));
    assert!(matches!(
        t.move_to("nope", None, None),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn ordering_reorder_and_gaps() {
    let (t, _) = common::tree_at(1_000);
    let root = t.create(None, Kind::Area, "site", "").unwrap();
    let ids: Vec<String> = ["one", "two", "three"]
        .iter()
        .map(|s| t.create(Some(&root.id), Kind::Page, s, "").unwrap().id)
        .collect();
    let slugs = |p: &str| -> Vec<String> {
        t.children(Some(p))
            .unwrap()
            .into_iter()
            .map(|n| n.slug)
            .collect()
    };
    assert_eq!(slugs(&root.id), ["one", "two", "three"]);
    t.reorder(&ids[2], 0).unwrap();
    assert_eq!(slugs(&root.id), ["three", "one", "two"]);
    t.reorder(&ids[2], 99).unwrap();
    assert_eq!(slugs(&root.id), ["one", "two", "three"]);
    let other = t.create(None, Kind::Area, "other", "").unwrap();
    t.move_to(&ids[0], Some(&other.id), None).unwrap();
    let pos: Vec<i64> = t
        .children(Some(&root.id))
        .unwrap()
        .iter()
        .map(|n| n.position)
        .collect();
    assert_eq!(pos, [0, 1], "gap closed after a move out");
}
