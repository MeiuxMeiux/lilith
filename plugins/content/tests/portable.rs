//! C6-09 portable folder: export -> import into an empty install reproduces the tree;
//! export is deterministic (golden folder for the Nocturne fixture) and refuses an
//! existing folder.

mod common;

use common::port::{install, nocturne};
use common::snap::files;
use lilith_plugin_content::{PortError, Tree};

/// Node, settings and latest body for every node, walked from the root.
fn shape(t: &Tree, revs: &lilith_plugin_content::Revisions) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![None::<String>];
    while let Some(p) = stack.pop() {
        for n in t.children(p.as_deref()).unwrap() {
            let own: Vec<_> = t
                .settings(&n.id)
                .unwrap()
                .into_iter()
                .filter(|(_, r)| r.from == n.id)
                .collect();
            let body = revs.history(&n.id).unwrap().pop().map(|r| r.blocks);
            out.push(format!("{n:?} {own:?} {body:?}"));
            stack.push(Some(n.id));
        }
    }
    out.sort();
    out
}

#[test]
fn export_then_import_into_empty_reproduces_the_tree() {
    let tmp = tempfile::tempdir().unwrap();
    let a = install();
    nocturne(&tmp.path().join("src"));
    let r = a.port.import(&tmp.path().join("src")).unwrap();
    assert_eq!(r.added.len(), 5, "{r:?}");
    assert!(r.conflicts.is_empty() && r.refused.is_empty(), "{r:?}");
    assert_eq!(a.port.export(&tmp.path().join("out")).unwrap(), 5);

    let b = install();
    let r = b.port.import(&tmp.path().join("out")).unwrap();
    assert_eq!(r.added.len(), 5, "{r:?}");
    assert!(r.conflicts.is_empty() && r.refused.is_empty(), "{r:?}");
    let (sa, sb) = (shape(&a.tree, &a.revs), shape(&b.tree, &b.revs));
    assert_eq!(sa.len(), 5);
    assert_eq!(sa, sb, "structural equality");
    // Same folder again from b: byte-identical.
    b.port.export(&tmp.path().join("out2")).unwrap();
    assert_eq!(
        files(&tmp.path().join("out")),
        files(&tmp.path().join("out2"))
    );
}

#[test]
fn export_is_deterministic_and_matches_golden() {
    let tmp = tempfile::tempdir().unwrap();
    let a = install();
    nocturne(&tmp.path().join("src"));
    a.port.import(&tmp.path().join("src")).unwrap();
    a.port.export(&tmp.path().join("one")).unwrap();
    a.port.export(&tmp.path().join("two")).unwrap();
    let got = files(&tmp.path().join("one"));
    assert_eq!(
        got,
        files(&tmp.path().join("two")),
        "export not deterministic"
    );
    let gold = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/portable");
    if std::env::var_os("BLESS").is_some() {
        for (rel, text) in &got {
            let p = gold.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
    }
    assert_eq!(got, files(&gold), "golden folder");
    assert!(got.contains_key("journal/moon-notes.md") && got.contains_key("about/team.json"));
    let moon = &got["journal/moon-notes.json"];
    assert!(moon.contains("\"media/moon.webp\""), "media refs listed");
}

#[test]
fn export_refuses_an_existing_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let a = install();
    let dest = tmp.path().join("taken");
    std::fs::create_dir(&dest).unwrap();
    std::fs::write(dest.join("keep.txt"), "mine").unwrap();
    assert!(matches!(a.port.export(&dest), Err(PortError::Exists(_))));
    assert_eq!(
        std::fs::read_to_string(dest.join("keep.txt")).unwrap(),
        "mine"
    );
    assert_eq!(files(&dest).len(), 1);
}
