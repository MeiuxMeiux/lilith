//! Fixture commits -> expected CHANGELOG.md (golden file).

use crate::common;

const GOLDEN: &str = include_str!("fixtures/CHANGELOG.golden.md");

#[test]
fn fixture_log_renders_the_golden_changelog() {
    let l = common::seeded("cl-golden");
    let md = l.markdown(false).unwrap();
    assert_eq!(md, GOLDEN);
}

#[test]
fn regenerating_the_same_log_changes_nothing() {
    let l = common::seeded("cl-golden-twice");
    let before = l.markdown(false).unwrap();
    let r = l.regenerate(common::LOG).unwrap();
    assert_eq!((r.releases, r.superseded), (0, 0));
    assert_eq!(l.markdown(false).unwrap(), before);
}

#[test]
fn published_only_markdown_leaves_out_drafts() {
    let l = common::seeded("cl-golden-pub");
    l.publish("v0.1.0").unwrap();
    let md = l.markdown(true).unwrap();
    assert!(md.contains("## v0.1.0 - 2026-02-25"), "{md}");
    assert!(!md.contains("v0.2.0") && !md.contains("Unreleased"), "{md}");
}
