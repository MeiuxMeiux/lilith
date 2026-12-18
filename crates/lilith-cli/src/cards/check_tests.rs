//! Path overlap rules for `cards check`.
use super::overlap;

#[test]
fn prefix_rules() {
    assert!(overlap("crates/x/", "crates/x/src/a.rs"));
    assert!(overlap("crates/x", "crates/x/src/"));
    assert!(overlap("justfile", "justfile"));
    assert!(!overlap("crates/lilith-store/", "crates/lilith-store-pg/"));
    assert!(!overlap("crates/x", "crates/xy"));
    assert!(overlap(
        "ui/kit/components/tree*",
        "ui/kit/components/tree.js"
    ));
    assert!(overlap("crates/*/Cargo.toml", "crates/lilith-kernel/"));
    assert!(!overlap("ui/admin/shell/rail*", "ui/admin/shell/registry*"));
    assert!(!overlap(
        "crates/*/fonts*",
        "crates/lilith-skin/src/render/"
    ));
    assert!(overlap("crates/*/fonts*", "crates/lilith-skin/"));
}
