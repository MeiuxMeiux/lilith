//! DS-07: a product's own skin packs load from its dir; bad packs are skipped with a reason.
mod common;
use common::{fonts, repo};
use lilith_skin::load_product;
use std::{fs, path::Path};

const FIXTURE: &str = "crates/lilith-skin/tests/fixtures/product/nocturne-night";

/// Copy the fixture pack into `dest/<id>`, renaming its id.
fn pack(dest: &Path, id: &str) -> std::path::PathBuf {
    let (src, to) = (repo().join(FIXTURE), dest.join(id));
    fs::create_dir_all(&to).unwrap();
    fs::copy(src.join("tokens.css"), to.join("tokens.css")).unwrap();
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    fs::write(to.join("skin.toml"), toml.replace("nocturne-night", id)).unwrap();
    to
}

#[test]
fn two_packs_list_both_sorted() {
    let t = tempfile::tempdir().unwrap();
    pack(t.path(), "nocturne-b");
    pack(t.path(), "nocturne-a");
    let p = load_product(t.path(), &fonts());
    let ids: Vec<_> = p.packs.iter().map(|p| p.manifest.id.as_str()).collect();
    assert_eq!(ids, ["nocturne-a", "nocturne-b"]);
    assert!(p.skipped.is_empty(), "{:?}", p.skipped);
    assert_eq!(
        p.packs[0].manifest.layout.tokens(),
        ["centered", "full-bleed", "airy"]
    );
    assert_eq!(p.packs[0].manifest.motion, "lively");
}

#[test]
fn bad_packs_are_skipped_with_a_reason() {
    let t = tempfile::tempdir().unwrap();
    pack(t.path(), "nocturne-ok");
    let bad = pack(t.path(), "nocturne-bad-layout");
    let m = fs::read_to_string(bad.join("skin.toml")).unwrap();
    fs::write(bad.join("skin.toml"), m.replace("airy", "chaotic")).unwrap();
    let low = pack(t.path(), "nocturne-low");
    let css = fs::read_to_string(low.join("tokens.css")).unwrap();
    fs::write(
        low.join("tokens.css"),
        css.replacen("--li-muted: #a59a90", "--li-muted: #17161a", 1),
    )
    .unwrap();
    let wrong = pack(t.path(), "nocturne-wrong");
    fs::rename(&wrong, t.path().join("nocturne-moved")).unwrap();
    fs::write(t.path().join("stray.txt"), "x").unwrap();
    let p = load_product(t.path(), &fonts());
    assert_eq!(p.packs.len(), 1);
    assert_eq!(p.packs[0].manifest.id, "nocturne-ok");
    let why = |e: &str| {
        p.skipped
            .iter()
            .find(|s| s.entry == e)
            .unwrap()
            .reason
            .clone()
    };
    assert!(
        why("nocturne-bad-layout").contains("chaotic"),
        "{}",
        why("nocturne-bad-layout")
    );
    assert!(
        why("nocturne-low").starts_with("contrast dark: muted on bg"),
        "{}",
        why("nocturne-low")
    );
    assert!(why("nocturne-moved").contains("differs from its directory"));
    assert!(why("stray.txt").contains("not a directory"));
}

#[test]
fn missing_dir_is_an_empty_product() {
    let p = load_product(Path::new("/nonexistent/lilith/skins"), &fonts());
    assert!(p.packs.is_empty() && p.skipped.is_empty());
}
