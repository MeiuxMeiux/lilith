//! W1-11 piece: fixtures/nocturne (hand-written TOML pages) converts into a portable
//! folder that imports cleanly: six published root pages, every block renders (no
//! placeholder), discover sees them all, a second convert refuses the existing folder.

mod common;

use std::path::{Path, PathBuf};

use common::port::install;
use lilith_plugin_content::blocks::{render, PLACEHOLDER};
use lilith_plugin_content::discover::{body, visible};
use lilith_plugin_content::portable::fixture::{convert, docs};
use lilith_plugin_content::{PortError, RenderCfg};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne")
}

#[test]
fn nocturne_fixture_converts_and_imports_published() {
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("nocturne");
    assert_eq!(convert(&root(), &dest).unwrap(), 6);
    assert!(matches!(convert(&root(), &dest), Err(PortError::Exists(_))));

    let a = install();
    let r = a.port.import(&dest).unwrap();
    assert_eq!(r.added.len(), 6, "{r:?}");
    assert!(r.conflicts.is_empty() && r.refused.is_empty(), "{r:?}");
    let seen = a.store.read(|c| Ok(visible(c))).unwrap().unwrap();
    let mut paths: Vec<&str> = seen.iter().map(|e| e.path.as_str()).collect();
    paths.sort();
    let want = [
        "about",
        "changelog",
        "contact",
        "features",
        "home",
        "pricing",
    ];
    assert_eq!(paths, want);
    for e in &seen {
        let (_, blocks) = a
            .store
            .read(|c| Ok(body(c, &e.id)))
            .unwrap()
            .unwrap()
            .unwrap();
        let html = render(&blocks, &RenderCfg::default());
        assert!(
            !html.is_empty() && !html.contains(PLACEHOLDER),
            "{}: {html}",
            e.path
        );
    }
    let home = seen.iter().find(|e| e.path == "home").unwrap();
    assert_eq!(home.title, "Nocturne");
    // a re-import of the same folder changes nothing
    let again = a.port.import(&dest).unwrap();
    assert_eq!(
        (again.added.len(), again.skipped.len()),
        (0, 6),
        "{again:?}"
    );
}

#[test]
fn conversion_is_deterministic_and_ordered_by_nav() {
    let d = docs(&root()).unwrap();
    assert_eq!(d, docs(&root()).unwrap());
    let order: Vec<(&str, i64)> = d.iter().map(|d| (d.slug.as_str(), d.order)).collect();
    assert!(order.contains(&("home", 0)) && order.contains(&("features", 1)));
    let pricing = d.iter().find(|d| d.slug == "pricing").unwrap();
    assert_eq!(pricing.settings["summary"], "Simple plans.");
    let home = d.iter().find(|d| d.slug == "home").unwrap();
    assert!(home
        .body
        .iter()
        .any(|b| b["kind"] == "cta" && b["label"] == "Start free"));
}

#[test]
fn typed_blocks_pass_through_in_their_stored_shape() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir(tmp.path().join("pages")).unwrap();
    let page = "slug = \"mixes\"\ntitle = \"Mixes\"\n[[blocks]]\nkind = \"mix_list\"\n\
        [[blocks.mixes]]\ntitle = \"One\"\nurl = \"https://soundcloud.com/a/b\"\ngenres = [\"house\"]\n\
        [[blocks]]\nkind = \"embed\"\nurl = \"https://soundcloud.com/a/c\"\ntitle = \"Two\"\n\
        [[blocks]]\nkind = \"hero\"\ntitle = \"Soon\"\n[blocks.cta]\nlabel = \"Go\"\nhref = \"/go\"\n";
    std::fs::write(tmp.path().join("pages/mixes.toml"), page).unwrap();
    let d = docs(tmp.path()).unwrap();
    let b = &d[0].body;
    assert_eq!(b[0]["mixes"][0]["genres"][0], "house");
    assert_eq!(
        (b[1]["kind"].as_str(), b[1]["title"].as_str()),
        (Some("embed"), Some("Two"))
    );
    assert_eq!(b[2]["cta"]["href"], "/go");
    let html = render(b, &RenderCfg::default());
    assert!(
        !html.contains(PLACEHOLDER) && html.contains("li-cta"),
        "{html}"
    );
}
