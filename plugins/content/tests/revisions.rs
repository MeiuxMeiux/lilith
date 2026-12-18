//! Revisions: append-only history, restore-as-new, typed refusals roll back, golden diff.

mod common;

use std::sync::Arc;

use lilith_plugin_content::{Kind, RevError, Revisions, Tree};
use serde_json::json;

fn setup() -> (Tree, Revisions, common::Manual, String) {
    let store = common::store();
    let clock = common::Manual(Arc::new(std::sync::atomic::AtomicI64::new(1_000)));
    let c = clock.clone();
    let clk: lilith_plugin_content::Clock = Arc::new(move || c.now());
    let tree = Tree::new(store.clone(), clk.clone());
    let revs = Revisions::new(store, clk);
    let node = tree.create(None, Kind::Page, "about", "About").unwrap().id;
    (tree, revs, clock, node)
}

#[test]
fn restore_creates_new_revision_history_unchanged() {
    let (_t, revs, clock, node) = setup();
    let v1 = vec![json!({"kind": "heading", "level": 1, "text": "First"})];
    let v2 = vec![json!({"kind": "heading", "level": 1, "text": "Second"})];
    assert_eq!(revs.save(&node, &v1, "owner").unwrap().rev, 1);
    clock.advance(10);
    assert_eq!(revs.save(&node, &v2, "editor").unwrap().rev, 2);
    let before = revs.history(&node).unwrap();

    clock.advance(10);
    let r3 = revs.restore(&node, 1, "owner").unwrap();
    assert_eq!(
        (r3.rev, r3.restored_from, r3.created_at),
        (3, Some(1), 1_020)
    );
    assert_eq!(r3.blocks, v1);

    let after = revs.history(&node).unwrap();
    assert_eq!(after.len(), 3);
    assert_eq!(&after[..2], &before[..], "history rewritten");
    assert_eq!(after[2], r3);
}

#[test]
fn refusals_are_typed_and_write_nothing() {
    let (_t, revs, _c, node) = setup();
    let ok = vec![json!({"kind": "quote", "text": "q"})];
    assert!(matches!(
        revs.save("nope", &ok, "o"),
        Err(RevError::NodeNotFound(_))
    ));
    assert!(matches!(
        revs.restore(&node, 7, "o"),
        Err(RevError::NotFound { rev: 7, .. })
    ));
    assert!(matches!(
        revs.save(&node, &[json!({"text": "no kind"})], "o"),
        Err(RevError::BadBody(_))
    ));
    assert!(matches!(
        revs.save(&node, &[json!(5)], "o"),
        Err(RevError::BadBody(_))
    ));
    assert!(revs.history(&node).unwrap().is_empty());
    // Unknown kinds are kept as data (they render as the placeholder).
    let r = revs
        .save(&node, &[json!({"kind": "future_block", "x": 1})], "o")
        .unwrap();
    assert_eq!(r.rev, 1);
}

#[test]
fn diff_is_deterministic_golden() {
    let (_t, revs, _c, node) = setup();
    let a = vec![
        json!({"kind": "heading", "text": "Nocturne", "level": 1}),
        json!({"kind": "rich_text", "spans": [{"text": "Old intro"}]}),
        json!({"kind": "quote", "text": "Quiet"}),
        json!({"kind": "cta", "label": "Buy", "href": "/buy"}),
    ];
    let b = vec![
        json!({"level": 1, "kind": "heading", "text": "Nocturne"}),
        json!({"kind": "rich_text", "spans": [{"text": "New intro", "marks": ["bold"]}]}),
        json!({"kind": "quote", "text": "Quiet"}),
        json!({"kind": "image", "src": "/m/moon.webp", "alt": "Moon"}),
    ];
    revs.save(&node, &a, "o").unwrap();
    revs.save(&node, &b, "o").unwrap();
    let got = revs.diff(&node, 1, 2).unwrap();
    assert_eq!(got, include_str!("golden/diff_1_2.txt"));
    assert_eq!(got, revs.diff(&node, 1, 2).unwrap());
    let same = revs.diff(&node, 2, 2).unwrap();
    assert!(same.lines().all(|l| l.starts_with("  ")));
}
