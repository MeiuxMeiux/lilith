//! Hand edits survive regeneration; regeneration never deletes; publishing freezes.

use crate::common;

use common::{LOG, SYNC, UNDO};
use lilith_plugin_changelog::Error;

fn entry_text(l: &lilith_plugin_changelog::Changelog, id: &str) -> Option<String> {
    let rels = l.releases(false).unwrap();
    rels.into_iter()
        .flat_map(|r| r.entries)
        .find(|e| e.id == id)
        .map(|e| e.text)
}

#[test]
fn hand_edit_survives_regenerate() {
    let l = common::seeded("cl-edit");
    l.edit(UNDO, Some("Undo keeps your cursor in place"))
        .unwrap();
    l.regenerate(LOG).unwrap();
    // A changed commit message regenerates the entry; the override still wins.
    let changed = LOG.replace("keep the cursor after *undo*", "keep cursor on undo");
    l.regenerate(&changed).unwrap();
    assert_eq!(
        entry_text(&l, UNDO).unwrap(),
        "Undo keeps your cursor in place"
    );
    let md = l.markdown(false).unwrap();
    assert!(
        md.contains("editor: Undo keeps your cursor in place"),
        "{md}"
    );
    l.edit(UNDO, None).unwrap();
    assert_eq!(entry_text(&l, UNDO).unwrap(), "keep cursor on undo");
}

#[test]
fn hidden_entries_stay_hidden_after_regenerate() {
    let l = common::seeded("cl-hide");
    l.hide(SYNC, true).unwrap();
    l.regenerate(LOG).unwrap();
    assert!(entry_text(&l, SYNC).is_none());
    l.hide(SYNC, false).unwrap();
    assert!(entry_text(&l, SYNC).is_some());
}

#[test]
fn missing_entries_are_superseded_not_deleted_and_come_back() {
    let l = common::seeded("cl-super");
    let (head, rest) = LOG.split_once("commit 8e0d").unwrap();
    assert!(head.contains("offline queue"));
    let r = l.regenerate(&format!("commit 8e0d{rest}")).unwrap();
    assert_eq!(r.superseded, 1);
    assert!(entry_text(&l, SYNC).is_none());
    // The row and its override are kept: the entry returns with the edit intact.
    l.regenerate(LOG).unwrap();
    assert!(entry_text(&l, SYNC).is_some());
}

#[test]
fn edits_survive_supersede_and_return() {
    let l = common::seeded("cl-super-edit");
    l.edit(SYNC, Some("Offline drafts")).unwrap();
    let (_, rest) = LOG.split_once("commit 8e0d").unwrap();
    l.regenerate(&format!("commit 8e0d{rest}")).unwrap();
    l.regenerate(LOG).unwrap();
    assert_eq!(entry_text(&l, SYNC).unwrap(), "Offline drafts");
}

#[test]
fn published_releases_are_frozen() {
    let l = common::seeded("cl-frozen");
    l.publish("v0.2.0").unwrap();
    l.publish("v0.2.0").unwrap();
    assert!(matches!(l.edit(UNDO, Some("x")), Err(Error::Published(v)) if v == "v0.2.0"));
    assert!(matches!(l.hide(UNDO, true), Err(Error::Published(_))));
    let changed = LOG.replace("keep the cursor after *undo*", "rewritten");
    let r = l.regenerate(&changed).unwrap();
    assert_eq!(r.superseded, 0);
    assert_eq!(
        entry_text(&l, UNDO).unwrap(),
        "keep the cursor after *undo*"
    );
}

#[test]
fn bad_edits_are_refused() {
    let l = common::seeded("cl-bad");
    assert!(matches!(l.edit("nope", Some("x")), Err(Error::NoEntry(_))));
    assert!(matches!(l.edit(UNDO, Some("  ")), Err(Error::Bad(_))));
    assert!(matches!(l.edit(UNDO, Some("a\u{7}b")), Err(Error::Bad(_))));
    assert!(matches!(
        l.edit(UNDO, Some(&"x".repeat(201))),
        Err(Error::Bad(_))
    ));
    assert!(matches!(l.publish("unreleased"), Err(Error::Bad(_))));
    assert!(matches!(l.publish("v9.9.9"), Err(Error::NoRelease(_))));
    assert!(matches!(l.regenerate("garbage\n"), Err(Error::Log(_))));
}
