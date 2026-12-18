//! C6-09 import into a non-empty install: conflicts reported (typed, both hashes),
//! existing rows byte-identical after; identical nodes skipped
//! (hostile folders: tests/portable_hostile.rs).

mod common;

use common::port::{doc, install, nocturne, put};
use common::snap::rows;
use lilith_plugin_content::{Kind, Reason};
use serde_json::json;

#[test]
fn merge_reports_conflicts_and_never_overwrites() {
    let tmp = tempfile::tempdir().unwrap();
    let a = install();
    nocturne(&tmp.path().join("src"));
    a.port.import(&tmp.path().join("src")).unwrap();
    // Pre-existing local node at a path the folder also uses, with another id.
    let local = a.tree.create(None, Kind::Page, "Contact", "Local").unwrap();
    let before = rows(&a.store);

    let inc = tmp.path().join("inc");
    nocturne(&inc);
    let mut moon = doc(
        "01NOCMOON",
        "post",
        "journal",
        "moon-notes",
        "draft",
        0,
        json!([]),
    );
    moon["title"] = json!("Edited by an agent");
    put(&inc, "journal/moon-notes", &moon);
    put(
        &inc,
        "contact",
        &doc("01NOCCONTACT", "page", "", "contact", "draft", 2, json!([])),
    );
    put(
        &inc,
        "news",
        &doc("01NOCJOURNAL", "area", "", "news", "draft", 3, json!([])),
    );
    put(
        &inc,
        "journal/new-moon",
        &doc(
            "01NOCNEW",
            "post",
            "journal",
            "new-moon",
            "draft",
            2,
            json!([]),
        ),
    );

    let r = a.port.import(&inc).unwrap();
    assert_eq!(r.added, ["journal/new-moon"], "{r:?}");
    assert_eq!(
        r.skipped,
        ["about", "journal", "about/team", "journal/first-light"],
        "{r:?}"
    );
    let by: Vec<_> = r
        .conflicts
        .iter()
        .map(|c| (c.path.as_str(), c.reason))
        .collect();
    assert_eq!(
        by,
        [
            ("contact", Reason::PathTaken),
            ("news", Reason::IdElsewhere),
            ("journal/moon-notes", Reason::Changed)
        ]
    );
    for c in &r.conflicts {
        assert_eq!((c.existing.len(), c.incoming.len()), (64, 64));
        assert_ne!(c.existing, c.incoming);
    }
    // Every row that existed is byte-identical; only the new node's row was added.
    let after = rows(&a.store);
    assert!(
        before.iter().all(|row| after.contains(row)),
        "an existing row changed"
    );
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(a.tree.get(&local.id).unwrap().title, "Local");
    assert_eq!(a.tree.get("01NOCMOON").unwrap().title, "MOON-NOTES");
}
