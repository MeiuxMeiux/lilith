//! DOGFOOD-06: a product's `seed` over fixture pages. A changed page is a named conflict
//! (Err, so the server exits non-zero); `update` appends a NEW revision (history kept),
//! after which a plain seed is clean; a page edited since import, or a change outside the
//! body, is held and named. Temp dirs and an in-memory store only.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::port::install;
use lilith_plugin_content::portable::{seed_site, IMPORT_AUTHOR};
use lilith_store::params;
use serde_json::json;

fn site(tmp: &Path) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let dst = tmp.join("site");
    fs::create_dir_all(dst.join("pages")).unwrap();
    fs::copy(src.join("copy.toml"), dst.join("copy.toml")).unwrap();
    for e in fs::read_dir(src.join("pages")).unwrap() {
        let p = e.unwrap().path();
        fs::copy(&p, dst.join("pages").join(p.file_name().unwrap())).unwrap();
    }
    dst
}

fn edit(site: &Path, from: &str, to: &str) {
    let p = site.join("pages/about.toml");
    let text = fs::read_to_string(&p).unwrap();
    assert!(text.contains(from), "{text}");
    fs::write(&p, text.replace(from, to)).unwrap();
}

#[test]
fn seed_conflicts_fail_update_revises_and_admin_edits_are_held() {
    let tmp = tempfile::tempdir().unwrap();
    let (a, site) = (install(), site(tmp.path()));
    let mut n = 0;
    let mut run = |update: bool| {
        n += 1;
        seed_site(
            &a.port,
            &site,
            &tmp.path().join(format!("import-{n}")),
            update,
        )
    };
    let first = run(false).unwrap();
    assert!(
        first.starts_with("site: 6 added, 0 skipped, 0 revised, 0 conflicts"),
        "{first}"
    );
    assert!(run(false).unwrap().contains("0 added, 6 skipped"));

    edit(&site, "likes quiet software.", "likes very quiet software.");
    let err = run(false).unwrap_err();
    assert!(
        err.contains("1 conflicts") && err.contains("\n  about: changed; `seed --update`"),
        "{err}"
    );

    let id: String = a
        .store
        .read(|c| {
            c.one(
                "SELECT id FROM content_nodes WHERE slug = 'about'",
                params![],
            )
        })
        .map(|(id,): (String,)| id)
        .unwrap();
    let before = a.revs.history(&id).unwrap().len();
    let ok = run(true).unwrap();
    assert!(ok.contains("5 skipped, 1 revised, 0 conflicts"), "{ok}");
    let h = a.revs.history(&id).unwrap();
    assert_eq!(
        h.len(),
        before + 1,
        "append-only: one new revision, none replaced"
    );
    let last = h.last().unwrap();
    assert_eq!(last.author, IMPORT_AUTHOR);
    assert!(json!(last.blocks).to_string().contains("very quiet"));
    assert!(run(false)
        .unwrap()
        .contains("6 skipped, 0 revised, 0 conflicts"));

    // an admin edit since the import: never overwritten, named with its author
    a.revs.save(&id, &last.blocks, "user-7").unwrap();
    edit(&site, "very quiet", "truly quiet");
    let err = run(true).unwrap_err();
    assert!(
        err.contains("about: edited since import (latest revision by user-7)"),
        "{err}"
    );
    assert_eq!(
        a.revs.history(&id).unwrap().last().unwrap().author,
        "user-7"
    );
}

#[test]
fn a_title_only_change_is_held_not_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let (a, site) = (install(), site(tmp.path()));
    seed_site(&a.port, &site, &tmp.path().join("i1"), false).unwrap();
    edit(&site, "title = \"About\"", "title = \"About us\"");
    let err = seed_site(&a.port, &site, &tmp.path().join("i2"), true).unwrap_err();
    assert!(
        err.contains("about: title, settings or status changed; never overwritten"),
        "{err}"
    );
    let t: (String,) = a
        .store
        .read(|c| {
            c.one(
                "SELECT title FROM content_nodes WHERE slug = 'about'",
                params![],
            )
        })
        .unwrap();
    assert_eq!(t.0, "About");
}
